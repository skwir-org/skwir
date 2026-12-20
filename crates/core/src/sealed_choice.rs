//! What the user chooses of how previews of encrypted drives are kept
//! (ADR-172, 3): the setting, for every one; a drive's own menu, for it
//! alone; and forgetting what was kept of one.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::app::NotifyLevel;
use crate::command::{Invocation, Outcome, Topic};
use crate::fs::reach::Reads;
use crate::registry::{ChoiceLook, MenuItem, Place, Submenu};
use crate::scheduler::Priority;
use crate::sealed::Keeping;
use crate::settings::{ENCRYPTED_PREVIEWS, ENCRYPTED_PREVIEWS_OF, SettingSpec, page};
use crate::words::{Folder, Words};
use crate::{App, words};

/// How one drive's previews are kept.
const KEEP: &str = "encrypted.previews";
/// Forget what was kept of one drive.
const FORGET: &str = "encrypted.forget_previews";

#[derive(Deserialize, schemars::JsonSchema)]
struct KeepArgs {
    /// The volume, by the id its place's menu gives it.
    volume: String,
    /// How its previews are kept; as the setting says where left out.
    #[serde(default)]
    keep: Option<Keep>,
}

/// [`Keeping`], as the command takes it.
#[derive(Clone, Copy, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Keep {
    /// Encrypted, the key in a hidden file on the drive.
    Drive,
    /// Encrypted, the key in the user's keyring.
    Keyring,
    /// In memory, while the drive is open.
    Memory,
    /// As any file's: readable while the drive is locked.
    Open,
}

impl From<Keep> for Keeping {
    fn from(keep: Keep) -> Self {
        match keep {
            Keep::Drive => Self::Drive,
            Keep::Keyring => Self::Keyring,
            Keep::Memory => Self::Memory,
            Keep::Open => Self::Open,
        }
    }
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ForgetArgs {
    /// The volume, by the id its place's menu gives it.
    volume: String,
}

/// What was chosen for one drive alone, by its id.
fn chosen_alone(app: &App) -> HashMap<String, String> {
    app.settings
        .get::<HashMap<String, String>>(ENCRYPTED_PREVIEWS_OF)
        .unwrap_or_default()
}

/// The choice for the volume `id`: its own, else the setting's.
pub(crate) fn chosen(app: &App, id: &str) -> Keeping {
    let alone = chosen_alone(app).get(id).and_then(|id| Keeping::of_id(id));
    alone
        .or_else(|| Keeping::of_id(&app.settings.get::<String>(ENCRYPTED_PREVIEWS)?))
        .unwrap_or_default()
}

/// Whether this system tells which volumes are encrypted yet
/// (`fs::confidential`): elsewhere nothing here is offered.
const TOLD: bool = cfg!(target_os = "linux");

/// The commands' answer where it does not.
fn told() -> std::io::Result<()> {
    if TOLD {
        return Ok(());
    }
    Err(crate::system::not_yet_words(words!(
        encrypted_previews_not_yet =
            "Protecting the previews of encrypted drives is not available on { $system } yet",
        system = crate::system::named(),
        note = "An error. system: macOS or Windows."
    )))
}

/// Declare the setting, warning of what its value leaves readable.
pub(crate) fn declare(app: &App) {
    if !TOLD {
        return;
    }
    let open =
        app.settings.get::<String>(ENCRYPTED_PREVIEWS).as_deref() == Some(Keeping::Open.id());
    let spec = SettingSpec::choice_words(
            ENCRYPTED_PREVIEWS,
            words!(settings_encrypted_previews = "Previews of encrypted drives"),
            (
                words!(
                    settings_encrypted_previews_description = "How Skwir keeps the thumbnails and previews of an encrypted drive or vault, so that nobody sees them here while it is locked.",
                    note = "A setting's description. Here: on this computer. A vault is an encrypted folder."
                ),
                words!(
                    settings_encrypted_previews_description_more = "With the key on the drive, a small hidden file is written there; in your keyring, nothing is written on the drive. Not protected: the thumbnails and files' names can be seen here while the drive is locked.",
                    note = "What a setting's description says after its first sentence, in its tooltip. The key, the keyring and Not protected are its choices."
                ),
            ),
            Keeping::default().id(),
            vec![
                (
                    Keeping::Drive.id(),
                    words!(
                        settings_encrypted_previews_drive = "Key on the drive",
                        note = "A choice of how previews of encrypted drives are kept: encrypted, with a key in a hidden file on that drive."
                    ),
                ),
                (
                    Keeping::Keyring.id(),
                    words!(
                        settings_encrypted_previews_keyring = "Key in my keyring",
                        note = "A choice of how previews of encrypted drives are kept: encrypted, with a key in the desktop's keyring."
                    ),
                ),
                (
                    Keeping::Memory.id(),
                    words!(
                        settings_encrypted_previews_memory = "Not kept",
                        note = "A choice of how previews of encrypted drives are kept: in memory, while the drive is open."
                    ),
                ),
                (
                    Keeping::Open.id(),
                    words!(
                        settings_encrypted_previews_open = "Not protected",
                        note = "A choice of how previews of encrypted drives are kept: as any file's, readable while the drive is locked."
                    ),
                ),
            ],
        )
        .page(page::PRIVACY);
    app.settings.declare(if open {
        spec.warning(words!(
            settings_encrypted_previews_warning = "The thumbnails of encrypted drives and their files' names can be read on this computer while the drives are locked.",
            note = "A warning under the setting Previews of encrypted drives, while Not protected is chosen."
        ))
    } else {
        spec
    });
}

/// The choice changed: the setting's warning, the places' menus, and what
/// holds something of a volume in memory follow it.
pub(crate) fn changed(app: &App) {
    declare(app);
    let keeper = Arc::clone(app.cache.keeper());
    app.scheduler.spawn(
        Priority::Background,
        "encrypted.choice",
        app.lifetime().child(),
        move || keeper.tell(),
    );
    app.wake();
}

/// The menu of each of `places` that is an encrypted volume open now: how
/// its previews are kept, and forgetting them. Asked again, it is made
/// anew. No volume is asked.
pub fn offer(app: &App, places: &mut [Place]) {
    let mounts = app.cache.keeper().confidential_mounts();
    let alone = chosen_alone(app);
    for place in places {
        place
            .menu
            .retain(|item| ![KEEP, FORGET].contains(&item.command.name.as_ref()));
        let Some(point) = place.location.path() else {
            continue;
        };
        if let Some((_, id)) = mounts.iter().find(|(at, _)| *at == point) {
            let own = alone.get(id).and_then(|id| Keeping::of_id(id));
            place.menu.extend(items(id, own));
        }
    }
}

fn items(id: &str, own: Option<Keeping>) -> Vec<MenuItem> {
    let named = words!(
        encrypted_previews_choice = "Cached Previews",
        note = "An encrypted drive's menu: how the thumbnails and previews of its files are kept on this computer."
    );
    let values = [
        (
            None,
            words!(
                encrypted_previews_as_in_settings = "As in Settings",
                note = "An encrypted drive's menu, under Cached Previews: kept as the setting says for every drive."
            ),
        ),
        (
            Some(Keeping::Drive),
            words!(
                encrypted_previews_drive = "Key on the Drive",
                note = "An encrypted drive's menu, under Cached Previews: encrypted, with a key in a hidden file on that drive."
            ),
        ),
        (
            Some(Keeping::Keyring),
            words!(
                encrypted_previews_keyring = "Key in My Keyring",
                note = "An encrypted drive's menu, under Cached Previews: encrypted, with a key in the desktop's keyring."
            ),
        ),
        (
            Some(Keeping::Memory),
            words!(
                encrypted_previews_memory = "Not Kept",
                note = "An encrypted drive's menu, under Cached Previews: in memory, while the drive is open."
            ),
        ),
        (
            Some(Keeping::Open),
            words!(
                encrypted_previews_open = "Not Protected",
                note = "An encrypted drive's menu, under Cached Previews: kept as any file's, readable while the drive is locked."
            ),
        ),
    ];
    let submenu = Submenu::new(
        KEEP,
        words!(
            encrypted_previews_submenu = "Cached Previews",
            note = "An encrypted drive's menu: the row of the submenu choosing how the thumbnails and previews of its files are kept."
        ),
    );
    let forget = MenuItem::new(
        "place",
        words!(
            encrypted_forget_previews_menu = "Forget Cached Previews",
            note = "An encrypted drive's menu: deletes the thumbnails and previews kept of its files, and their key."
        ),
        "",
        529,
        Invocation::new(FORGET).with("volume", id),
    );
    values
        .into_iter()
        .zip(520..)
        .map(|((keep, title), order)| {
            let mut command = Invocation::new(KEEP).with("volume", id);
            if let Some(keep) = keep {
                command = command.with("keep", keep.id());
            }
            MenuItem::new("place", title, "", order, command)
                // In words: rows, the submenu's own row saying the one set.
                .value_of(KEEP, named.clone(), ChoiceLook::Icons, keep == own)
                .submenu(submenu.clone())
        })
        .chain([forget])
        .collect()
}

pub(crate) fn register(app: &App) {
    app.commands.register::<KeepArgs, _>(
        "core",
        Topic::Places,
        KEEP,
        words!(encrypted_previews_command = "Choose how an encrypted drive's previews are kept"),
        words!(
            encrypted_previews_command_description = "Keep the thumbnails and previews of one encrypted drive or vault otherwise than the setting says, or as it says again"
        ),
        |args, app| {
            told()?;
            let mut alone = chosen_alone(app);
            let before = chosen(app, &args.volume);
            match args.keep {
                Some(keep) => alone.insert(args.volume.clone(), Keeping::from(keep).id().to_owned()),
                None => alone.remove(&args.volume),
            };
            app.settings
                .set(ENCRYPTED_PREVIEWS_OF, toml::Value::try_from(alone)?);
            changed(app);
            let now = chosen(app, &args.volume);
            if now == Keeping::Open && before != now {
                let volume = open_at(app, &args.volume);
                app.notify(NotifyLevel::Warning, left_readable(volume));
            }
            if !crate::scheduler::on_window_thread() {
                save(app)?;
                return Ok(Outcome::Done);
            }
            let weak = app.weak();
            app.scheduler.spawn(
                Priority::Normal,
                "encrypted.keep",
                app.lifetime().child(),
                move || {
                    if let Some(app) = weak.upgrade()
                        && let Err(error) = save(&app)
                    {
                        app.notify(
                            NotifyLevel::Error,
                            words!(
                                encrypted_previews_not_saved = "How this drive's previews are kept was not saved: { $error }",
                                error = error,
                                note = "An error: the choice made in an encrypted drive's menu holds until Skwir quits. error: why."
                            ),
                        );
                    }
                },
            );
            Ok(Outcome::Done)
        },
    );
    app.commands.register::<ForgetArgs, _>(
        "core",
        Topic::Places,
        FORGET,
        words!(encrypted_forget_previews = "Forget an encrypted drive's previews"),
        words!(
            encrypted_forget_previews_description = "Delete the thumbnails and previews Skwir keeps of an encrypted drive or vault that is open, and the key that protects them, on the drive or in the keyring"
        ),
        |args, app| {
            told()?;
            let Some(point) = mounted_at(app, &args.volume) else {
                anyhow::bail!(words!(
                    encrypted_forget_previews_locked = "This drive is locked or not connected",
                    note = "An error: the previews kept of an encrypted drive can only be forgotten while it is open."
                ));
            };
            if !crate::scheduler::on_window_thread() {
                forget(app, &point)?;
                return Ok(Outcome::Done);
            }
            // The drive may sleep, and the keyring ask the user first.
            let weak = app.weak();
            app.scheduler.spawn_reading(
                Reads::path(point.clone()),
                Priority::Normal,
                "encrypted.forget",
                app.lifetime().child(),
                move || {
                    let Some(app) = weak.upgrade() else {
                        return;
                    };
                    match forget(&app, &point) {
                        Ok(()) => app.notify(
                            NotifyLevel::Info,
                            words!(
                                encrypted_previews_forgotten = "The previews kept of { $drive } are forgotten",
                                drive = name_of(&point),
                                note = "A message once the thumbnails and previews kept of an encrypted drive are deleted. drive: the drive's name."
                            ),
                        ),
                        Err(error) => app.notify(
                            NotifyLevel::Error,
                            words!(
                                encrypted_previews_not_forgotten = "The previews kept of { $drive } were not forgotten: { $error }",
                                drive = name_of(&point),
                                error = error,
                                note = "An error. drive: the encrypted drive's name; error: why."
                            ),
                        ),
                    }
                },
            );
            Ok(Outcome::Done)
        },
    );
}

/// Write what was chosen for one drive, and tell the plugins. On a worker.
fn save(app: &App) -> anyhow::Result<()> {
    let saved = app.settings.save();
    app.plugins
        .settings_changed(&[ENCRYPTED_PREVIEWS_OF.to_owned()], app);
    saved
}

/// Where the confidential volume `id` is mounted, if it is open.
fn mounted_at(app: &App, id: &str) -> Option<std::path::PathBuf> {
    let mounts = app.cache.keeper().confidential_mounts();
    let (point, _) = mounts.iter().find(|(_, of)| of == id)?;
    Some(point.clone())
}

fn open_at(app: &App, id: &str) -> Option<Folder> {
    mounted_at(app, id).as_deref().map(name_of)
}

fn name_of(point: &Path) -> Folder {
    let name = point.file_name().unwrap_or(point.as_os_str());
    Folder(name.to_string_lossy().into_owned())
}

fn left_readable(drive: Option<Folder>) -> Words {
    match drive {
        Some(drive) => words!(
            encrypted_previews_left_readable = "The thumbnails of { $drive } and its files' names can now be read on this computer while it is locked",
            drive = drive,
            note = "A warning once Not Protected was chosen for an encrypted drive. drive: the drive's name."
        ),
        None => words!(
            encrypted_previews_left_readable_unnamed = "The thumbnails of this drive and its files' names can now be read on this computer while it is locked",
            note = "A warning once Not Protected was chosen for an encrypted drive that is not open now."
        ),
    }
}

/// Forget the key of the volume mounted at `point`, then delete what it
/// sealed: without the key nobody reads it, should the rest fail. On a
/// worker, in the volume's lane.
fn forget(app: &App, point: &Path) -> anyhow::Result<()> {
    let keeper = app.cache.keeper();
    let Some(volume) = keeper.volume(point) else {
        return Ok(());
    };
    if let Some(tag) = keeper.forget(&volume)? {
        app.forget_sealed_by(&tag);
        app.cache.remove_sealed(&tag);
    }
    Ok(())
}

// Linux alone tells the volumes yet.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::app::AppConfig;
    use crate::location::Location;
    use crate::sealed::{How, KEY_FILE};

    /// Two drives standing in for encrypted ones, beside an ordinary folder.
    fn drives() -> (tempfile::TempDir, [std::path::PathBuf; 3], Arc<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        let at = ["it's a drive", "another", "ordinary"].map(|name| root.join(name));
        for folder in &at {
            std::fs::create_dir(folder).unwrap();
        }
        let app = App::new(AppConfig::ephemeral(root.join("state"))).unwrap();
        let ids = ["0011", "fuse.gocryptfs:/a/b.enc"].map(str::to_owned);
        app.cache
            .keeper()
            .stand_in_at(at[..2].iter().cloned().zip(ids));
        (tmp, at, app)
    }

    fn menus(app: &App, at: &[std::path::PathBuf]) -> Vec<Vec<MenuItem>> {
        let mut places: Vec<Place> = at
            .iter()
            .map(|at| {
                let title = Words::as_written("A place");
                Place::new("devices", title, "", Location::from_path(at))
            })
            .collect();
        offer(app, &mut places);
        offer(app, &mut places);
        places.into_iter().map(|place| place.menu).collect()
    }

    /// The one choice ticked in a menu, as its command's argument.
    fn ticked(menu: &[MenuItem]) -> Option<serde_json::Value> {
        let on: Vec<_> = menu.iter().filter(|item| item.is_on()).collect();
        assert_eq!(on.len(), 1, "one is chosen");
        on[0].command.args.get("keep").cloned()
    }

    /// A drive's menu keeps it otherwise than the setting, at once, and no
    /// other; leaving one unprotected is warned of, once.
    #[test]
    fn one_drive_is_kept_otherwise_from_its_menu() {
        let (_tmp, at, app) = drives();
        let before = menus(&app, &at);
        let counts: Vec<usize> = before.iter().map(Vec::len).collect();
        assert_eq!(counts, [6, 6, 0], "an encrypted drive's alone, once each");
        assert_eq!(ticked(&before[0]), None, "as in Settings");
        let keeper = app.cache.keeper();
        assert!(keeper.is_private(&at[0]));
        for (keep, kept) in ["drive", "keyring", "memory", "open"]
            .iter()
            .zip(Keeping::ALL)
        {
            let item = before[0]
                .iter()
                .find(|item| item.command.args.get("keep").is_some_and(|k| k == keep))
                .unwrap();
            app.dispatch(&item.command).unwrap();
            assert_eq!(keeper.chosen("0011"), kept);
            let now = menus(&app, &at);
            assert_eq!(ticked(&now[0]), Some(serde_json::json!(keep)));
            assert_eq!(ticked(&now[1]), None, "the other is as it was");
        }
        assert!(!keeper.is_private(&at[0]) && keeper.is_private(&at[1]));
        app.dispatch(&before[0][4].command).unwrap();
        let warned = app.take_notifications();
        assert_eq!(warned.len(), 1, "as it became so, not again");
        assert!(matches!(warned[0].level, NotifyLevel::Warning));
        app.dispatch(&before[0][0].command).unwrap();
        assert_eq!(keeper.chosen("0011"), Keeping::Drive, "the setting's");
        assert!(chosen_alone(&app).is_empty());
    }

    /// Forgetting one drive's previews removes its key and what it sealed,
    /// the addresses of its folders too; another drive's, and an ordinary
    /// file's, stay.
    #[test]
    fn forgetting_one_drive_leaves_the_others() {
        let (_tmp, at, app) = drives();
        let slot = app.cache.namespace("previews").within("pages");
        let files = at.clone().map(|at| at.join("a file"));
        for file in &files {
            std::fs::write(file, "x").unwrap();
            slot.of(file).put(b"page", b"drawn").unwrap();
        }
        let kept = || {
            files
                .clone()
                .map(|file| slot.of(&file).get(b"page").is_some())
        };
        assert_eq!(kept(), [true; 3]);
        let place = Location::from_path(&at[0]);
        let address = app.kept_as(&place);
        let forget = &menus(&app, &at)[0][5].command;
        app.dispatch(forget).unwrap();
        assert!(!at[0].join(KEY_FILE).exists() && at[1].join(KEY_FILE).exists());
        assert_eq!(kept(), [false, true, true]);
        let How::Sealed(_) = app.cache.keeper().of(&files[0], true) else {
            panic!("another key is made once there is something to keep");
        };
        assert_eq!(kept(), [false, true, true], "what is gone stays gone");
        assert_ne!(app.kept_as(&place), address, "sealed with the new one");
        let gone = Invocation::new(FORGET).with("volume", "not open");
        assert!(app.dispatch(&gone).is_err());
    }
}
