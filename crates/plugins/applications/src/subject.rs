//! A file to install, looked at: what it is, what it holds and how it is
//! installed here. Everything the review says comes from this, and nothing
//! is written or run to know it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use skwir_core::CancelToken;
use skwir_core::op::Cancelled;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_platform::apps::Translator;

use crate::desktop_entry::{Brought, id_from, name_and_version};
use crate::flatpak;
use crate::format::{self, Arch, Format, System};
use crate::record::{self, Entry, Home, Whose};
use crate::steps::release;
use crate::system::{self, Manager};
use crate::{appimage, archive_app, digest, package};

/// A file as it was looked at: by its size and its time, which tell at
/// once that it changed; its sum ([`Subject::sha256`]) that it did not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AsRead {
    pub size: u64,
    /// Seconds and nanoseconds since 1970.
    pub modified: Option<(u64, u32)>,
}

impl AsRead {
    pub fn now(path: &Path) -> std::io::Result<Self> {
        let meta = std::fs::metadata(path)?;
        Ok(AsRead {
            size: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|at| (at.as_secs(), at.subsec_nanos())),
        })
    }
}

/// Why a file is not installed after all: it is not what was looked at.
pub fn changed(path: &Path) -> Words {
    words!(
        applications_file_changed = "{ $name } changed since it was looked at: install it again",
        name = Name::of(path),
        note =
            "Why an application is not installed: its file is no more the one the review spoke of."
    )
}

/// How a file is installed.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// Its files put in a folder of the user's, recorded in `whose`
    /// record as `id`, in place of `replaces`.
    Files {
        said: Said,
        whose: Whose,
        id: String,
        replaces: Option<Box<Entry>>,
    },
    /// By Flatpak, for the user alone.
    Flatpak(flatpak::Said),
    /// By the system's own manager, for everyone, over the version `had`.
    Package {
        manager: Manager,
        said: package::Said,
        had: Option<String>,
    },
}

/// A file looked at.
#[derive(Clone, Debug, PartialEq)]
pub struct Subject {
    pub path: PathBuf,
    pub read: AsRead,
    /// Its bytes' sum: what is installed is held to it.
    pub sha256: String,
    pub format: Format,
    pub way: Way,
}

impl Subject {
    /// What its application is called.
    pub fn name(&self) -> &str {
        match &self.way {
            Way::Files { said, .. } => &said.name,
            Way::Flatpak(said) => said.name(),
            Way::Package { said, .. } => &said.name,
        }
    }

    /// Its application, as a sentence says it.
    pub fn release(&self) -> Words {
        match &self.way {
            Way::Files { said, .. } => {
                release(&said.name, said.shown.as_deref(), said.version.as_deref())
            }
            Way::Flatpak(said) => release(said.name(), None, None),
            Way::Package { said, .. } => release(&said.name, None, Some(&said.version)),
        }
    }
}

/// What an AppImage or an archive says of its application: what the review
/// says of it, and what is installed is held to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Said {
    pub name: String,
    /// The name it is shown under in the user's language, where that is
    /// another (`Name[fr]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<Arch>,
    /// The kinds of file and address it says it opens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
    /// In an archive, the file it starts, by its path there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// What it weighs once installed.
    pub size: u64,
}

/// What an AppImage or an archive brings, read and not yet installed.
pub struct Looked {
    pub said: Said,
    /// What it is recorded as, if that is free.
    pub base: String,
    /// In an archive, the program's path.
    pub program: String,
    pub entry: Brought,
    pub icon: Option<crate::icon::Icon>,
}

impl Looked {
    /// Whether an application said so may be recorded as `id`: as itself,
    /// or with a number where that was taken.
    pub fn is_recorded_as(&self, id: &str) -> bool {
        id.strip_prefix(self.base.as_str()).is_some_and(|rest| {
            rest.is_empty()
                || rest.strip_prefix('-').is_some_and(|number| {
                    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
                })
        })
    }
}

/// What the AppImage or the archive at `path` says of its application.
///
/// # Errors
/// When it does not read, is refused, or is another system's.
pub fn said(path: &Path, format: Format, cancel: &CancelToken) -> anyhow::Result<Looked> {
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let (named, version) = name_and_version(format::stem(&file_name));
    let mut base = None;
    let mut said = Said::default();
    let mut program = String::new();
    let (brought, icon) = if format == Format::AppImage {
        let image = appimage::read(path, cancel)?;
        said.arch = image.arch;
        said.size = std::fs::metadata(path)?.len();
        base = image.id;
        (image.entry, image.icon)
    } else {
        let held = archive_app::read(path, &named, cancel)?;
        if held.system != System::Linux {
            return Err(format::for_another_system(path, held.system).into());
        }
        said.arch = held.arch;
        said.size = held.size;
        said.program = Some(held.program.clone());
        program = held.program;
        (held.entry, held.icon)
    };
    let base = base
        .or_else(|| {
            let image = format == Format::AppImage;
            brought
                .as_ref()
                .filter(|_| image)
                .map(|entry| entry.name.clone())
        })
        .unwrap_or_else(|| named.clone());
    let entry = brought.unwrap_or_else(|| Brought::named(&named));
    said.version = entry.version.clone().or(version);
    said.shown = entry.shown(&Translator::for_reader());
    said.name.clone_from(&entry.name);
    said.opens.clone_from(&entry.opens);
    Ok(Looked {
        base: id_from(&base)
            .or_else(|| id_from(&said.name))
            .unwrap_or_else(|| "application".to_owned()),
        said,
        program,
        entry,
        icon,
    })
}

/// Look at the file at `path`: a worker's.
///
/// # Errors
/// Why it cannot be installed here, said: no application's, another
/// system's, a package of another manager's, damaged, refused; or that it was
/// cancelled.
pub fn look(path: &Path, cancel: &CancelToken) -> anyhow::Result<Subject> {
    let read = AsRead::now(path)?;
    let format = Format::of(path)?;
    let way = if format.is_flatpak() {
        Way::Flatpak(flatpak::look(path, format)?)
    } else if format.installs() {
        files(said(path, format, cancel)?)?
    } else if format.is_package() {
        let (manager, said, had) = system::look(path, format, cancel)?;
        Way::Package { manager, said, had }
    } else if format == Format::Xbps {
        return Err(format::system_package(path).into());
    } else {
        return Err(format::for_another_system(path, format.system()).into());
    };
    let sha256 = digest::of(path, &|_| {
        anyhow::ensure!(!cancel.is_cancelled(), Cancelled);
        Ok(())
    })?;
    // Changed while it was looked at: the sum is of something else.
    anyhow::ensure!(AsRead::now(path)? == read, changed(path));
    Ok(Subject {
        path: path.to_owned(),
        read,
        sha256,
        format,
        way,
    })
}

/// Where an application of the user's files goes: over the one recorded
/// under the same identifier or the same name, else under an identifier
/// nothing has: its own, or `its-own-2`.
fn files(looked: Looked) -> anyhow::Result<Way> {
    let Looked { said, base, .. } = looked;
    let no_home = || anyhow::anyhow!("no home folder");
    let (whose_new, new) = Home::for_new().ok_or_else(no_home)?;
    // The record it goes in must read: one that does not is not written.
    new.read()?;
    let records = record::all();
    let there = |same: &dyn Fn(&Entry) -> bool| {
        records.iter().find_map(|(whose, home, apps)| {
            let app = apps.iter().find(|app| app.is_files() && same(app))?;
            Some((*whose, home, app.clone()))
        })
    };
    let replaced = there(&|app| app.id == base)
        .or_else(|| there(&|app| app.name.to_lowercase() == said.name.to_lowercase()));
    if let Some((whose, home, app)) = replaced {
        home.owned(&app)?;
        return Ok(Way::Files {
            said,
            whose,
            id: app.id.clone(),
            replaces: Some(Box::new(app)),
        });
    }
    let taken = |id: &str| {
        records.iter().any(|(_, home, apps)| {
            apps.iter().any(|app| app.id == id)
                || home.folder(id).symlink_metadata().is_ok()
                || home.entry(id).symlink_metadata().is_ok()
        })
    };
    let id = std::iter::once(base.clone())
        .chain((2..1000).map(|n| format!("{base}-{n}")))
        .find(|id| !taken(id))
        .ok_or_else(|| anyhow::anyhow!("no free name for {base}"))?;
    Ok(Way::Files {
        said,
        whose: whose_new,
        id,
        replaces: None,
    })
}
