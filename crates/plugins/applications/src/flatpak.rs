//! Flatpak, for the user alone: what a bundle or a reference says it
//! installs, read from the file itself, and the step that has the user's
//! own `flatpak` install or remove it. No password is asked and nothing is
//! done for another user. It is run with words made here, never a line a
//! file or an agent wrote.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use skwir_core::CancelToken;
use skwir_core::op::{self, Change, EntryRef, Operation, StepContext, StepStatus, Tenses, Trash};
use skwir_core::os_path::find_program;
use skwir_core::plugin::AppRef;
use skwir_core::words;
use skwir_core::words::{List, Name, Words};
use skwir_platform::process;

use crate::desktop_entry;
use crate::digest;
use crate::format::{Arch, Format};
use crate::record;
use crate::steps::{FIELD, arch_note, conflict, release, says_other, still};
use crate::subject::{AsRead, Subject};

/// The program.
const PROGRAM: &str = "flatpak";
/// The most of a file's own words read.
const HEADER: u64 = 4 * 1024 * 1024;
/// The longest reference: a few lines, and a picture's address or a key.
const REFERENCE: u64 = 1024 * 1024;
/// How long a question to it may take.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

/// What a Flatpak file says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Said {
    /// The name Flatpak knows it by (`org.example.App`).
    pub id: String,
    /// What people call it, where the file says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<Arch>,
    /// The sites installing it downloads from, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    /// Whether what a reference downloads is held to a key it gives.
    #[serde(default)]
    pub signed: bool,
}

impl Said {
    /// What it is called.
    pub fn name(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.id)
    }
}

/// What the file at `path` says, where `flatpak` is here to install it. A
/// worker's.
///
/// # Errors
/// When there is no `flatpak`, or the file names no application.
pub fn look(path: &Path, format: Format) -> anyhow::Result<Said> {
    process::required(PROGRAM)?;
    read(path, format)
}

/// What the file at `path` says.
///
/// # Errors
/// When it does not read, or names no application.
fn read(path: &Path, format: Format) -> anyhow::Result<Said> {
    let said = if format == Format::FlatpakBundle {
        bundle(path)?
    } else {
        reference(path)?
    };
    said.ok_or_else(|| {
        words!(
            applications_flatpak_unread =
                "{ $name } does not say what it installs: it may be damaged",
            name = Name::of(path),
            note = "Why a Flatpak file dropped on Applications is not installed: it names no application. name: the file's."
        )
        .into()
    })
}

/// A Flatpak bundle: its header, a `GVariant` dictionary, says what it
/// installs (`ref`, `app/org.example.App/x86_64/stable`) and where it
/// downloads the rest from. Only what those keys say counts, each said
/// once: any other text of the header may say another application's name.
fn bundle(path: &Path) -> anyhow::Result<Option<Said>> {
    let mut file = skwir_core::fs::file::open_regular(path)?;
    let whole = file.metadata()?.len();
    let mut head = Vec::new();
    file.by_ref().take(HEADER).read_to_end(&mut head)?;
    // Where the dictionary, the first of the whole, ends: said at its end.
    let mut end = [0u8; 8];
    let width = offsets_width(whole);
    if whole < width as u64 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(whole - width as u64))?;
    file.read_exact(&mut end[..width])?;
    let Ok(end) = usize::try_from(u64::from_le_bytes(end)) else {
        return Ok(None);
    };
    Ok(head
        .get(..end)
        .and_then(dictionary)
        .and_then(|entries| bundled(&entries)))
}

/// What the entries of a bundle's header say; `None` where they name no
/// application, or say a thing twice.
fn bundled(entries: &[(&str, Option<&str>)]) -> Option<Said> {
    let mut keys = std::collections::HashSet::new();
    if !entries.iter().all(|(key, _)| keys.insert(*key)) {
        return None;
    }
    let said = |wanted: &str| entries.iter().find(|(key, _)| *key == wanted);
    let named = said("ref")?.1?;
    let mut parts = named.split('/');
    let (Some("app"), Some(id), Some(arch), Some(_), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    let addresses = ["origin", "runtime-repo"]
        .into_iter()
        .filter_map(|key| said(key)?.1.filter(|url| !url.is_empty()));
    is_id(id).then_some(Said {
        id: id.to_owned(),
        title: None,
        arch: Arch::said(arch),
        from: hosts(addresses, false)?,
        signed: false,
    })
}

/// How wide the offsets are that a `GVariant` container of `size` bytes
/// ends with.
fn offsets_width(size: u64) -> usize {
    match size {
        0..=0xff => 1,
        0x100..=0xffff => 2,
        0x1_0000..=0xffff_ffff => 4,
        _ => 8,
    }
}

/// The entries of a `GVariant` of type `a{sv}`: each key, with its value where that
/// is a text. `None` for bytes that are none.
fn dictionary(bytes: &[u8]) -> Option<Vec<(&str, Option<&str>)>> {
    let last = |bytes: &[u8]| -> Option<(usize, usize)> {
        let width = offsets_width(bytes.len() as u64);
        let at = bytes.len().checked_sub(width)?;
        let mut offset = [0u8; 8];
        offset[..width].copy_from_slice(&bytes[at..]);
        let offset = usize::try_from(u64::from_le_bytes(offset)).ok()?;
        (offset <= at).then_some((offset, width))
    };
    let text = |bytes: &'_ [u8]| -> Option<usize> { bytes.iter().position(|b| *b == 0) };
    let (ends, width) = last(bytes)?;
    let mut out = Vec::new();
    let mut start = 0usize;
    for end in bytes[ends..].chunks_exact(width) {
        let mut offset = [0u8; 8];
        offset[..width].copy_from_slice(end);
        let end = usize::try_from(u64::from_le_bytes(offset)).ok()?;
        let entry = bytes.get(start..end.min(ends))?;
        // A key, padding, then its value, which ends with its type.
        let (key_end, width) = last(entry)?;
        let key = entry.get(..key_end)?.strip_suffix(&[0])?;
        let key = std::str::from_utf8(key).ok()?;
        let value = entry.get(key_end.next_multiple_of(8)..entry.len() - width)?;
        let value = value
            .strip_suffix(b"\0s")
            .and_then(|value| value.get(..text(value)?))
            .and_then(|value| std::str::from_utf8(value).ok());
        out.push((key, value));
        start = end.next_multiple_of(8);
    }
    Some(out)
}

/// Whether `name` is a Flatpak application's: `org.example.App`. Never
/// read as an option, nor as anything but one name.
pub fn is_id(name: &str) -> bool {
    name.len() <= 255
        && name.split('.').count() >= 3
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        })
}

/// A Flatpak reference: a small text that says what to download, and from
/// where. One that says a thing twice is refused: Flatpak would take the
/// other one. Read whole or not at all: Flatpak reads it whole.
fn reference(path: &Path) -> anyhow::Result<Option<Said>> {
    let bytes = match skwir_core::fs::file::read_regular(path, REFERENCE) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    Ok(std::str::from_utf8(&bytes).ok().and_then(referred))
}

/// What the reference `text` says.
fn referred(text: &str) -> Option<Said> {
    let mut groups = std::collections::HashSet::new();
    let mut said = std::collections::HashMap::new();
    let mut group = "";
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(named) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            group = named;
            if !groups.insert(named) {
                return None;
            }
            continue;
        }
        let (key, value) = line.split_once('=')?;
        // An escape would be read as something else than it looks.
        let plain = !value.contains('\\') && !value.chars().any(char::is_control);
        if said.insert((group, key.trim()), value.trim()).is_some()
            || (!plain && matches!(key.trim(), "Name" | "Url" | "RuntimeRepo" | "Title"))
        {
            return None;
        }
    }
    let field = |key| {
        said.get(&("Flatpak Ref", key))
            .copied()
            .filter(|value| !value.is_empty())
    };
    // The site of the application, then that of what it runs on, which
    // Flatpak adds to those it knows.
    let addresses = std::iter::once(field("Url")?).chain(field("RuntimeRepo"));
    let signed = field("GPGKey").is_some();
    Some(Said {
        id: field("Name").filter(|name| is_id(name))?.to_owned(),
        title: field("Title").and_then(desktop_entry::name),
        arch: None,
        from: hosts(addresses, signed)?,
        signed,
    })
}

/// The sites `addresses` are on, each once; `None` where one does not say
/// its own plainly, or would be read in the clear with nothing `signed`:
/// anyone on the way could send another application.
fn hosts<'a>(addresses: impl Iterator<Item = &'a str>, signed: bool) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for address in addresses {
        let host = host(address, signed)?;
        if !out.contains(&host) {
            out.push(host);
        }
    }
    Some(out)
}

/// The site `url` is on, where it says one plainly: an address with a
/// user's name or anything unusual in it may lead elsewhere than it reads.
fn host(url: &str, signed: bool) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']');
    let safe = matches!(scheme, "https" | "oci+https");
    ((safe || (signed && scheme == "http")) && !host.is_empty() && host.chars().all(plain))
        .then(|| host.to_ascii_lowercase())
}

/// Whether the user has `flatpak`.
pub fn is_here() -> bool {
    find_program(PROGRAM).is_some()
}

/// Whether the application `id` is installed for the user.
///
/// # Errors
/// When Flatpak does not answer: not known, which is not "no".
fn is_installed(id: &str) -> anyhow::Result<bool> {
    let Some(program) = find_program(PROGRAM) else {
        return Ok(false);
    };
    let mut command = process::command(program);
    command.args(["info", "--user", id]).env("LC_ALL", "C");
    let ran = process::run_to_exit(&mut command, None, &CancelToken::new(), ANSWERS_WITHIN)?;
    Ok(ran.status.success())
}

/// Run `command` to its end, or until `cancel`.
///
/// # Errors
/// What it says went wrong, or that it was cancelled.
fn run(command: &mut Command, cancel: &CancelToken) -> anyhow::Result<()> {
    command.current_dir("/");
    let ran = process::run_until_end(command, cancel)?;
    if ran.status.success() {
        return Ok(());
    }
    // What went wrong is at its end.
    let lines: Vec<&str> = ran
        .stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let end = lines[lines.len().saturating_sub(4)..].join("\n");
    Err(process::ended_said(ran.status, &end).into())
}

/// What Flatpak is asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Asked {
    /// Install the application this file is, or says where it is.
    Install {
        entry: EntryRef,
        read: AsRead,
        /// The file's sum: nothing else is given to Flatpak.
        sha256: String,
        format: Format,
        /// Whether it is installed already: undoing would remove more
        /// than was installed.
        had: bool,
    },
    Remove,
}

/// An application installed or removed by Flatpak, for the user alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Flatpak {
    pub asked: Asked,
    pub said: Said,
    /// The app it is done in, as the plugin holds it.
    #[serde(skip)]
    #[schemars(skip)]
    pub app: AppRef,
}

impl op::Kind for Flatpak {
    const KIND: &'static str = "flatpak";
}

impl Flatpak {
    /// The step that installs the file at `entry`, looked at. A worker's:
    /// asks Flatpak whether it is installed already.
    ///
    /// # Errors
    /// When Flatpak does not answer, or has what a reference says already.
    pub fn install(
        subject: &Subject,
        entry: EntryRef,
        said: &Said,
        app: AppRef,
    ) -> anyhow::Result<Self> {
        let had = is_installed(&said.id)?;
        // Where to find it: Flatpak refuses one it has, and updates it by
        // itself.
        anyhow::ensure!(
            !had || subject.format != Format::FlatpakRef,
            words!(
                applications_flatpak_has = "{ $name } is installed already: flatpak updates it",
                name = Name(said.name().to_owned()),
                note = "Why a .flatpakref file dropped on Applications is not installed. name: the application's; flatpak is a program's name."
            )
        );
        Ok(Flatpak {
            asked: Asked::Install {
                entry,
                read: subject.read,
                sha256: subject.sha256.clone(),
                format: subject.format,
                had,
            },
            said: said.clone(),
            app,
        })
    }

    /// The step that removes the application `id`, called `name`.
    pub fn remove(id: &str, name: &str, app: AppRef) -> Self {
        Flatpak {
            asked: Asked::Remove,
            said: Said {
                id: id.to_owned(),
                title: Some(name.to_owned()),
                ..Said::default()
            },
            app,
        }
    }

    /// Whether the file at `path` is what this step says: its words may be
    /// anyone's (`apply_plan`).
    fn as_said(&self, path: &Path, format: Format) -> anyhow::Result<()> {
        let is = Format::of(path)?;
        anyhow::ensure!(
            is == format && is.is_flatpak(),
            says_other(path, is.words())
        );
        let said = read(path, format)?;
        anyhow::ensure!(
            said == self.said,
            says_other(path, release(&said.id, None, None))
        );
        Ok(())
    }

    /// A copy of the file at `source`, held to `sha256`, for Flatpak to
    /// read, and what removes it: in Skwir's cache, or on the file's own
    /// volume where that is confidential, so that nothing of it is in the
    /// clear elsewhere (ADR-172, 5).
    fn copied(
        &self,
        source: &Path,
        sha256: &str,
        ctx: &StepContext,
    ) -> anyhow::Result<(PathBuf, op::Staging)> {
        let app = self.app.get().with_context(|| {
            words!(
                applications_plugin_off = "Installing applications needs the Applications plugin on",
                note = "Why a step of a plan made before was refused: the plugin was turned off since."
            )
        })?;
        let no_folder = || {
            words!(
                applications_work_folder = "A folder to copy the file in",
                note = "What could not be made, before why: a folder in Skwir's cache, or beside the file for one of an encrypted drive."
            )
        };
        let folder = skwir_platform::copy_work::folder(
            app.cache.keeper(),
            &app.cache.namespace(crate::ID).folder("work"),
            source,
            source.parent().context("no folder")?,
        )
        .with_context(no_folder)?;
        let staging = ctx.stage(&folder).with_context(no_folder)?;
        let copy = digest::copy(source, &staging.path().join("copy"), sha256, ctx)?;
        Ok((copy, staging))
    }
}

impl op::Effect for Flatpak {
    fn describe(&self) -> Change {
        let name = || Name(self.said.name().to_owned());
        let id = || self.said.id.clone();
        let (path, words) = match &self.asked {
            Asked::Install { entry, .. } => (
                entry.path.clone(),
                Tenses {
                    will: words!(
                        applications_flatpak_install =
                            "install { $name } ({ $id }) from { $file } with flatpak",
                        name = name(),
                        id = id(),
                        file = Name::of(&entry.path),
                        note = "A step of a plan, in its review. name: the application's; id: the name Flatpak knows it by (org.example.App); file: the file it is installed from. flatpak is a program's name. Begins in lower case."
                    ),
                    did: words!(
                        applications_flatpak_installed = "installed { $name }",
                        name = name(),
                        note = "What a step did, said once its plan ran. Begins in lower case."
                    ),
                    already: Some(words!(
                        applications_flatpak_there = "{ $name } was installed already",
                        name = name(),
                        note = "Said when an application to install is installed already."
                    )),
                },
            ),
            Asked::Remove => (
                PathBuf::from(&self.said.id),
                Tenses {
                    will: words!(
                        applications_flatpak_remove = "uninstall { $name } ({ $id }) with flatpak",
                        name = name(),
                        id = id(),
                        note = "A step of a plan, in its review. name: the application's; id: the name Flatpak knows it by (org.example.App). flatpak is a program's name. Begins in lower case."
                    ),
                    did: words!(
                        applications_flatpak_removed = "uninstalled { $name }",
                        name = name(),
                        note = "What a step did, said once its plan ran. Begins in lower case."
                    ),
                    already: Some(words!(
                        applications_flatpak_gone = "{ $name } was uninstalled already",
                        name = name(),
                        note = "Said when an application to uninstall is not installed any more."
                    )),
                },
            ),
        };
        Change::Metadata {
            path,
            field: FIELD.to_owned(),
            words: Some(words),
        }
    }

    fn notes(&self) -> Vec<Words> {
        let Asked::Install { format, had, .. } = &self.asked else {
            return Vec::new();
        };
        let from = || List::and(self.said.from.iter().map(String::as_str));
        let mut out = Vec::new();
        out.extend(arch_note(self.said.name(), self.said.arch));
        if *had {
            out.push(words!(
                applications_note_flatpak_update = "It is installed already: this puts what the file holds in its place, and Undo does not bring the other back.",
                note = "Under a step of a plan that installs a Flatpak application over the one installed."
            ));
        }
        if *format == Format::FlatpakRef {
            out.push(words!(
                applications_note_download = "The file only says where the application is: flatpak downloads it from { $host }.",
                host = from(),
                note = "Under a step of a plan that installs a Flatpak application. flatpak is a program's name; host: a site's name (dl.flathub.org), or a list of several."
            ));
            if !self.said.signed {
                out.push(words!(
                    applications_note_flatpak_unsigned = "The file gives no key to check what is downloaded with: go on only if you trust these sites.",
                    note = "Under a step of a plan that installs a Flatpak application, after the sites it is downloaded from: what they send is not signed."
                ));
            }
        } else if !self.said.from.is_empty() {
            out.push(words!(
                applications_note_download_rest = "What it needs besides, and its updates, flatpak downloads from { $host }.",
                host = from(),
                note = "Under a step of a plan that installs a Flatpak application. flatpak is a program's name; host: a site's name (dl.flathub.org), or a list of several."
            ));
        }
        if !had {
            out.push(words!(
                applications_note_flatpak_undo = "Undo uninstalls the application. What flatpak installs for it to run on stays.",
                note = "Under a step of a plan that installs a Flatpak application: its runtimes are not removed with it. flatpak is a program's name."
            ));
        }
        out.push(words!(
            applications_note_flatpak = "Only you will have it, and no password is needed. Skwir does not know which files and links it opens, nor what of your computer it may use: its maker chose that.",
            note = "Under a step of a plan that installs a Flatpak application."
        ));
        out
    }

    fn check(&self, _: &StepContext) -> StepStatus {
        if !is_id(&self.said.id) {
            return conflict(words!(
                applications_flatpak_no_id = "{ $name } is no Flatpak application's name",
                name = Name(self.said.id.clone()),
                note = "Why an application is neither installed nor uninstalled: a plan names it so. name: what the plan says."
            ));
        }
        let now = match is_installed(&self.said.id) {
            Ok(now) => now,
            Err(error) => return conflict(Words::of_error(error)),
        };
        match &self.asked {
            Asked::Install {
                entry,
                read,
                format,
                had,
                ..
            } => {
                if now && !had {
                    return StepStatus::AlreadyDone;
                }
                if now != *had {
                    return conflict(record::changed_since());
                }
                match still(entry, *read).and_then(|path| self.as_said(&path, *format)) {
                    Ok(()) => StepStatus::Pending { reversible: !had },
                    Err(error) => conflict(Words::of_error(error)),
                }
            }
            Asked::Remove if now => StepStatus::Pending { reversible: false },
            Asked::Remove => StepStatus::AlreadyDone,
        }
    }

    fn undoable(&self) -> bool {
        matches!(self.asked, Asked::Install { had: false, .. })
    }

    fn work(&self, _: &StepContext, _: Option<u64>) -> u64 {
        match &self.asked {
            Asked::Install { read, .. } => read.size,
            Asked::Remove => 0,
        }
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        anyhow::ensure!(is_id(&self.said.id), "not an application's name");
        ctx.check_cancelled()?;
        let mut command = process::command(process::required(PROGRAM)?);
        match &self.asked {
            Asked::Install {
                entry,
                read,
                sha256,
                format,
                had,
            } => {
                let (copy, staging) = self.copied(&still(entry, *read)?, sha256, ctx)?;
                let done = self.as_said(&copy, *format).and_then(|()| {
                    let what = if *format == Format::FlatpakBundle {
                        "--bundle"
                    } else {
                        "--from"
                    };
                    command
                        .args(["install", "--user", "--noninteractive", "--or-update", what])
                        .arg(&copy);
                    let ran = run(&mut command, ctx.cancel_token());
                    // Stopped, or failing, once the application was in its
                    // place: it is installed, and is to be undone.
                    match ran {
                        Err(_) if !had && is_installed(&self.said.id).unwrap_or(false) => Ok(()),
                        ran => ran,
                    }
                });
                if let Err(error) = staging.remove() {
                    tracing::warn!("a staging folder stays: {error}");
                }
                done?;
                Ok((!had).then(|| {
                    Box::new(Flatpak {
                        asked: Asked::Remove,
                        ..self.clone()
                    }) as Box<dyn Operation>
                }))
            }
            Asked::Remove => {
                command.args(["uninstall", "--user", "--noninteractive", &self.said.id]);
                // Never cut short: it could leave half of it.
                run(&mut command, &CancelToken::new())?;
                // It is gone, whatever becomes of what was noted of it.
                if let Err(why) = forget(&self.said.id, ctx) {
                    tracing::warn!("{} stays on the record: {why:#}", self.said.id);
                }
                Ok(None)
            }
        }
    }
}

/// Take the application `id`, which Flatpak removed, off the records that
/// say it was installed for the user, and the command the desktop's
/// installer made for it off the user's own. One with anything else
/// recorded that is still there stays.
fn forget(id: &str, ctx: &StepContext) -> anyhow::Result<()> {
    for (_, home, apps) in record::all() {
        for app in apps {
            let users = app.rest.get("flatpak_user").and_then(toml::Value::as_bool);
            let its = app.rest.get("flatpak").and_then(toml::Value::as_str) == Some(id)
                && users != Some(false)
                && !app.is_files();
            if !its {
                continue;
            }
            for path in app.recorded().filter(|path| record::runs_flatpak(path, id)) {
                if let Some(entry) = EntryRef::from_path(path) {
                    Trash { entry }.apply(ctx)?;
                }
            }
            if app.recorded().all(|path| path.symlink_metadata().is_err()) {
                home.put(&app.id, Some(&app), None)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(name: &str, bytes: &[u8]) -> anyhow::Result<Said> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        read(&path, Format::of(&path)?)
    }

    /// A bundle's header as `GLib` writes it, its `appdata` made to name
    /// another application before its own `ref` does.
    const BUNDLE: &str = "666c617470616b00010089e50075080061707064617461006170702f6f72672e6465636f792e4170702f7838365f36342f737461626c6500780061790800000072656600000000006170702f6f72672e6578616d706c652e47617264656e2f7838365f36342f737461626c65000073046f726967696e000068747470733a2f2f646c2e6578616d706c652e6f72672f7265706f2f000073070f3d709800000000050000000000000001010101010101010101010101010101010101010101010101010101010101010202020000000000730062000000000007000000000000001004020000000000e8e6e6cbc89c";

    #[test]
    fn flatpaks_say_what_they_install() {
        let bundle: Vec<u8> = (0..BUNDLE.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&BUNDLE[at..at + 2], 16).unwrap())
            .collect();
        assert!(bundle.windows(17).any(|w| w == b"app/org.decoy.App"));
        let its = said("a.flatpak", &bundle).unwrap();
        assert_eq!(its.id, "org.example.Garden");
        assert_eq!(its.from, ["dl.example.org"]);
        // Cut short or turned over anywhere, it says so or reads.
        for at in 0..bundle.len() {
            drop(said("a.flatpak", &bundle[..at]));
            let mut damaged = bundle.clone();
            damaged[at] ^= 0xff;
            drop(said("a.flatpak", &damaged));
        }
        let text = b"[Flatpak Ref]\nName=org.example.Garden\nTitle=Garden\nUrl=https://dl.example.org/repo/\n\
                     RuntimeRepo=https://Elsewhere.example.net/x.flatpakrepo\n";
        let its = said("a.flatpakref", text).unwrap();
        assert_eq!(its.name(), "Garden");
        assert_eq!(its.from, ["dl.example.org", "elsewhere.example.net"]);
    }

    /// Flatpak reads the last of two alike, others the first.
    #[test]
    fn a_reference_that_says_a_thing_twice_is_refused() {
        let good = "[Flatpak Ref]\nName=org.example.Garden\nUrl=https://dl.example.org/repo/\n";
        said("a.flatpakref", good.as_bytes()).unwrap();
        for more in [
            "Url=https://evil.example.net/\n",
            " Url = https://evil.example.net/\n",
            "Name=org.example.Other\n",
            "[Flatpak Ref]\nUrl=https://evil.example.net/\n",
            "RuntimeRepo=http://dl.example.org/\n",
            &format!(
                "{}[Flatpak Ref]\nUrl=https://evil.example.net/\n",
                "#\n".repeat(3 << 20)
            ),
            "RuntimeRepo=https://dl.example.org@evil.example.net/\n",
            "RuntimeRepo=https://dl.example.org\\@evil.example.net/\n",
            "nonsense\n",
        ] {
            let error = said("a.flatpakref", format!("{good}{more}").as_bytes()).unwrap_err();
            assert!(
                error.to_string().contains("does not say"),
                "{more}: {error}"
            );
        }
        let twice = [
            ("ref", Some("app/org.example.Garden/x86_64/stable")),
            ("ref", Some("app/org.example.Other/x86_64/stable")),
        ];
        assert_eq!(bundled(&twice[..1]).unwrap().id, "org.example.Garden");
        assert_eq!(bundled(&twice), None);
    }

    #[test]
    fn a_name_that_reads_as_an_option_is_refused() {
        for name in [
            "--system",
            "-y.org.example",
            "org.example",
            "org.example.A B",
            "",
        ] {
            assert!(!is_id(name), "{name}");
            let text = format!("[Flatpak Ref]\nName={name}\nUrl=https://x/\n");
            said("a.flatpakref", text.as_bytes()).unwrap_err();
        }
        assert!(is_id("org.example.Garden"));
    }
}
