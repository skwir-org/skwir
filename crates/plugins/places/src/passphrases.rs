//! An encrypted volume's passphrase kept in the desktop's keyring, when
//! the user asked (ADR-088). Opening a locked volume tries the keyring
//! first: Skwir's own passphrase for it, then (Linux) one GVfs kept when
//! Nautilus was told to remember it, read only; the window is asked where
//! none is kept or the one given was refused, offering to remember the
//! answer, which is kept once it unlocked the volume. A volume is known by
//! its container's UUID, as GVfs knows it: a drive that only claims the
//! UUID gets a passphrase that fails here, on this machine.
//!
//! Where the system asks itself and remembers (Windows' BitLocker), none
//! of this runs: `skwir_platform::places::SYSTEM_ASKS`.

use std::sync::Arc;

use skwir_core::app::{App, SecretAnswer};
use skwir_core::cancel::CancelToken;
use skwir_core::words;
use skwir_core::words::{Arg, Words};
pub use skwir_platform::passphrases::Keyring;
use skwir_platform::passphrases::{self, Opening, Own};

/// Where Skwir's own passphrases are in the keyring: one record per
/// volume, by its UUID.
pub const SETTING: &str = "places.passphrases";

/// The volumes whose passphrase Skwir keeps in the keyring, by their
/// container's UUID: never a passphrase (ADR-088).
pub const REMEMBERED: &str = "places.remembered";

/// How many passphrases the user may type that are refused before the
/// volume is left locked.
const TYPED: usize = 3;

/// Under Remember, while it is on: what remembering the passphrase means.
fn what_keeping_means() -> Words {
    words!(
        places_keeping =
            "Once remembered, anyone who can open your keyring can unlock this volume.",
        note = "Under Remember, while it is on, in the question asking a volume's passphrase."
    )
}

/// The desktop's keyring, with what GVfs keeps there for a volume.
pub struct Desktop;

impl Keyring for Desktop {
    fn own(&self, uuid: &str) -> Option<String> {
        Own { setting: SETTING }.own(uuid)
    }

    fn desktop(&self, uuid: &str) -> Option<String> {
        match skwir_platform::secrets::lookup_volume(uuid) {
            Ok(found) => found.map(|secret| secret.expose().to_owned()),
            Err(error) => {
                tracing::debug!("the keyring was not read: {error:#}");
                None
            }
        }
    }

    fn keep(&self, uuid: &str, label: &str, passphrase: &str) -> anyhow::Result<()> {
        Own { setting: SETTING }.keep(uuid, label, passphrase)
    }

    fn forget(&self, uuid: &str) -> anyhow::Result<()> {
        Own { setting: SETTING }.forget(uuid)
    }
}

/// The image files whose volume's passphrase Skwir keeps, each by a hash
/// of its path (never the path: the settings name no file), with the
/// UUID of its container: what the image's own menu forgets.
pub const IMAGES: &str = "places.remembered_images";

/// What an image file at `path` is noted by: a hash of its path, as the
/// system compares names. Reached through a link, it is another path, and
/// its menu offers no Forget there (Settings › Privacy forgets it).
pub fn image_known_by(path: &std::path::Path) -> String {
    // As the system compares names: `Disk.dmg` is `disk.dmg` on a Mac.
    blake3::hash(
        skwir_core::os_path::as_compared(path)
            .as_os_str()
            .as_encoded_bytes(),
    )
    .to_hex()
    .to_string()
}

/// The UUID of the volume of the image at `path`, where Skwir keeps its
/// passphrase.
pub fn image_kept(app: &App, path: &std::path::Path) -> Option<String> {
    let images: toml::Table = app.settings.get(IMAGES).unwrap_or_default();
    let uuid = images.get(&image_known_by(path))?.as_str()?.to_owned();
    remembered(app).contains(&uuid).then_some(uuid)
}

/// Note that the image at `path`, just opened, holds the volume `uuid`
/// where Skwir keeps its passphrase: its menu then offers to forget it.
/// Where it is not kept, what was noted there is let go: it told of another
/// image, since moved from this path.
pub fn note_image(app: &App, path: &std::path::Path, uuid: &str) {
    let mut images: toml::Table = app.settings.get(IMAGES).unwrap_or_default();
    let known = image_known_by(path);
    if remembered(app).iter().any(|kept| kept == uuid) {
        let held = images.insert(known, toml::Value::String(uuid.to_owned()));
        if held.is_some_and(|held| held.as_str() == Some(uuid)) {
            return;
        }
    } else if images.remove(&known).is_none() {
        return;
    }
    app.settings.set(IMAGES, toml::Value::Table(images));
    if let Err(error) = app.settings.save() {
        tracing::warn!("which image holds a kept passphrase was not saved: {error:#}");
    }
}

/// The volumes whose passphrase Skwir keeps, by UUID.
pub fn remembered(app: &App) -> Vec<String> {
    passphrases::remembered(app, REMEMBERED)
}

/// Note in the plugin's data that Skwir keeps a passphrase for `uuid`
/// (`kept`), or no longer: its UUID alone.
pub fn note(app: &App, uuid: &str, kept: bool) {
    passphrases::note(app, REMEMBERED, uuid, kept);
    // Forgotten: no image's menu offers it.
    if !kept {
        let mut images: toml::Table = app.settings.get(IMAGES).unwrap_or_default();
        let before = images.len();
        images.retain(|_, held| held.as_str() != Some(uuid));
        if images.len() != before {
            app.settings.set(IMAGES, toml::Value::Table(images));
            if let Err(error) = app.settings.save() {
                tracing::warn!("which images hold a kept passphrase was not saved: {error:#}");
            }
        }
    }
}

/// The locked volume to open: what the question calls it (its label as
/// written, or Skwir's words for one without, `4 TB encrypted`; `None`:
/// "this volume"), and its UUID where known (what its passphrase is kept
/// by).
pub struct Locked<'a> {
    pub title: Option<&'a Words>,
    pub uuid: Option<&'a str>,
}

/// `title` as an argument of a sentence: a volume's label, as written,
/// is a name, quoted and isolated; Skwir's words for a volume without one
/// are words, said in the sentence's language (words.md: words said for
/// the window never become a `Name`).
pub(crate) fn named(title: &Words) -> Arg {
    if title.is_message() {
        Arg::Words(Box::new(title.clone()))
    } else {
        Arg::Name(title.english())
    }
}

/// Open `volume` with the passphrase the keyring keeps for it, else one
/// the user types (`skwir_platform::passphrases`), asked again while
/// refused ([`TYPED`] times at most). `open` is the system's
/// (`skwir_platform::places::unlock`, a test's). `None` when the user
/// cancelled or `cancel` came.
///
/// # Errors
/// What `open` answered other than a refusal, or the last refusal.
pub fn open_kept_or_asked<T>(
    app: &App,
    keyring: &Arc<dyn Keyring>,
    volume: &Locked<'_>,
    cancel: &CancelToken,
    open: impl Fn(&str) -> anyhow::Result<T>,
) -> anyhow::Result<Option<T>> {
    let label = match volume.title {
        Some(title) => words!(
            places_keyring_label = "Skwir: { $volume } (encrypted volume)",
            volume = title.clone(),
            note = "What the desktop's keyring shows for a volume's passphrase Skwir keeps. volume: its label, as written, or what Skwir calls a volume without one (4 TB encrypted)."
        ),
        None => words!(
            places_keyring_label_this = "Skwir: this volume (encrypted volume)",
            note = "What the desktop's keyring shows for a volume's passphrase Skwir keeps, the volume unnamed."
        ),
    };
    let opening = Opening {
        keyring,
        noted: REMEMBERED,
        id: volume.uuid,
        label,
        tries: TYPED,
        ask: &|refused| asked(app, volume, refused, cancel),
        refused: skwir_platform::places::is_refused,
        not_kept: |error| {
            words!(
                places_passphrase_not_remembered = "The passphrase was not remembered: { $error }",
                error = error,
                note = "The error: why the keyring did not keep it."
            )
        },
    };
    passphrases::open_kept_or_asked(app, &opening, cancel, open)
}

/// Ask the window for `volume`'s passphrase, offering Remember where its
/// UUID is known; `refused` says the last one was. `None` for Cancel, no
/// window, or `cancel`.
fn asked(
    app: &App,
    volume: &Locked<'_>,
    refused: bool,
    cancel: &CancelToken,
) -> Option<SecretAnswer> {
    let title = match (volume.title, refused) {
        (Some(title), true) => words!(
            places_unlock_refused = "Unlock { $volume }: that passphrase was not accepted",
            volume = named(title),
            note = "The question asking a volume's passphrase again. volume: its label, quoted, or what Skwir calls a volume without one (4 TB encrypted)."
        ),
        (Some(title), false) => words!(
            places_unlock_ask = "Unlock { $volume }",
            volume = named(title),
            note = "The question asking a volume's passphrase. volume: its label, quoted, or what Skwir calls a volume without one (4 TB encrypted)."
        ),
        (None, true) => words!(
            places_unlock_this_refused = "Unlock “this volume”: that passphrase was not accepted",
            note = "The question asking an unnamed volume's passphrase again."
        ),
        (None, false) => words!(
            places_unlock_this = "Unlock “this volume”",
            note = "The question asking an unnamed volume's passphrase."
        ),
    };
    passphrases::asked(
        app,
        title,
        words!(
            places_unlock_accept = "Unlock",
            note = "The button of the question asking a volume's passphrase."
        ),
        volume.uuid.map(|_| what_keeping_means()),
        cancel,
    )
}
