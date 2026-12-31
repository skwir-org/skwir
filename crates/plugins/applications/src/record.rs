//! What was installed for the user without a package manager, and every
//! file written for it: a `registry.toml` beside the applications' own
//! folders, so that uninstalling takes exactly those.
//!
//! Where the desktop has an installer of its own (`handoff`), its record
//! is the one kept: the same file, layout and names, so that each lists
//! and uninstalls what the other installed. Elsewhere Skwir keeps its own,
//! laid out alike. Both are read. What another program wrote in it that
//! Skwir does not know is written back as it was; a record that does not
//! read is never written over.

use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use skwir_core::fs::file;
use skwir_core::words;
use skwir_core::words::{Folder, Name};

/// The record, beside the folders of what it lists.
pub const REGISTRY: &str = "registry.toml";
/// Held while the record is read and written again.
const LOCK: &str = ".registry.lock";
/// How long another program may hold it: what one writes takes moments.
const HELD_WITHIN: Duration = Duration::from_secs(10);
/// The largest record read.
const LARGEST: u64 = 16 * 1024 * 1024;

/// Whose record one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    /// Skwir's own.
    Own,
    /// The desktop's installer's.
    Desktop,
}

/// Where what is installed for the user goes, and its record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    /// The folder of the record and of each application's own.
    pub root: PathBuf,
    /// The user's data folder, whose `applications` and `icons` the
    /// desktop reads.
    pub data: PathBuf,
    /// What the names of the entries and icons written begin with.
    pub prefix: &'static str,
    /// What the keys that say who wrote an entry begin with.
    pub mark: &'static str,
}

impl Home {
    /// The record of `whose`; `None` without a home folder.
    pub fn of(whose: Whose) -> Option<Self> {
        let data = skwir_core::xdg::data_home()?;
        Some(match whose {
            Whose::Own => Home {
                root: skwir_core::folders::installed()?.join("applications"),
                data,
                prefix: "skwir-",
                mark: "X-Skwir",
            },
            Whose::Desktop => Home {
                root: crate::handoff::root(&data),
                data,
                prefix: crate::handoff::PREFIX,
                mark: crate::handoff::MARK,
            },
        })
    }

    /// The one a new application is recorded in: the desktop's where it
    /// has an installer (its folder is there, or it runs), else Skwir's.
    pub fn for_new() -> Option<(Whose, Self)> {
        let desktop = Home::of(Whose::Desktop)?;
        if desktop.root.is_dir() || crate::handoff::is_there() {
            return Some((Whose::Desktop, desktop));
        }
        Home::of(Whose::Own).map(|own| (Whose::Own, own))
    }

    /// The folder of the application `id`.
    pub fn folder(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    /// The desktop entry of the application `id`.
    pub fn entry(&self, id: &str) -> PathBuf {
        self.data
            .join("applications")
            .join(format!("{}{id}.desktop", self.prefix))
    }

    /// What is recorded, none where nothing is.
    ///
    /// # Errors
    /// When the record is there and does not read.
    pub fn read(&self) -> anyhow::Result<Vec<Entry>> {
        Ok(self.registry()?.apps)
    }

    fn registry(&self) -> anyhow::Result<Registry> {
        let path = self.root.join(REGISTRY);
        let unread = || {
            words!(
                applications_record_unread =
                    "The list of installed applications ({ $name }) cannot be read",
                name = Name::of(&path),
                note = "Why an application is neither installed nor uninstalled: the file that remembers what was installed is damaged, and is left as it is. name: the file's."
            )
        };
        let file = match file::open_regular(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Registry::default());
            }
            Err(error) => return Err(error).with_context(unread),
        };
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::Read::take(file, LARGEST), &mut text)
            .with_context(unread)?;
        toml::from_str(&text).with_context(unread)
    }

    /// Change the record by `change`, read again under its lock first.
    fn change(
        &self,
        change: impl FnOnce(&mut Vec<Entry>) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.root)?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.root.join(LOCK))?;
        held(&lock, HELD_WITHIN)?;
        let mut registry = self.registry()?;
        change(&mut registry.apps)?;
        registry.apps.sort_by_key(|app| app.name.to_lowercase());
        let text = toml::to_string_pretty(&registry)?;
        let mut staged = tempfile::NamedTempFile::new_in(&self.root)?;
        staged.write_all(text.as_bytes())?;
        staged.as_file().sync_all()?;
        file::take_place(staged, &self.root.join(REGISTRY))?;
        drop(lock);
        Ok(())
    }

    /// Put `after` where the record says `before` of `id`.
    ///
    /// # Errors
    /// When it says otherwise by now, or cannot be written.
    pub fn put(
        &self,
        id: &str,
        before: Option<&Entry>,
        after: Option<&Entry>,
    ) -> anyhow::Result<()> {
        self.change(|apps| {
            let there = apps.iter().position(|app| app.id == id);
            let same = match (there.map(|at| &apps[at]), before) {
                (Some(there), Some(before)) => there.is(before),
                (None, None) => true,
                _ => false,
            };
            anyhow::ensure!(same, changed_since());
            // What another program added to it stays with it.
            let rest = there.map(|at| apps.remove(at).rest);
            if let Some(after) = after {
                let mut after = after.clone();
                for (key, value) in rest.into_iter().flatten() {
                    after.rest.entry(key).or_insert(value);
                }
                apps.push(after);
            }
            Ok(())
        })
    }

    /// The paths of `app` that are this record's to remove: its own
    /// folder, entries, icons and command, each strictly inside a folder
    /// such things are in and named as this record names them. A record is
    /// a file others write, and an installer may be set to use folders of
    /// the user's choice: any other path in it is never touched, and while
    /// one is there the application is not Skwir's to remove or replace.
    ///
    /// # Errors
    /// Such a path is there: said, with who can.
    pub fn owned(&self, app: &Entry) -> anyhow::Result<Vec<PathBuf>> {
        let named = format!("{}{}", self.prefix, app.id);
        let folder = self.folder(&app.id);
        let bin = commands();
        let mut out: Vec<PathBuf> = Vec::new();
        for path in app.recorded() {
            let plain = path.is_absolute()
                && path
                    .components()
                    .all(|part| !matches!(part, Component::ParentDir | Component::CurDir));
            let stem = path.file_stem().and_then(|stem| stem.to_str());
            let ours = is_id(&app.id)
                && (*path == folder
                    || (stem == Some(&named)
                        && (path.parent() == Some(&self.data.join("applications"))
                            || path.starts_with(self.data.join("icons"))))
                    // A command: a link into its folder, and nothing else.
                    || (bin.is_some()
                        && path.parent() == bin.as_deref()
                        && std::fs::read_link(path).is_ok_and(|to| to.starts_with(&folder))));
            if path.symlink_metadata().is_err() || out.contains(path) {
                continue;
            }
            anyhow::ensure!(
                plain && ours,
                words!(
                    applications_kept_elsewhere = "{ $name } has files where Skwir changes nothing ({ $path }): use your desktop's own application installer for it",
                    name = Name(app.name.clone()),
                    path = Folder(from_home(path)),
                    note = "Why an application is neither uninstalled nor updated: the desktop's installer put it in a folder of the user's choice. name: the application's; path: the folder or file."
                )
            );
            out.push(path.clone());
        }
        Ok(out)
    }
}

/// The folder commands of the user's own are in, where the desktop's
/// installer puts a link to an application's program.
pub fn commands() -> Option<PathBuf> {
    skwir_core::environment::var("XDG_BIN_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| Some(skwir_core::os_path::home()?.join(".local").join("bin")))
}

/// Whether the file at `path` is the command the desktop's installer
/// makes for the Flatpak `id`, and nothing else: a script of one line.
pub fn runs_flatpak(path: &Path, id: &str) -> bool {
    const LARGEST: u64 = 1024;
    path.is_absolute()
        && path.parent() == commands().as_deref()
        && path
            .symlink_metadata()
            .is_ok_and(|meta| meta.is_file() && meta.len() <= LARGEST)
        && std::fs::read_to_string(path)
            .is_ok_and(|text| text.trim_end() == format!("#!/bin/sh\nexec flatpak run {id} \"$@\""))
}

/// Lock `lock`, waiting `within` at most for a program that holds it.
fn held(lock: &std::fs::File, within: Duration) -> anyhow::Result<()> {
    let until = Instant::now() + within;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(std::fs::TryLockError::Error(error)) => return Err(error.into()),
            Err(std::fs::TryLockError::WouldBlock) => anyhow::ensure!(
                Instant::now() < until,
                words!(
                    applications_record_held = "Another program is changing the list of installed applications and does not finish: try again",
                    note = "Why an application is neither installed nor uninstalled: the file that remembers what was installed stays locked."
                )
            ),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether `id` is one name, of a folder of its own.
pub fn is_id(id: &str) -> bool {
    crate::desktop_entry::id_from(id).as_deref() == Some(id)
}

/// What a step says when the record is no more what it was planned from.
pub fn changed_since() -> skwir_core::words::Words {
    words!(
        applications_record_changed = "What is installed changed meanwhile: try again",
        note = "Why an application is neither installed nor uninstalled: another program changed the list of installed applications since the review."
    )
}

/// An application installed, as recorded. The fields and what they say
/// are those the desktop's installer writes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Entry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// `app-image` or `portable` here; `flatpak` and `native` are the
    /// desktop's installer's, whose manager removes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// The name of the file it came from, and that file's SHA-256.
    #[serde(default)]
    pub source_file: String,
    #[serde(default)]
    pub sha256: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub installed_at: u64,
    /// The name of its entry, less `.desktop`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub desktop_file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub dir: Option<PathBuf>,
    /// Every path written for it.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    pub paths: Vec<PathBuf>,
    /// What else is said of it, by whoever wrote it.
    #[serde(flatten)]
    #[schemars(skip)]
    pub rest: toml::Table,
}

impl Entry {
    /// Whether it is files of the user's, which Skwir removes itself.
    pub fn is_files(&self) -> bool {
        matches!(self.family.as_deref(), Some("app-image" | "portable"))
    }

    /// Every path recorded of it.
    pub fn recorded(&self) -> impl Iterator<Item = &PathBuf> {
        let more = self.dir.iter().chain(&self.desktop_file);
        self.paths.iter().chain(more)
    }

    /// Whether `other` is this very installation, whatever else is said
    /// of either.
    pub fn is(&self, other: &Entry) -> bool {
        self.id == other.id
            && self.installed_at == other.installed_at
            && self.sha256 == other.sha256
            && self.version == other.version
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Registry {
    #[serde(default, rename = "app")]
    apps: Vec<Entry>,
    #[serde(flatten)]
    rest: toml::Table,
}

/// The records there are, Skwir's own and the desktop's, with what each
/// holds; one that does not read is left out, and said in the log.
pub fn all() -> Vec<(Whose, Home, Vec<Entry>)> {
    [Whose::Desktop, Whose::Own]
        .into_iter()
        .filter_map(|whose| {
            let home = Home::of(whose)?;
            match home.read() {
                Ok(apps) => Some((whose, home, apps)),
                Err(error) => {
                    tracing::warn!("{error:#}");
                    None
                }
            }
        })
        .collect()
}

/// Where `path` is, said from the user's home (`~/…`).
pub fn from_home(path: &Path) -> String {
    match skwir_core::os_path::home()
        .and_then(|home| Some(path.strip_prefix(home).ok()?.to_owned()))
    {
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(dir: &Path) -> Home {
        Home {
            root: dir.join("data/desktop/apps"),
            data: dir.join("data"),
            prefix: "desk-",
            mark: "X-Desk",
        }
    }

    fn entry(id: &str) -> Entry {
        Entry {
            id: id.into(),
            name: id.to_uppercase(),
            family: Some("app-image".into()),
            installed_at: 7,
            ..Entry::default()
        }
    }

    #[test]
    fn what_another_program_wrote_stays_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let home = home(dir.path());
        std::fs::create_dir_all(&home.root).unwrap();
        let text = "made_by = \"other\"\n\n[[app]]\nid = \"b\"\nname = \"B\"\nfamily = \"of-tomorrow\"\n\
                    format = \"unheard\"\nshim = \"/home/x/.local/bin/b\"\nflatpak_user = true\n";
        std::fs::write(home.root.join(REGISTRY), text).unwrap();
        home.put("a", None, Some(&entry("a"))).unwrap();
        let written = std::fs::read_to_string(home.root.join(REGISTRY)).unwrap();
        for kept in [
            "made_by = \"other\"",
            "of-tomorrow",
            "unheard",
            "shim =",
            "flatpak_user = true",
        ] {
            assert!(written.contains(kept), "{kept} in {written}");
        }
        let names: Vec<String> = home.read().unwrap().into_iter().map(|app| app.id).collect();
        assert_eq!(names, ["a", "b"]);
        home.put("a", Some(&entry("a")), None).unwrap();
        assert_eq!(home.read().unwrap().len(), 1);
    }

    #[test]
    fn a_damaged_record_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let home = home(dir.path());
        std::fs::create_dir_all(&home.root).unwrap();
        std::fs::write(home.root.join(REGISTRY), "[[app]\nbroken").unwrap();
        home.put("a", None, Some(&entry("a"))).unwrap_err();
        let left = std::fs::read_to_string(home.root.join(REGISTRY)).unwrap();
        assert_eq!(left, "[[app]\nbroken");
    }

    #[test]
    fn a_record_changed_meanwhile_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let home = home(dir.path());
        home.put("a", None, Some(&entry("a"))).unwrap();
        home.put("a", None, Some(&entry("a"))).unwrap_err();
        let newer = Entry {
            installed_at: 8,
            ..entry("a")
        };
        home.put("a", Some(&newer), None).unwrap_err();
        assert_eq!(home.read().unwrap().len(), 1);
    }

    #[test]
    fn only_its_own_paths_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let home = home(dir.path());
        let icons = home.data.join("icons/hicolor/64x64/apps");
        let apps = home.data.join("applications");
        for folder in [&icons, &apps, &home.folder("a"), &home.folder("b")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let files = [
            icons.join("desk-a.png"),
            apps.join("desk-a.desktop"),
            apps.join("desk-b.desktop"),
            apps.join("a.desktop"),
            dir.path().join("diary.txt"),
        ];
        for file in &files {
            std::fs::write(file, "x").unwrap();
        }
        let mut app = entry("a");
        app.paths = files[..2].to_vec();
        app.paths
            .extend([home.folder("a"), dir.path().join("gone since")]);
        assert_eq!(
            home.owned(&app).unwrap(),
            [files[0].clone(), files[1].clone(), home.folder("a")]
        );
        // One path of another's, and nothing of it is Skwir's to remove.
        for other in [
            files[2].clone(),
            files[3].clone(),
            files[4].clone(),
            home.folder("b"),
            home.root.clone(),
            dir.path().to_owned(),
            home.folder("a").join("../b"),
            PathBuf::from("/"),
        ] {
            let mut with = app.clone();
            with.paths.push(other.clone());
            let error = home.owned(&with).unwrap_err().to_string();
            let named = other.file_name().unwrap_or_default().to_string_lossy();
            assert!(error.contains(&*named), "{error}");
        }
        for id in ["", ".", "..", "a/../b", "/"] {
            let odd = Entry {
                id: id.into(),
                ..app.clone()
            };
            home.owned(&odd).unwrap_err();
        }
    }

    #[test]
    fn a_record_held_for_ever_is_waited_for_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            let path = dir.path().join(LOCK);
            std::fs::File::create(path).unwrap()
        };
        let other = open();
        other.lock().unwrap();
        let error = held(&open(), Duration::from_millis(120)).unwrap_err();
        assert!(error.to_string().contains("does not finish"), "{error}");
        drop(other);
        held(&open(), Duration::from_millis(120)).unwrap();
    }

    #[test]
    fn no_application_is_named_as_the_record_is() {
        assert!(!is_id("registry.toml"));
        assert!(!is_id("Registry.TOML"));
        assert!(!is_id(LOCK));
        assert!(is_id("registry"));
    }
}
