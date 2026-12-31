//! Settings › Privacy's list of the passwords Skwir keeps in the
//! keyring because the user asked it to remember them (ADR-172, 16): each
//! plugin says which it keeps (`Registry::remembered`), the keyring names
//! them, and each row forgets its own, clicked twice. Nothing here names a
//! plugin.
//!
//! The keyring is read on a worker, never while the list is drawn: the
//! list answers what was read last and reads again when what is kept
//! changed or what was read is old. A locked keyring is never unlocked by
//! opening Settings: the list says it is locked, with a button that asks
//! the keyring's own window, and shows no row it cannot name (a server's
//! is named by its owner, without the keyring). No password is ever read.
//! An agent is told no name, and asks the keyring nothing.

use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::remembered::{Kept, Remembered};
use skwir_core::settings::{RecordField, RecordSource, SettingSpec};
use skwir_core::words;
use skwir_core::words::Words;

/// The setting the list is, on the Privacy page: never saved, its records
/// the owners'.
pub const KEY: &str = "privacy.remembered";

/// What lists them, and forgets one.
pub(crate) static SOURCE: std::sync::LazyLock<RecordSource> = std::sync::LazyLock::new(|| {
    RecordSource::new("ui.remembered", "", "", "ui.forget_remembered").forgetting()
});

/// How old what was read may be before the list reads again as it is
/// asked: a name changed in the keyring's own window shows within it.
const FRESH: Duration = Duration::from_secs(30);

/// One password kept, as an owner says: who keeps it and what.
#[derive(Clone, PartialEq, Eq)]
struct Owned {
    owner: Arc<str>,
    kept: Kept,
}

/// What the keyring said, of what was kept when it was asked.
#[derive(Clone)]
enum Said {
    /// Each one's name there (`None`: not kept there; empty: no name).
    Names(Vec<Option<String>>),
    Locked,
    /// It did not answer: why.
    Failed(String),
}

#[derive(Default)]
struct Read {
    /// What was kept when the keyring was last asked, and what it said.
    asked: Vec<Owned>,
    said: Option<Said>,
    at: Option<Instant>,
    /// A read under way.
    reading: bool,
}

static READ: std::sync::LazyLock<Mutex<Read>> = std::sync::LazyLock::new(Mutex::default);

/// What reads the keyring's names: the system's, or a test's, which never
/// asks the machine's keyring.
type Reader =
    fn(&[skwir_platform::secrets::SecretRef<'_>]) -> anyhow::Result<skwir_platform::secrets::Names>;

static READER: std::sync::OnceLock<Reader> = std::sync::OnceLock::new();

fn reader() -> Reader {
    *READER.get_or_init(|| skwir_platform::secrets::names)
}

/// What every owner keeps now, from their memory, their groups in order.
fn kept_now(app: &App) -> (Vec<Owned>, Vec<(Arc<str>, Remembered)>) {
    let mut owners = app.registry.remembered.all_owned();
    owners.sort_by_key(|(_, remembered)| remembered.order);
    let kept = owners
        .iter()
        .flat_map(|(owner, remembered)| {
            (remembered.kept)(app).into_iter().map(|kept| Owned {
                owner: Arc::clone(owner),
                kept,
            })
        })
        .collect();
    (kept, owners)
}

/// A record's id: its owner, then the owner's id for it.
fn record_id(owned: &Owned) -> String {
    format!("{}:{}", owned.owner, owned.kept.id)
}

/// Ask the keyring again what it calls what is kept, on a worker, unless
/// it is being asked; the list is said changed once it answers.
fn read_again(app: &App, kept: Vec<Owned>) {
    {
        let mut read = READ.lock();
        if read.reading {
            return;
        }
        read.reading = true;
    }
    let weak = app.weak();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "remembered-names",
        app.lifetime().child(),
        move || {
            let refs: Vec<skwir_platform::secrets::SecretRef<'_>> = kept
                .iter()
                .map(|owned| skwir_platform::secrets::SecretRef {
                    setting: &owned.kept.setting,
                    record: &owned.kept.record,
                    field: &owned.kept.field,
                })
                .collect();
            let said = if refs.is_empty() {
                Said::Names(Vec::new())
            } else {
                match reader()(&refs) {
                    Ok(skwir_platform::secrets::Names::Read(names)) => Said::Names(names),
                    Ok(skwir_platform::secrets::Names::Locked) => Said::Locked,
                    Err(error) => Said::Failed(format!("{error:#}")),
                }
            };
            drop(refs);
            {
                let mut read = READ.lock();
                read.reading = false;
                read.asked = kept;
                read.said = Some(said);
                read.at = Some(Instant::now());
            }
            SOURCE.changed();
            if let Some(app) = weak.upgrade() {
                app.wake();
            }
        },
    );
}

/// What is kept changed since the keyring was asked (a password
/// remembered or forgotten elsewhere, a plugin turned off): the list is
/// said changed, which asks it again. Cheap: from the owners' memory.
pub(crate) fn follow(app: &App) {
    let (kept, _) = kept_now(app);
    let read = READ.lock();
    if read.said.is_some() && read.asked != kept {
        drop(read);
        SOURCE.changed();
    }
}

/// Forget what is read: the next list asks the keyring again.
fn stale() {
    READ.lock().at = None;
}

/// The groups of what is `kept`, each owner's that keeps one.
fn groups(kept: &[Owned], owners: &[(Arc<str>, Remembered)]) -> Vec<serde_json::Value> {
    owners
        .iter()
        .filter(|(owner, _)| kept.iter().any(|owned| &owned.owner == owner))
        .map(|(owner, remembered)| {
            serde_json::json!({ "id": owner.as_ref(), "title": remembered.group.to_data() })
        })
        .collect()
}

/// The list as it stands: `{ records, groups, note }` (see
/// `RecordSource`), from what was read last; asks again where that is
/// old or what is kept changed. Answered on the window's thread. An
/// agent's call is told each one's id and group alone: the keyring's names
/// say what the user locks away (a drive's, a vault's folder).
pub(crate) fn records(app: &App) -> serde_json::Value {
    let (kept, owners) = kept_now(app);
    if skwir_core::permissions::agent_call().is_some() {
        let records: Vec<serde_json::Value> = kept
            .iter()
            .map(|owned| {
                serde_json::json!({ "id": record_id(owned), "group": owned.owner.as_ref() })
            })
            .collect();
        return serde_json::json!({ "records": records, "groups": groups(&kept, &owners) });
    }
    let (said, asked, fresh) = {
        let read = READ.lock();
        (
            read.said.clone(),
            read.asked.clone(),
            read.at.is_some_and(|at| at.elapsed() < FRESH),
        )
    };
    if !(fresh && asked == kept) {
        read_again(app, kept.clone());
    }
    // What the keyring said of each, where it was asked of it.
    let name_read = |owned: &Owned| -> Option<Option<String>> {
        let Some(Said::Names(names)) = &said else {
            return None;
        };
        asked
            .iter()
            .position(|a| a == owned)
            .and_then(|at| names.get(at).cloned())
    };
    let mut records = Vec::new();
    let mut unnamed = false;
    // What the keyring read names nothing: said so, never hidden.
    let without = || {
        words!(
            remembered_unnamed = "Without a name",
            note = "In the list of passwords Skwir remembers, in Settings, Privacy: one the keyring gives no name, and Skwir knows none for."
        )
    };
    for owned in &kept {
        let (name, detail) = match name_read(owned) {
            Some(Some(label)) if !label.is_empty() => (Some(Words::name_alone(label)), None),
            Some(Some(_)) => (Some(owned.kept.name.clone().unwrap_or_else(without)), None),
            // Noted, but no longer in the keyring (removed in its window):
            // Forget takes the note away.
            Some(None) => (
                Some(owned.kept.name.clone().unwrap_or_else(without)),
                Some(words!(
                    remembered_not_in_keyring = "No longer in your keyring",
                    note = "Under a password in the list of those Skwir remembers, in Settings, Privacy: Skwir noted it, but the keyring no longer has it (removed in the keyring's own window)."
                )),
            ),
            None => (owned.kept.name.clone(), None),
        };
        let Some(name) = name else {
            unnamed = true;
            continue;
        };
        let mut record = serde_json::json!({
            "id": record_id(owned),
            "group": owned.owner.as_ref(),
            "name": name.to_data(),
            "asks": skwir_core::remembered::consequence().to_data(),
        });
        if let Some(detail) = detail {
            record["detail"] = detail.to_data();
        }
        records.push(record);
    }
    // What could not be named: the keyring locked, not answering, or not
    // read yet.
    if unnamed {
        let (detail, actions) = match &said {
            Some(Said::Locked) => (
                words!(
                    remembered_locked =
                        "Your keyring is locked: unlock it to see the passwords Skwir keeps there.",
                    note = "In the list of passwords Skwir remembers, in Settings, Privacy, while the desktop's keyring is locked."
                ),
                vec![serde_json::json!({
                    "label": words!(
                        remembered_unlock = "Unlock Keyring",
                        note = "A button in the list of passwords Skwir remembers: unlock the desktop's keyring, in its own window, to list them."
                    )
                    .to_data(),
                    "command": "ui.unlock_keyring",
                })],
            ),
            Some(Said::Failed(error)) => (
                words!(
                    remembered_unread = "Your keyring did not answer: { $error }",
                    error = error.clone(),
                    note = "In the list of passwords Skwir remembers, in Settings, Privacy: the desktop's keyring could not be read. error: why, as the keyring said."
                ),
                Vec::new(),
            ),
            _ => (
                words!(
                    remembered_reading = "Reading your keyring…",
                    note = "In the list of passwords Skwir remembers, in Settings, Privacy, while the desktop's keyring is read."
                ),
                Vec::new(),
            ),
        };
        records.push(serde_json::json!({
            "id": "keyring",
            "name": words!(
                remembered_keyring = "Keyring",
                note = "A line of the list of passwords Skwir remembers, in Settings, Privacy, saying how the desktop's keyring stands (locked, not answering, being read)."
            )
            .to_data(),
            "detail": detail.to_data(),
            "wraps": true,
            "fixed": true,
            "actions": actions,
        }));
    }
    serde_json::json!({
        "records": records,
        "groups": groups(&kept, &owners),
        "note": words!(
            remembered_note = "Agents may ask to forget one: you answer each in the window. A password another program keeps (one Nautilus remembered) is not listed, and Skwir never forgets it.",
            note = "Under the list of passwords Skwir remembers, in Settings, Privacy. Nautilus is a program's name."
        )
        .to_data(),
    })
}

/// Forget the password of the record `id` (the list's Remove, clicked
/// twice): on a worker, its owner's own forgetting; said where it fails.
pub(crate) fn forget(app: &App, id: &str) -> anyhow::Result<()> {
    let (owner, kept) = id
        .split_once(':')
        .ok_or_else(|| anyhow::anyhow!("no such password: {id}"))?;
    let remembered = app
        .registry
        .remembered
        .all_owned()
        .into_iter()
        .find(|(o, _)| o.as_ref() == owner)
        .map(|(_, remembered)| remembered)
        .ok_or_else(|| anyhow::anyhow!("no such password: {id}"))?;
    let (kept, weak) = (kept.to_owned(), app.weak());
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Visible,
        "remembered-forget",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if let Err(error) = (remembered.forget)(&app, &kept) {
                app.notify(
                    NotifyLevel::Error,
                    words!(
                        remembered_not_forgotten = "The password was not forgotten: { $error }",
                        error = error,
                        note = "The error: why the keyring did not forget a password Skwir kept, from the list in Settings, Privacy."
                    ),
                );
            }
            stale();
            SOURCE.changed();
            app.wake();
        },
    );
    Ok(())
}

/// Unlock the keyring in its own window, then list again.
pub(crate) fn unlock(app: &App) {
    let weak = app.weak();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Visible,
        "keyring-unlock",
        app.lifetime().child(),
        move || {
            let unlocked = skwir_platform::secrets::unlock();
            let Some(app) = weak.upgrade() else { return };
            if let Err(error) = unlocked {
                app.notify(
                    NotifyLevel::Error,
                    words!(
                        remembered_not_unlocked = "The keyring was not unlocked: { $error }",
                        error = error,
                        note = "The error: why the desktop's keyring was not unlocked, from the list of passwords Skwir remembers."
                    ),
                );
            }
            stale();
            SOURCE.changed();
            app.wake();
        },
    );
}

/// The setting, on the Privacy page.
pub(crate) fn spec() -> SettingSpec {
    SettingSpec::records(
        KEY,
        words!(
            remembered_title = "Remembered passwords",
            note = "A list's title in Settings, Privacy: the passwords Skwir keeps in the desktop's keyring because the user asked it to remember them."
        ),
        (
            words!(
                remembered_description = "The passwords Skwir keeps in your keyring because you asked it to remember them: of encrypted drives and disk images, vaults and servers.",
                note = "The description of the list of passwords Skwir remembers, in Settings, Privacy."
            ),
            words!(
                remembered_description_more = "Forget removes one from the keyring, and Skwir cannot bring it back: you are asked for it the next time it is needed. Anyone who can open your keyring can read what it keeps.",
                note = "More of the description of the list of passwords Skwir remembers."
            ),
        ),
        Words::default(),
        vec![
            RecordField::text(
                "name",
                words!(
                    remembered_column_name = "Name",
                    note = "A column of the list of passwords Skwir remembers: what the keyring calls each."
                ),
                Words::default(),
                Words::default(),
            ),
            RecordField::text(
                "detail",
                words!(
                    remembered_column_detail = "Note",
                    note = "A column of the list of passwords Skwir remembers: what is said of one (no longer in the keyring)."
                ),
                Words::default(),
                Words::default(),
            ),
        ],
    )
    .records_kept_by(SOURCE.clone())
    .page(skwir_core::settings::page::PRIVACY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_core::remembered::{Kept, Remembered};
    use skwir_platform::secrets::{Names, SecretRef};

    /// What the stand-in keyring says: locked while `LOCKED`, else each
    /// record named after it, but `gone`'s.
    static LOCKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

    #[allow(
        clippy::unnecessary_wraps,
        reason = "a reader's signature: the system's may fail"
    )]
    fn stand_in(at: &[SecretRef<'_>]) -> anyhow::Result<Names> {
        if LOCKED.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(Names::Locked);
        }
        Ok(Names::Read(
            at.iter()
                .map(|at| (at.record != "gone").then(|| format!("Skwir: {} (vault)", at.record)))
                .collect(),
        ))
    }

    fn answered(app: &App) -> serde_json::Value {
        let before = SOURCE.revision();
        let first = records(app);
        let deadline = Instant::now() + Duration::from_secs(10);
        while SOURCE.revision() == before && READ.lock().reading {
            assert!(Instant::now() < deadline, "never read");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = first;
        records(app)
    }

    fn names(answer: &serde_json::Value) -> Vec<String> {
        answer["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let name: Words = serde_json::from_value(r["name"].clone()).unwrap();
                name.english()
            })
            .collect()
    }

    /// Locked, the list names only what its owner names, and offers to
    /// unlock; unlocked, the keyring's names, one gone from it said so;
    /// Forget runs the owner's, by the record's id.
    #[test]
    fn the_list_names_what_the_keyring_names() {
        READER.set(stand_in).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let forgotten = Arc::new(Mutex::new(Vec::<String>::new()));
        let kept = |id: &str, name: Option<&str>| Kept {
            id: id.to_owned(),
            setting: "probe.passwords".to_owned(),
            record: id.to_owned(),
            field: "password".to_owned(),
            name: name.map(Words::name_alone),
        };
        let held = vec![
            kept("photos", None),
            kept("gone", None),
            kept("nas", Some("smb://nas")),
        ];
        let forgets = Arc::clone(&forgotten);
        app.registry.remembered.add(
            "probe",
            Remembered {
                group: Words::name_alone("Probes"),
                order: 1,
                kept: Arc::new(move |_| held.clone()),
                forget: Arc::new(move |_, id| {
                    forgets.lock().push(id.to_owned());
                    Ok(())
                }),
            },
        );
        let locked = answered(&app);
        assert_eq!(names(&locked), ["smb://nas", "Keyring"]);
        let keyring = &locked["records"][1];
        assert_eq!(keyring["fixed"], true);
        assert_eq!(keyring["actions"][0]["command"], "ui.unlock_keyring");
        assert_eq!(locked["groups"][0]["id"], "probe");
        LOCKED.store(false, std::sync::atomic::Ordering::SeqCst);
        stale();
        let open = answered(&app);
        assert_eq!(
            names(&open),
            [
                "Skwir: photos (vault)",
                "Without a name",
                "Skwir: nas (vault)"
            ]
        );
        let gone: Words = serde_json::from_value(open["records"][1]["detail"].clone()).unwrap();
        assert_eq!(gone.english(), "No longer in your keyring");
        assert_eq!(open["records"][1]["id"], "probe:gone");
        forget(&app, "probe:photos").unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while forgotten.lock().is_empty() {
            assert!(Instant::now() < deadline, "never forgotten");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*forgotten.lock(), ["photos"]);
        assert!(forget(&app, "nobody:photos").is_err());
    }
}
