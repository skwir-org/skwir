//! Vault folders (ADR-172, 12): a folder holding `gocryptfs.conf` opens
//! by its password, mounted by gocryptfs under the session's runtime
//! folder and shown as a drive is, Eject locking it; one holding
//! `vault.cryptomator` is handed to Cryptomator, whose formats and window
//! are its own. Never locked by itself: by Eject, Lock All, or the plugin
//! turned off. Its password is kept in the desktop's keyring where the
//! user asked, as a volume's is (ADR-088).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::NotifyLevel;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::fs::reach::Reads;
use skwir_core::location::Location;
use skwir_core::op::EntryArg;
use skwir_core::registry::{MenuItem, Place};
use skwir_core::scheduler::Priority;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;
use skwir_core::{App, CancelToken, words};
use skwir_platform::passphrases::{self, Keyring, Opening, Own};
use skwir_platform::process;

use crate::ID;

/// The vaults whose password Skwir keeps in the keyring, by [`known_by`]:
/// never a password, nor where a vault is.
pub const REMEMBERED: &str = "encryption.remembered";
/// Where those are in the keyring.
const KEPT: &str = "encryption.vaults";

/// What gocryptfs may take to open a vault: its key is made slowly from
/// the password, on purpose (scrypt).
const OPENING: Duration = Duration::from_secs(120);
/// gocryptfs' exit status for a wrong password.
const WRONG_PASSWORD: i32 = 12;
/// What `when` says of a vault's file.
const VAULT_WHEN: &str = "kind:application/x-gocryptfs-config|kind:application/x-cryptomator-vault";

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct UnlockArgs {
    /// The vault: its folder, or the `gocryptfs.conf` or
    /// `vault.cryptomator` in it, by absolute path; the pane's selection
    /// when omitted.
    #[serde(default)]
    pub entries: Vec<EntryArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct LockArgs {
    /// The vault's folder, by absolute path.
    pub vault: skwir_core::os_path::PathArg,
}

/// A vault open: where it is mounted.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Open {
    vault: PathBuf,
    point: PathBuf,
    /// Skwir keeps its password.
    remembered: bool,
}

pub struct Vaults {
    /// Where the passwords the user asked to be remembered are.
    keyring: Arc<dyn Keyring>,
    /// Those the places were last made of. Which are open is the mount
    /// table's to say ([`Vaults::look`]).
    shown: Mutex<Vec<Open>>,
    /// Told as mounts come and go, as long as it is held.
    told: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl Default for Vaults {
    fn default() -> Self {
        Self::with_keyring(Arc::new(Own { setting: KEPT }))
    }
}

/// The kind of vault a folder holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Gocryptfs,
    Cryptomator,
}

/// The vault `path` names (its folder, or its file), and its kind.
fn vault_of(path: &Path) -> Option<(PathBuf, Kind)> {
    let kind_of = |folder: &Path| {
        if folder.join("gocryptfs.conf").is_file() {
            Some(Kind::Gocryptfs)
        } else if folder.join("vault.cryptomator").is_file() {
            Some(Kind::Cryptomator)
        } else {
            None
        }
    };
    if path.is_dir() {
        return kind_of(path).map(|kind| (path.to_path_buf(), kind));
    }
    let name = path.file_name()?;
    let kind = if name == "gocryptfs.conf" {
        Kind::Gocryptfs
    } else if name == "vault.cryptomator" {
        Kind::Cryptomator
    } else {
        return None;
    };
    Some((path.parent()?.to_path_buf(), kind))
}

/// The folder vaults are mounted in.
fn points() -> Option<PathBuf> {
    Some(skwir_core::folders::runtime()?.join("vaults"))
}

/// Where a vault is mounted: a folder of its own in the session's runtime
/// folder, the user's alone, named by the vault's name and a short hash
/// of its path (two vaults of one name stay apart).
fn point_for(vault: &Path) -> anyhow::Result<PathBuf> {
    let folder = points().ok_or_else(|| {
        anyhow::Error::from(words!(
            encryption_no_runtime_folder = "There is no runtime folder to open a vault in",
            note =
                "An error opening a vault: the session has no private folder for what is mounted."
        ))
    })?;
    skwir_core::folders::private(&folder)?;
    let name = vault
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = crate::tools::safe_name(&name);
    let hash = blake3::hash(vault.as_os_str().as_encoded_bytes()).to_hex();
    Ok(folder.join(format!("{name}-{}", &hash[..8])))
}

impl Vaults {
    /// With `keyring` for the vaults' passwords: a test's.
    fn with_keyring(keyring: Arc<dyn Keyring>) -> Self {
        Vaults {
            keyring,
            shown: Mutex::default(),
            told: Mutex::default(),
        }
    }

    /// `encryption.forget_password`: remove from the keyring the password
    /// Skwir keeps for the vault named. The keyring may wait on its own
    /// window: on a worker where the window asks, the outcome said there;
    /// where it is called, anywhere else.
    pub fn forget(self: &Arc<Self>, args: &LockArgs, app: &App) -> anyhow::Result<Outcome> {
        let id = known_by(args.vault.as_ref());
        anyhow::ensure!(
            passphrases::remembered(app, REMEMBERED).contains(&id),
            words!(
                encryption_no_password_kept = "Skwir keeps no password for this vault",
                note = "Why Forget Password did nothing."
            )
        );
        let forget = move |this: &Self, app: &App| {
            this.keyring.forget(&id)?;
            passphrases::note(app, REMEMBERED, &id, false);
            this.look(app);
            anyhow::Ok(())
        };
        if !skwir_core::scheduler::on_window_thread() {
            forget(self, app)?;
            return Ok(Outcome::Done);
        }
        let (this, weak) = (Arc::clone(self), app.weak());
        app.scheduler.spawn(
            Priority::Visible,
            "vault-forget",
            app.lifetime().child(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                match forget(&this, &app) {
                    Ok(()) => app.notify(
                        NotifyLevel::Info,
                        words!(
                            encryption_password_forgotten = "The vault's password is forgotten",
                            note = "Said once Forget Password removed it from the keyring."
                        ),
                    ),
                    Err(error) => app.notify(
                        NotifyLevel::Error,
                        words!(
                            encryption_password_not_forgotten =
                                "The vault's password was not forgotten: { $error }",
                            error = error,
                            note = "The error: why the keyring did not forget it."
                        ),
                    ),
                }
                app.wake();
            },
        );
        Ok(Outcome::Done)
    }

    /// `encryption.unlock`: open the vault named, asking its password in
    /// the window, and show it in the pane once open. The user's alone.
    pub fn unlock(self: &Arc<Self>, args: UnlockArgs, app: &App) -> anyhow::Result<Outcome> {
        let pane = app.pane_or_active(args.pane);
        let named = app
            .targets_typed(args.pane, args.entries)?
            .into_iter()
            .next()
            .map(|(entry, _)| entry.path)
            .ok_or_else(|| anyhow::Error::from(name_a_vault()))?;
        let going = app.going_in(pane);
        let this = Arc::clone(self);
        let weak = app.weak();
        let cancel = app.lifetime().child();
        app.scheduler.spawn_reading(
            Reads::path(&named),
            Priority::Visible,
            "vault",
            cancel.clone(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                match this.open(&app, &named, &cancel) {
                    Ok(Some(point)) => {
                        if let Some(going) = going {
                            let _ = app.navigate_going(
                                pane,
                                &Location::from_path(&point),
                                false,
                                &going,
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(error) => app.notify(NotifyLevel::Error, Words::of_error(error)),
                }
                app.wake();
            },
        );
        Ok(Outcome::Done)
    }

    /// Open the vault `named` names, or find where it is open already.
    /// `None` where the user gave up, or Cryptomator opens it. On a worker.
    fn open(
        &self,
        app: &App,
        named: &Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<PathBuf>> {
        let (vault, kind) = vault_of(named).ok_or_else(|| anyhow::Error::from(name_a_vault()))?;
        if kind == Kind::Cryptomator {
            hand_to_cryptomator(&vault)?;
            return Ok(None);
        }
        // As the mount table names it, its links followed.
        let vault = std::fs::canonicalize(&vault)?;
        if let Some(open) = self.look(app).into_iter().find(|open| open.vault == vault) {
            return Ok(Some(open.point));
        }
        // gocryptfs has no Windows build of its own (cppcryptfs is another
        // program, with its own window): said, never "not installed".
        if cfg!(windows) {
            return Err(skwir_core::system::not_yet_words(words!(
                encryption_gocryptfs_not_yet =
                    "Opening a gocryptfs vault is not available on { $system } yet",
                system = skwir_core::system::named(),
                note = "Why a gocryptfs vault does not open on this system (Windows)."
            ))
            .into());
        }
        process::required("gocryptfs")?;
        anyhow::ensure!(
            app.can_ask(),
            words!(
                encryption_vault_unasked = "A vault's password is asked in Skwir's window",
                note = "Why a vault was not opened where no window can ask its password (a script's, an agent's). Skwir is the program's name."
            )
        );
        let point = open_gocryptfs(app, &self.keyring, &vault, cancel)?;
        self.look(app);
        Ok(point)
    }

    /// `encryption.lock`: lock the vault named, as Eject does.
    pub fn lock(self: &Arc<Self>, args: LockArgs, app: &App) -> anyhow::Result<Outcome> {
        let vault = args.vault.into_inner();
        self.lock_those(app, move |open| open.vault == vault)
    }

    /// `encryption.lock_all`: lock every vault open. Those in use stay
    /// open, said.
    pub fn lock_all(self: &Arc<Self>, app: &App) -> anyhow::Result<Outcome> {
        self.lock_those(app, |_| true)
    }

    /// Lock the vaults open that `which` says. Unmounting waits for what is
    /// being written: on a worker where the window asks, a failure said in
    /// a notice; where it is called, anywhere else.
    fn lock_those(
        self: &Arc<Self>,
        app: &App,
        which: impl Fn(&Open) -> bool + Send + 'static,
    ) -> anyhow::Result<Outcome> {
        let lock = move |this: &Self, app: &App| {
            let mut first_error = None;
            for open in this.look(app).iter().filter(|open| which(open)) {
                if let Err(error) = let_go_and_lock(app, &open.point) {
                    first_error.get_or_insert(error);
                }
            }
            this.look(app);
            first_error.map_or(Ok(()), Err)
        };
        if !skwir_core::scheduler::on_window_thread() {
            lock(self, app)?;
            return Ok(Outcome::Done);
        }
        let (this, weak) = (Arc::clone(self), app.weak());
        app.scheduler.spawn(
            Priority::Visible,
            "vault-lock",
            app.lifetime().child(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                if let Err(error) = lock(&this, &app) {
                    app.notify(NotifyLevel::Error, Words::of_error(error));
                }
                app.wake();
            },
        );
        Ok(Outcome::Done)
    }

    /// The vaults open now, as the mount table says: those opened before
    /// Skwir was started again too, and none another program locked. Their
    /// places shown are brought up to date.
    fn look(&self, app: &App) -> Vec<Open> {
        let now = open_now(app);
        let mut shown = self.shown.lock();
        if *shown != now {
            app.registry
                .places
                .replace_owner(ID, now.iter().map(place_of).collect::<Vec<Place>>());
            shown.clone_from(&now);
            app.wake();
        }
        now
    }

    /// Follow the vaults open, from now on, on a worker each time.
    fn follow(self: &Arc<Self>, app: &App) {
        let look = {
            let (this, weak) = (Arc::downgrade(self), app.weak());
            move || {
                if let (Some(this), Some(app)) = (this.upgrade(), weak.upgrade()) {
                    this.look(&app);
                }
            }
        };
        let told: Arc<dyn Fn() + Send + Sync> = Arc::new(look.clone());
        app.cache.keeper().tell_of_mounts(&told);
        *self.told.lock() = Some(told);
        app.scheduler
            .spawn(Priority::Normal, "vaults", app.lifetime().child(), look);
    }

    /// Lock what is open as the plugin is turned off, on a worker: a vault
    /// in use stays open, found again once the plugin is on.
    pub fn close_all(&self, app: &App) {
        *self.told.lock() = None;
        self.shown.lock().clear();
        let weak = app.weak();
        app.scheduler.spawn(
            Priority::Visible,
            "vaults-lock",
            app.lifetime().child(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                for open in open_now(&app) {
                    if let Err(error) = let_go_and_lock(&app, &open.point) {
                        tracing::warn!("a vault stays open: {error:#}");
                    }
                }
            },
        );
    }
}

/// The vaults open now, as the mount table says.
fn open_now(app: &App) -> Vec<Open> {
    let Some(folder) = points() else {
        return Vec::new();
    };
    let remembered = passphrases::remembered(app, REMEMBERED);
    app.cache
        .keeper()
        .confidential_mounts()
        .iter()
        .filter(|(point, _)| point.parent() == Some(&folder))
        .filter_map(|(point, id)| {
            // The mount's source, after what mounts it: the vault's
            // folder (`fuse.gocryptfs:/…`, a Mac's `gocryptfs@/…`).
            let vault = PathBuf::from(&id[id.find('/')?..]);
            Some(Open {
                remembered: remembered.contains(&known_by(&vault)),
                vault,
                point: point.clone(),
            })
        })
        .collect()
}

/// The place of a vault open, as a drive is shown.
fn place_of(open: &Open) -> Place {
    let name = open
        .vault
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Place {
        eject: Some(Invocation::with_args(
            "encryption.lock",
            &serde_json::json!({ "vault": open.vault }),
        )),
        menu: if open.remembered {
            vec![MenuItem::new(
                "place",
                words!(
                    encryption_forget_password_menu = "Forget Password",
                    note = "A menu item of an open vault's place in the sidebar: removes from the keyring the password Skwir keeps for it."
                ),
                "",
                530,
                Invocation::with_args(
                    "encryption.forget_password",
                    &serde_json::json!({ "vault": open.vault }),
                ),
            )]
        } else {
            Vec::new()
        },
        ..Place::new(
            skwir_core::registry::groups::DEVICES.id,
            Words::name_alone(name),
            "lock",
            Location::from_path(&open.point),
        )
    }
}

/// The password given is not the vault's: another may be.
#[derive(Debug)]
struct WrongPassword;

impl std::fmt::Display for WrongPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("wrong password")
    }
}

impl std::error::Error for WrongPassword {}

/// What a vault's password is kept by: a hash of where it is, as the mount
/// table names it, so that an open vault is known without reading it. One
/// moved is asked again; another in its place refuses the one kept.
fn known_by(vault: &Path) -> String {
    blake3::hash(vault.as_os_str().as_encoded_bytes())
        .to_hex()
        .to_string()
}

/// Open `vault` with gocryptfs, by the password the keyring keeps for it,
/// else one asked until it is right or the user gives up (`None`). On a
/// worker.
fn open_gocryptfs(
    app: &App,
    keyring: &Arc<dyn Keyring>,
    vault: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<Option<PathBuf>> {
    let point = point_for(vault)?;
    std::fs::create_dir_all(&point)?;
    let name = vault
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let known_by = known_by(vault);
    let ask = |refused: bool| {
        let title = if refused {
            words!(
                encryption_vault_password_wrong =
                    "Wrong password for the vault { $name }: try again",
                name = Name(name.clone()),
                note = "The title of the field asking a vault's password again, the one given being wrong."
            )
        } else {
            words!(
                encryption_vault_password = "Password of the vault { $name }",
                name = Name(name.clone()),
                note = "The title of the field asking a vault's password."
            )
        };
        passphrases::asked(
            app,
            title,
            words!(
                encryption_vault_unlock_button = "Unlock",
                note = "The button that gives a vault's password and opens it."
            ),
            Some(words!(
                encryption_vault_keeping = "Once remembered, this vault opens without asking, for you and for any program of your session, while your keyring is open.",
                note = "Under Remember, while it is on, in the question asking a vault's password: what it means."
            )),
            cancel,
        )
    };
    let opening = Opening {
        keyring,
        noted: REMEMBERED,
        id: Some(&known_by),
        label: words!(
            encryption_vault_keyring_label = "Skwir: { $name } (vault)",
            name = Words::name_alone(name.clone()),
            note = "What the desktop's keyring shows for a vault's password Skwir keeps. name: the vault's folder. Skwir is the program's name."
        ),
        tries: 5,
        ask: &ask,
        refused: |error| error.is::<WrongPassword>(),
        not_kept: |error| {
            words!(
                encryption_vault_not_remembered =
                    "The vault's password was not remembered: { $error }",
                error = error,
                note = "The error: why the keyring did not keep it."
            )
        },
    };
    let opened = passphrases::open_kept_or_asked(app, &opening, cancel, |password| {
        match mount_gocryptfs(vault, &point, password.as_bytes(), cancel)? {
            Mounted::Opened => Ok(()),
            Mounted::Wrong => Err(WrongPassword.into()),
            Mounted::Failed(said) => anyhow::bail!(words!(
                encryption_vault_failed = "gocryptfs could not open { $name }: { $said }",
                name = Name(name.clone()),
                said = said,
                note = "An error opening a vault. said: what gocryptfs said, in English."
            )),
        }
    });
    if !matches!(opened, Ok(Some(()))) {
        let _ = std::fs::remove_dir(&point);
    }
    match opened {
        Ok(opened) => Ok(opened.map(|()| point)),
        Err(error) if error.is::<WrongPassword>() => anyhow::bail!(words!(
            encryption_vault_wrong_again =
                "The vault { $name } stays locked: its password was wrong five times",
            name = Name(name.clone()),
            note = "An error: the password of a vault was given wrong five times in a row."
        )),
        Err(error) => Err(error),
    }
}

/// What gocryptfs did with a password.
#[derive(Debug, PartialEq, Eq)]
enum Mounted {
    Opened,
    Wrong,
    /// Its last line, in English.
    Failed(String),
}

/// Mount the gocryptfs vault `vault` at `point` with `password`, given on
/// its standard input (never its command line). gocryptfs stays, serving
/// it, once it answered: `run_leaving_with_secret`.
fn mount_gocryptfs(
    vault: &Path,
    point: &Path,
    password: &[u8],
    cancel: &CancelToken,
) -> anyhow::Result<Mounted> {
    let mut command = process::command("gocryptfs");
    command.arg("-q").arg(vault).arg(point);
    let done = process::run_leaving_with_secret(&mut command, password, cancel, OPENING)?;
    skwir_core::fs::reach::changed();
    Ok(if done.status.success() {
        Mounted::Opened
    } else if done.status.code() == Some(WRONG_PASSWORD) {
        Mounted::Wrong
    } else {
        Mounted::Failed(done.stderr.lines().last().unwrap_or_default().to_owned())
    })
}

/// How long a vault's lock waits for Skwir to let go of what it shows
/// there: its listings do on a worker, a moment after they are asked.
const LETTING_GO: Duration = Duration::from_secs(3);

/// Lock the vault mounted at `point`, as Eject unmounts a drive: refused
/// while an action of Skwir's is under way there, named; else what Skwir
/// shows there is let go of first (`App::release`), or it would be what
/// holds the vault open. On a worker.
fn let_go_and_lock(app: &App, point: &Path) -> anyhow::Result<()> {
    app.executor.refuse_under_way(point)?;
    let home = skwir_platform::places::home().unwrap_or_else(|| PathBuf::from("/"));
    app.release(point, &Location::from_path(&home))?;
    let deadline = std::time::Instant::now() + LETTING_GO;
    loop {
        match lock_at(point) {
            Err(_) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            done => return done,
        }
    }
}

/// Unmount the vault at `point` and remove its folder. A vault in use
/// stays open: never forced, which could lose what is being written.
fn lock_at(point: &Path) -> anyhow::Result<()> {
    let mut command = unmount_command(point);
    let done = process::run_to_exit(
        &mut command,
        None,
        &CancelToken::new(),
        Duration::from_secs(30),
    )?;
    skwir_core::fs::reach::changed();
    if !done.status.success() {
        anyhow::bail!(words!(
            encryption_vault_in_use = "The vault stays open: a program is using it ({ $said })",
            said = done.stderr.lines().last().unwrap_or_default().to_owned(),
            note = "An error locking a vault: it could not be unmounted. said: what the system said, in English."
        ));
    }
    let _ = std::fs::remove_dir(point);
    Ok(())
}

fn unmount_command(point: &Path) -> std::process::Command {
    #[cfg(target_os = "linux")]
    {
        let program = ["fusermount3", "fusermount"]
            .into_iter()
            .find(|p| skwir_core::os_path::find_program(p).is_some())
            .unwrap_or("fusermount3");
        let mut command = process::command(program);
        command.arg("-u").arg(point);
        command
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut command = process::command("umount");
        command.arg(point);
        command
    }
}

/// A Cryptomator vault opens in Cryptomator, whose window asks its
/// password: its file handed to it.
fn hand_to_cryptomator(vault: &Path) -> anyhow::Result<()> {
    process::required("cryptomator").or_else(|_| process::required("Cryptomator"))?;
    skwir_platform::open::open_path(&vault.join("vault.cryptomator"))
}

fn name_a_vault() -> Words {
    words!(
        encryption_name_a_vault =
            "name a vault: a folder holding gocryptfs.conf or vault.cryptomator, or that file",
        note = "An error an agent or a script reads: what was named is no vault. gocryptfs.conf and vault.cryptomator are files' names, as written."
    )
}

pub fn register(app: &App, vaults: &Arc<Vaults>) {
    app.settings
        .declare(skwir_core::settings::SettingSpec::data(
            REMEMBERED,
            words!(
                encryption_remembered_setting =
                    "The vaults whose password is kept in the keyring, by a hash of where they are",
                note = "What a kept list holds: read by agents."
            ),
            toml::Value::Array(Vec::new()),
        ));
    let this = Arc::clone(vaults);
    app.commands
        .register::<UnlockArgs, _>(
            ID,
            Topic::Files,
            "encryption.unlock",
            words!(encryption_unlock_command = "Unlock vault"),
            words!(
                encryption_unlock_command_description = "Open a gocryptfs vault, its password asked in the window, and show it; a Cryptomator vault is handed to Cryptomator. Only the user unlocks",
                note = "Read by agents and in F1's list of actions. gocryptfs and Cryptomator are programs' names."
            ),
            move |args, app| this.unlock(args, app),
        )
        .user_only();
    let this = Arc::clone(vaults);
    app.commands.register::<LockArgs, _>(
        ID,
        Topic::Files,
        "encryption.lock",
        words!(encryption_lock_command = "Lock vault"),
        words!(
            encryption_lock_command_description =
                "Lock an open vault, named by its folder: unmounted, unless a program is using it",
            note = "Read by agents and in F1's list of actions."
        ),
        move |args, app| this.lock(args, app),
    );
    let this = Arc::clone(vaults);
    app.commands.register::<LockArgs, _>(
        ID,
        Topic::Files,
        "encryption.forget_password",
        words!(encryption_forget_password = "Forget a vault's password"),
        words!(
            encryption_forget_password_description =
                "Remove from the keyring the password Skwir keeps for a vault, named by its folder",
            note = "Read by agents and in F1's list of actions."
        ),
        move |args, app| this.forget(&args, app),
    );
    let this = Arc::clone(vaults);
    app.commands.register::<skwir_core::command::NoArgs, _>(
        ID,
        Topic::Files,
        "encryption.lock_all",
        words!(encryption_lock_all = "Lock All Vaults"),
        words!(
            encryption_lock_all_description =
                "Lock every vault open: unmounted, those a program is using left open",
            note = "Read by agents and in F1's list of actions."
        ),
        move |_, app| this.lock_all(app),
    );
    app.registry.menus.add(
        ID,
        MenuItem::new(
            "context",
            words!(
                encryption_unlock_vault = "Unlock Vault",
                note = "A menu item of a vault's file (gocryptfs.conf, vault.cryptomator): opens the vault, asking its password."
            ),
            "lock",
            5,
            Invocation::new("encryption.unlock"),
        )
        .when(&format!("selection single {VAULT_WHEN} !place")),
    );
    vaults.follow(app);
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// A vault made by gocryptfs in a scratch folder: a wrong password
    /// said wrong, the right one mounts it, what is written there is
    /// stored encrypted, and Lock unmounts it, refused while a file is
    /// held open there.
    #[test]
    fn a_gocryptfs_vault_opens_with_its_password_and_locks() {
        if skwir_core::os_path::find_program("gocryptfs").is_none()
            || !Path::new("/dev/fuse").exists()
        {
            eprintln!("skipped: gocryptfs or FUSE is missing");
            return;
        }
        let home = std::env::var_os("HOME").expect("a home");
        let base = PathBuf::from(home).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::tempdir_in(base).unwrap();
        let vault = dir.path().join("l'été vault");
        let point = dir.path().join("open");
        std::fs::create_dir(&vault).unwrap();
        std::fs::create_dir(&point).unwrap();
        let cancel = CancelToken::new();
        let mut init = process::command("gocryptfs");
        init.args(["-init", "-q", "-scryptn", "10"]).arg(&vault);
        let made =
            process::run_with_secret(&mut init, b"pass word", None, &cancel, OPENING).unwrap();
        assert!(made.status.success(), "{}", made.stderr);
        assert_eq!(
            vault_of(&vault.join("gocryptfs.conf")).map(|v| v.1),
            Some(Kind::Gocryptfs)
        );

        assert_eq!(
            mount_gocryptfs(&vault, &point, b"wrong", &cancel).unwrap(),
            Mounted::Wrong
        );
        assert_eq!(
            mount_gocryptfs(&vault, &point, b"pass word", &cancel).unwrap(),
            Mounted::Opened
        );
        std::fs::write(point.join("secret.txt"), "un secret").unwrap();
        let stored: Vec<_> = std::fs::read_dir(&vault)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name())
            .collect();
        assert!(
            !stored.iter().any(|n| n == "secret.txt"),
            "names are encrypted: {stored:?}"
        );

        let held = std::fs::File::open(point.join("secret.txt")).unwrap();
        assert!(lock_at(&point).is_err(), "a vault in use stays open");
        drop(held);
        // Shown in a pane, whose listing holds its folder open: let go of.
        let app = App::new(skwir_core::app::AppConfig::ephemeral(
            dir.path().join("app"),
        ))
        .unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&point)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert!(lock_at(&point).is_err(), "what is shown holds it");
        let_go_and_lock(&app, &point).unwrap();
        assert!(!point.exists(), "its folder is removed once locked");
    }

    /// Forget Password takes the one kept out of the keyring, and refuses
    /// where none is; what is noted never says where the vault is.
    #[test]
    fn a_password_kept_is_forgotten() {
        struct Stand(Mutex<Vec<String>>);
        impl Keyring for Stand {
            fn own(&self, _: &str) -> Option<String> {
                None
            }
            fn keep(&self, _: &str, _: &str, _: &str) -> anyhow::Result<()> {
                Ok(())
            }
            fn forget(&self, id: &str) -> anyhow::Result<()> {
                self.0.lock().push(id.to_owned());
                Ok(())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(dir.path())).unwrap();
        let keyring = Arc::new(Stand(Mutex::default()));
        let vaults = Arc::new(Vaults::with_keyring(Arc::clone(&keyring) as _));
        let vault = dir.path().join("l'été vault");
        std::fs::create_dir(&vault).unwrap();
        let forget = || {
            let args = LockArgs {
                vault: vault.clone().into(),
            };
            vaults.forget(&args, &app)
        };
        assert!(forget().is_err(), "none is kept");
        let id = known_by(&vault);
        assert!(!id.contains("vault") && !id.contains('/'), "{id}");
        passphrases::note(&app, REMEMBERED, &id, true);
        forget().unwrap();
        assert_eq!(*keyring.0.lock(), [id]);
        assert!(passphrases::remembered(&app, REMEMBERED).is_empty());
    }
}
