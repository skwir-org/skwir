//! What a plan of applications does, step by step: an application's files
//! put in the user's folders, a record changed; Flatpak's step is its own
//! (`flatpak`), and so is a package's (`system`). Each says what it does before it does it, and what the
//! user should know of it.

use std::io::{Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use skwir_core::App;
use skwir_core::op::{
    self, Change, EntryRef, Kind as _, Operation, StepContext, StepStatus, Steps, Tenses, Trash,
};
use skwir_core::plugin::AppRef;
use skwir_core::words;
use skwir_core::words::{Folder, List, Name, Size, Words};
use skwir_platform::archive;

use crate::desktop_entry::{self, Brought};
use crate::flatpak::Flatpak;
use crate::format::{Arch, Format};
use crate::icon::Icon;
use crate::record::{self, Entry, Home, Whose, changed_since};
use crate::subject::{self, AsRead, Said, Subject, changed};
use crate::system::Package;
use crate::{archive_app, digest};

/// Register the kinds of step under `owner`: rebuilt from its data, one of
/// Flatpak's or a package manager's reaches the app through `held`.
pub fn register(app: &App, owner: &str, held: &AppRef) {
    app.ops.register::<Install>(owner);
    app.ops.register::<Recorded>(owner);
    let its = held.clone();
    app.ops.register_with(owner, Flatpak::KIND, move |data| {
        Ok(Box::new(Flatpak {
            app: its.clone(),
            ..serde_json::from_value(data)?
        }))
    });
    let held = held.clone();
    app.ops.register_with(owner, Package::KIND, move |data| {
        Ok(Box::new(Package {
            app: held.clone(),
            ..serde_json::from_value(data)?
        }))
    });
    // Whoever writes a plan of these, their user looks it over, under
    // what it means and not the writer's words.
    for kind in [Install::KIND, Recorded::KIND, Flatpak::KIND, Package::KIND] {
        app.ops.always_reviewed(kind, |_| {
            words!(
                applications_note_given = "A script or an agent wrote this plan. An application runs with your rights once started: go on only with what you know.",
                note = "A note in the review of a plan that installs or uninstalls applications and that another program wrote."
            )
        });
    }
}

/// The field a step's change is about.
pub const FIELD: &str = "applications";

pub fn conflict(reason: impl Into<Words>) -> StepStatus {
    StepStatus::Conflict {
        reason: reason.into(),
    }
}

/// An application by its name, as a sentence says it: the name it is
/// `shown` under first where that is another, and its version, where it is
/// known and is one (`desktop_entry::version`).
pub fn release(name: &str, shown: Option<&str>, version: Option<&str>) -> Words {
    let name = Name(name.to_owned());
    let version = version.and_then(desktop_entry::version);
    match (shown.map(|shown| Name(shown.to_owned())), version) {
        (Some(shown), Some(version)) => words!(
            applications_release_shown = "{ $shown } ({ $name }) { $version }",
            shown = shown,
            name = name,
            version = version,
            note = "An application, inside a sentence: the name shown in the user's language, its own name, its version: “Jardin de pixels” (“Pixel Garden”) 2.4.1."
        ),
        (Some(shown), None) => words!(
            applications_release_shown_unknown = "{ $shown } ({ $name })",
            shown = shown,
            name = name,
            note = "An application whose version is not known, inside a sentence: the name shown in the user's language, then its own name."
        ),
        (None, Some(version)) => words!(
            applications_release = "{ $name } { $version }",
            name = name,
            version = version,
            note = "An application and its version, inside a sentence: “Pixel Garden” 2.4.1."
        ),
        (None, None) => words!(
            applications_release_unknown = "{ $name }",
            name = name,
            note = "An application whose version is not known, inside a sentence."
        ),
    }
}

/// That the application `name`, built for `arch`, will probably not start
/// here; `None` where this computer runs it, or it does not say.
pub fn arch_note(name: &str, arch: Option<Arch>) -> Option<Words> {
    let arch = arch.filter(|arch| !arch.runs_here())?;
    Some(words!(
        applications_note_arch = "{ $name } is built for { $arch } processors and this computer's is { $here }: it will probably not start.",
        name = Name(name.to_owned()),
        arch = arch.named(),
        here = Arch::here().named(),
        note = "Under a step of a plan that installs an application. arch, here: processors' names (aarch64, x86_64)."
    ))
}

/// The file at `entry`, still as it was looked at.
pub fn still(entry: &EntryRef, read: AsRead) -> anyhow::Result<PathBuf> {
    let path = entry.resolve()?;
    anyhow::ensure!(AsRead::now(&path)? == read, changed(&path));
    Ok(path)
}

/// Why a step is refused whose file says something else than the step does.
pub fn says_other(path: &Path, is: Words) -> anyhow::Error {
    words!(
        applications_says_other = "{ $name } is not what this plan says it is: it holds { $application }",
        name = Name::of(path),
        application = is,
        note = "Why a plan is refused: the file it installs is another application, or another version of it, than the plan says. name: the file's; application: the name and version the file says."
    )
    .into()
}

/// The version an install takes the place of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Replaced {
    pub name: String,
    pub version: String,
    /// When it was installed, which tells it from one installed since.
    pub installed_at: u64,
}

/// An application's files put in a folder of the user's, with its entry
/// and its icon, and recorded. In place of the one installed before, whose
/// files go to the trash.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Install {
    /// The file it comes in.
    pub entry: EntryRef,
    pub read: AsRead,
    /// The file's sum: nothing else is installed.
    pub sha256: String,
    pub format: Format,
    pub whose: Whose,
    /// What it is called in the record, and its folder's name.
    pub id: String,
    pub said: Said,
    pub replaces: Option<Replaced>,
    /// Whether the file is on an encrypted drive, and what it holds is put
    /// outside of it: said in the review (ADR-172).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leaves: bool,
}

impl op::Kind for Install {
    const KIND: &'static str = "install_application";
}

/// That the file is recorded over an application of another name.
fn takes_over(old: &str, new: &str) -> Words {
    words!(
        applications_note_takes_over = "This takes the place of { $old }, which has another name: go on only if { $new } is what { $old } is called now.",
        old = Name(old.to_owned()),
        new = Name(new.to_owned()),
        note = "Under a step of a plan that installs an application, first, where the application replaced is not named as the new one. old, new: their names."
    )
}

/// That what an encrypted drive holds is put where nothing encrypts it.
fn leaves() -> Words {
    words!(
        applications_note_leaves = "The file is on an encrypted drive: once installed, the application is outside of it, no longer protected by it.",
        note = "Under a step of a plan that installs an application from a file of an encrypted drive."
    )
}

/// What the application says it opens, all of it, which the desktop then
/// opens with it where the user chose no other: addresses first. `None`
/// where it says nothing.
pub fn claims(opens: &[String]) -> Option<Words> {
    let is_address = |kind: &&String| kind.starts_with("x-scheme-handler/");
    let (addresses, files): (Vec<_>, Vec<_>) = opens.iter().partition(is_address);
    let mut named: Vec<String> = Vec::new();
    let addresses = addresses
        .into_iter()
        .map(|kind| kind.replacen("x-scheme-handler/", "", 1) + ":");
    let files = files.into_iter().map(|kind| {
        skwir_platform::mime::Mime(kind.clone())
            .description()
            .unwrap_or_else(|| kind.clone())
    });
    for name in addresses.chain(files) {
        // Several types may be one kind to people.
        if !named.contains(&name) {
            named.push(name);
        }
    }
    (!named.is_empty()).then(|| {
        words!(
            applications_note_opens = "It says it opens { $kinds }: files and links of these kinds open with it where you chose no other application.",
            kinds = List::and(named),
            note = "Under a step of a plan that installs an application. kinds: kinds of file and of address, as a list (PNG image and steam:)."
        )
    })
}

/// What was put in place, to be taken away again if the rest fails.
#[derive(Default)]
struct Put {
    paths: Vec<PathBuf>,
    /// The undo of each file of the old one put in the trash.
    back: Vec<Box<dyn Operation>>,
}

impl op::Effect for Install {
    fn describe(&self) -> Change {
        let home = Home::of(self.whose);
        let path = home
            .as_ref()
            .map_or_else(|| PathBuf::from(&self.id), |home| home.folder(&self.id));
        let into = path.parent().map(record::from_home).unwrap_or_default();
        let now = self.release();
        let words = match &self.replaces {
            Some(before) => {
                let before = release(&before.name, None, Some(&before.version));
                Tenses {
                    will: words!(
                        applications_update = "replace { $before } with { $now } in { $into }",
                        before = before.clone(),
                        now = now.clone(),
                        into = Folder(into),
                        note = "A step of a plan, in its review: an application installed over an older one. before, now: its name and version; into: the folder it is in. Begins in lower case."
                    ),
                    did: words!(
                        applications_updated = "replaced { $before } with { $now }",
                        before = before,
                        now = now,
                        note = "What a step did, said once its plan ran. Begins in lower case."
                    ),
                    already: None,
                }
            }
            None => Tenses {
                will: words!(
                    applications_install_into = "install { $application } in { $into }",
                    application = now.clone(),
                    into = Folder(into),
                    note = "A step of a plan, in its review. application: its name and version; into: the folder it goes in. Begins in lower case."
                ),
                did: words!(
                    applications_installed_into = "installed { $application }",
                    application = now,
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            },
        };
        Change::Create {
            path,
            directory: true,
            words: Some(words),
        }
    }

    fn notes(&self) -> Vec<Words> {
        let size = Size(self.said.size);
        let mut out = Vec::new();
        out.extend(
            self.replaces
                .as_ref()
                .filter(|before| before.name != self.said.name)
                .map(|before| takes_over(&before.name, &self.said.name)),
        );
        out.push(match &self.said.program {
            Some(program) => words!(
                applications_note_from_archive = "It comes from { $file }, and starts { $program } in it.",
                file = Name::of(&self.entry.path),
                program = Name(program.clone()),
                note = "Under a step of a plan that installs an application from an archive. file: the archive's name; program: the path in it of the file the application starts."
            ),
            None => words!(
                applications_note_from = "It comes from { $file }.",
                file = Name::of(&self.entry.path),
                note = "Under a step of a plan that installs an application. file: the name of the file it is installed from."
            ),
        });
        out.extend(arch_note(&self.said.name, self.said.arch));
        out.push(if self.replaces.is_some() {
            words!(
                applications_note_update = "{ $format }, { $size } once installed. Only you will have it, and no password is needed. The version it replaces goes to the trash.",
                format = self.format.words(),
                size = size,
                note = "Under a step of a plan that installs an application over an older version. format: what the file is (AppImage, Archive); size: what it takes on disk."
            )
        } else {
            words!(
                applications_note_files = "{ $format }, { $size } once installed. Only you will have it, and no password is needed. Undo takes it away again.",
                format = self.format.words(),
                size = size,
                note = "Under a step of a plan that installs an application. format: what the file is (AppImage, Archive); size: what it takes on disk."
            )
        });
        out.extend(self.leaves.then(leaves));
        out.extend(claims(&self.said.opens));
        out
    }

    fn check(&self, ctx: &StepContext) -> StepStatus {
        if self.is_there() {
            return StepStatus::AlreadyDone;
        }
        let ready = || -> anyhow::Result<()> {
            let path = still(&self.entry, self.read)?;
            self.before()?;
            self.as_said(&path, ctx).map(drop)
        };
        match ready() {
            Ok(()) => StepStatus::Pending { reversible: true },
            Err(error) => conflict(Words::of_error(error)),
        }
    }

    fn writes(&self, _: &StepContext) -> Option<(PathBuf, u64)> {
        let home = Home::of(self.whose)?;
        let size = if self.format.is_archive() {
            let path = self.entry.resolve().ok()?;
            // Its copy, then what it holds.
            let held = archive_app::vet(&path, &*archive::listed(&path)?).ok()?;
            held.saturating_add(self.read.size)
        } else {
            self.read.size
        };
        // The nearest folder there: its own may not be made yet.
        let there = home.root.ancestors().find(|dir| dir.is_dir())?;
        Some((there.to_owned(), size))
    }

    fn work(&self, _: &StepContext, _: Option<u64>) -> u64 {
        self.read.size
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let source = still(&self.entry, self.read)?;
        let (home, before) = self.before()?;
        std::fs::create_dir_all(&home.root)?;
        let staging = ctx.stage(&home.root)?;
        let made = staging.path().join("made");
        let mut put = Put::default();
        let result = self
            .make(&source, &staging.path().join("given"), &made, ctx)
            .and_then(|brought| Ok((ctx.check_cancelled()?, brought).1))
            .and_then(|brought| {
                self.place(
                    &home,
                    before.as_ref(),
                    &brought,
                    &staging,
                    &made,
                    &mut put,
                    ctx,
                )
            });
        let result = result.inspect_err(|_| {
            // Taken back in turn: what was placed goes, what it replaced
            // comes back.
            for path in put.paths.iter().rev() {
                let taken = if *path == home.folder(&self.id) {
                    staging.take_back(path, &made)
                } else {
                    std::fs::remove_file(path)
                };
                if let Err(why) = taken {
                    tracing::warn!("{} stays: {why}", path.display());
                }
            }
            for back in put.back.iter().rev() {
                if let Err(why) = back.apply(ctx) {
                    tracing::warn!("what an install replaced stays in the trash: {why:#}");
                }
            }
        });
        if let Err(error) = staging.remove() {
            tracing::warn!("a staging folder stays: {error}");
        }
        let after = result?;
        let mut undo: Vec<Box<dyn Operation>> = put
            .paths
            .iter()
            .filter_map(EntryRef::from_path)
            .map(|entry| Box::new(Trash { entry }) as Box<dyn Operation>)
            .collect();
        undo.extend(put.back.into_iter().rev());
        undo.push(Box::new(Recorded {
            whose: self.whose,
            before: Some(after),
            after: before,
        }));
        Ok(Steps::of(undo))
    }
}

/// What an application's file brought, once unpacked.
struct Unpacked {
    /// Its program, from its folder.
    program: PathBuf,
    entry: Brought,
    icon: Option<Icon>,
}

impl Install {
    /// The step that installs the file at `entry`, looked at as one of the
    /// application `said`.
    pub fn of(
        subject: &Subject,
        entry: EntryRef,
        (said, whose, id): (&Said, Whose, &str),
        replaces: Option<&Entry>,
    ) -> Self {
        Install {
            entry,
            read: subject.read,
            sha256: subject.sha256.clone(),
            format: subject.format,
            whose,
            id: id.to_owned(),
            said: said.clone(),
            replaces: replaces.map(|app| Replaced {
                name: app.name.clone(),
                version: app.version.clone(),
                installed_at: app.installed_at,
            }),
            leaves: false,
        }
    }

    fn release(&self) -> Words {
        let said = &self.said;
        release(&said.name, said.shown.as_deref(), said.version.as_deref())
    }

    /// Whether this very file was installed already, by this step.
    fn is_there(&self) -> bool {
        let apps = Home::of(self.whose).and_then(|home| home.read().ok());
        apps.into_iter().flatten().any(|app| {
            app.id == self.id
                && app.is_files()
                && app.sha256 == self.sha256
                && app.name == self.said.name
                && app.version == self.said.version.as_deref().unwrap_or_default()
                && app.dir.as_deref().is_some_and(Path::is_dir)
                // Not the one it replaces, installed in the same second.
                && self.replaces.as_ref().is_none_or(|before| {
                    (before.installed_at, &before.version, &before.name)
                        != (app.installed_at, &app.version, &app.name)
                })
        })
    }

    /// Whether the file at `path` is the application this step says: its
    /// words may be anyone's (`apply_plan`).
    fn as_said(&self, path: &Path, ctx: &StepContext) -> anyhow::Result<subject::Looked> {
        let format = Format::of(path)?;
        anyhow::ensure!(
            format == self.format && format.installs() && !format.is_flatpak(),
            says_other(path, format.words())
        );
        let looked = subject::said(path, format, ctx.cancel_token())?;
        let said = &looked.said;
        anyhow::ensure!(
            *said == self.said && (self.replaces.is_some() || looked.is_recorded_as(&self.id)),
            says_other(
                path,
                release(&said.name, said.shown.as_deref(), said.version.as_deref())
            )
        );
        Ok(looked)
    }

    /// The record it goes in, and what it says of it, as it was planned.
    fn before(&self) -> anyhow::Result<(Home, Option<Entry>)> {
        let home = Home::of(self.whose).context("no home folder")?;
        // Of a plan given as data, too: never a path out of the folder.
        anyhow::ensure!(
            crate::desktop_entry::id_from(&self.id).as_deref() == Some(&self.id),
            "not an application's name: {:?}",
            self.id
        );
        let before = home.read()?.into_iter().find(|app| app.id == self.id);
        let same = match (&before, &self.replaces) {
            (Some(app), Some(was)) => {
                app.is_files()
                    && app.name == was.name
                    && app.version == was.version
                    && app.installed_at == was.installed_at
            }
            (None, None) => {
                let free = |path: PathBuf| path.symlink_metadata().is_err();
                free(home.folder(&self.id)) && free(home.entry(&self.id))
            }
            _ => false,
        };
        anyhow::ensure!(same, changed_since());
        if let Some(before) = &before {
            home.owned(before)?;
        }
        Ok((home, before))
    }

    /// Its files in `made`, a folder of their own: the AppImage itself, or
    /// what the archive holds in `app`, its one folder's where it has one.
    /// All of it from a copy in `beside`, held to what was looked at.
    fn make(
        &self,
        source: &Path,
        beside: &Path,
        made: &Path,
        ctx: &StepContext,
    ) -> anyhow::Result<Unpacked> {
        let source = &digest::copy(source, beside, &self.sha256, ctx)?;
        let looked = self.as_said(source, ctx)?;
        std::fs::create_dir(made)?;
        if self.format == Format::AppImage {
            let program = PathBuf::from(format!("{}.AppImage", self.id));
            std::fs::rename(source, made.join(&program))?;
            executable(&made.join(&program))?;
            return Ok(Unpacked {
                program,
                entry: looked.entry,
                icon: looked.icon,
            });
        }
        let unpacked = made.join("unpacked");
        std::fs::create_dir(&unpacked)?;
        archive::extract_all(
            source,
            &unpacked,
            ctx.cancel_token(),
            |_| {},
            || ctx.is_paused(),
            |_| None,
        )?;
        // Its one folder is the application's own.
        let mut program = PathBuf::from(&looked.program);
        let inside: Vec<_> = std::fs::read_dir(&unpacked)?.collect::<Result<_, _>>()?;
        let content = made.join("app");
        match inside.as_slice() {
            [one] if one.file_type()?.is_dir() => {
                program = PathBuf::from(program.strip_prefix(one.file_name())?);
                std::fs::rename(one.path(), &content)?;
                std::fs::remove_dir(&unpacked)?;
            }
            _ => std::fs::rename(&unpacked, &content)?,
        }
        let file = content.join(&program);
        let mut start = [0u8; 64];
        let read = skwir_core::fs::file::open_regular(&file)?.read(&mut start)?;
        anyhow::ensure!(
            archive_app::is_program(&start[..read]),
            words!(
                applications_not_a_program = "{ $file } in { $name } is no program",
                file = Name(looked.program.clone()),
                name = Name::of(source),
                note = "Why an archive dropped on Applications is not installed: the file that would be its program is something else. file: its path in the archive; name: the archive's."
            )
        );
        executable(&file)?;
        Ok(Unpacked {
            program: Path::new("app").join(program),
            entry: looked.entry,
            icon: looked.icon,
        })
    }

    /// Put what was made in place, what it replaces put in the trash
    /// first, and record it.
    #[allow(clippy::too_many_arguments, reason = "each is a part of one act")]
    fn place(
        &self,
        home: &Home,
        before: Option<&Entry>,
        brought: &Unpacked,
        staging: &op::Staging,
        made: &Path,
        put: &mut Put,
        ctx: &StepContext,
    ) -> anyhow::Result<Entry> {
        let old = before.map(|app| home.owned(app)).transpose()?;
        let old = old.unwrap_or_default();
        // The command the desktop's installer made of it, a link: made
        // again below, to the new program.
        let commands: Vec<PathBuf> = old
            .iter()
            .filter(|path| path.is_symlink() && path.parent() == record::commands().as_deref())
            .cloned()
            .collect();
        for old in &old {
            let entry = EntryRef::from_path(old).with_context(changed_since)?;
            put.back.extend(Trash { entry }.apply(ctx)?);
        }
        let folder = home.folder(&self.id);
        staging.place_within(made, &folder)?;
        put.paths.push(folder.clone());
        let program = folder.join(&brought.program);
        for command in commands {
            std::os::unix::fs::symlink(&program, &command)?;
            put.paths.push(command);
        }
        let named = format!("{}{}", home.prefix, self.id);
        let icon = match &brought.icon {
            Some(icon) => {
                let theme = home.data.join("icons").join("hicolor").join(icon.folder());
                let at = theme
                    .join("apps")
                    .join(format!("{named}.{}", icon.extension()));
                // One left behind by an application gone, under our name.
                if let Some(entry) = EntryRef::from_path(&at) {
                    put.back.extend(Trash { entry }.apply(ctx)?);
                }
                write_new(&at, &icon.bytes)?;
                put.paths.push(at);
                Some(named.as_str())
            }
            None => None,
        };
        let image = self.format == Format::AppImage;
        let marks = [
            (format!("{}-App-Id", home.mark), self.id.clone()),
            (
                format!("{}-Format", home.mark),
                if image { "appimage" } else { "portable" }.to_owned(),
            ),
        ];
        let entry_file = home.entry(&self.id);
        let text = brought.entry.written(&program, icon, &marks)?;
        write_new(&entry_file, text.as_bytes())?;
        put.paths.push(entry_file.clone());
        let after = Entry {
            id: self.id.clone(),
            name: self.said.name.clone(),
            version: self.said.version.clone().unwrap_or_default(),
            family: Some(if image { "app-image" } else { "portable" }.to_owned()),
            format: serde_json::to_value(self.format)?
                .as_str()
                .map(str::to_owned),
            source_file: Path::new(&self.entry.path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            sha256: self.sha256.clone(),
            installed_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs()),
            desktop_id: Some(named),
            desktop_file: Some(entry_file),
            dir: Some(folder),
            paths: put.paths.clone(),
            rest: toml::Table::new(),
        };
        home.put(&self.id, before, Some(&after))?;
        Ok(after)
    }
}

/// Let the file at `path` be run by its user, and read by everyone.
fn executable(path: &Path) -> std::io::Result<()> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

/// A new file at `path` holding `bytes`, its folders made; never over one
/// there.
fn write_new(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let folder = path.parent().context("no folder")?;
    std::fs::create_dir_all(folder)?;
    let mut staged = tempfile::NamedTempFile::new_in(folder)?;
    staged.write_all(bytes)?;
    staged
        .as_file()
        .set_permissions(std::fs::Permissions::from_mode(0o644))?;
    staged.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

/// The record of what is installed, changed: an application put on it or
/// taken off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Recorded {
    pub whose: Whose,
    pub before: Option<Entry>,
    pub after: Option<Entry>,
}

impl op::Kind for Recorded {
    const KIND: &'static str = "record_application";
}

impl Recorded {
    fn app(&self) -> anyhow::Result<&Entry> {
        let app = self.before.as_ref().or(self.after.as_ref());
        let app = app.context("no application")?;
        let one = [&self.before, &self.after]
            .into_iter()
            .flatten()
            .all(|entry| entry.id == app.id);
        anyhow::ensure!(one, "two applications in one step");
        Ok(app)
    }
}

impl op::Effect for Recorded {
    fn describe(&self) -> Change {
        let name = self
            .app()
            .map_or_else(|_| String::new(), |app| app.name.clone());
        let path = Home::of(self.whose)
            .map(|home| home.root)
            .unwrap_or_default();
        let words = if self.after.is_some() {
            Tenses {
                will: words!(
                    applications_list = "list { $name } as installed",
                    name = Name(name.clone()),
                    note = "A step of a plan, in its review: the list of installed applications says this one. Begins in lower case."
                ),
                did: words!(
                    applications_listed = "listed { $name } as installed",
                    name = Name(name),
                    note = "What a step did. Begins in lower case."
                ),
                already: None,
            }
        } else {
            Tenses {
                will: words!(
                    applications_unlist = "list { $name } as no longer installed",
                    name = Name(name.clone()),
                    note = "A step of a plan, in its review: the list of installed applications no longer says this one. Begins in lower case."
                ),
                did: words!(
                    applications_unlisted = "listed { $name } as no longer installed",
                    name = Name(name),
                    note = "What a step did. Begins in lower case."
                ),
                already: None,
            }
        };
        Change::Metadata {
            path,
            field: FIELD.to_owned(),
            words: Some(words),
        }
    }

    fn check(&self, _: &StepContext) -> StepStatus {
        let status = || -> anyhow::Result<StepStatus> {
            let id = &self.app()?.id;
            let home = Home::of(self.whose).context("no home folder")?;
            let now = home.read()?.into_iter().find(|app| app.id == *id);
            let is = |wanted: &Option<Entry>| match (&now, wanted) {
                (Some(now), Some(wanted)) => now.is(wanted),
                (None, None) => true,
                _ => false,
            };
            Ok(if is(&self.before) {
                StepStatus::Pending { reversible: true }
            } else if is(&self.after) {
                StepStatus::AlreadyDone
            } else {
                conflict(changed_since())
            })
        };
        status().unwrap_or_else(|error| conflict(Words::of_error(error)))
    }

    fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let id = &self.app()?.id;
        let home = Home::of(self.whose).context("no home folder")?;
        if let (Some(before), None) = (&self.before, &self.after) {
            // What is left could be uninstalled by nobody.
            let left = before
                .recorded()
                .find(|path| path.symlink_metadata().is_ok());
            if let Some(left) = left {
                return Err(words!(
                    applications_left = "{ $name } is still there ({ $path }), and stays listed as installed",
                    name = Name(before.name.clone()),
                    path = Folder(record::from_home(left)),
                    note = "Why an uninstall stopped: some of the application's files could not be removed. name: the application's; path: the first of them."
                )
                .into());
            }
        }
        home.put(id, self.before.as_ref(), self.after.as_ref())?;
        Ok(Some(Box::new(Recorded {
            whose: self.whose,
            before: self.after.clone(),
            after: self.before.clone(),
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_application_opens_is_said_whole_addresses_first() {
        assert_eq!(claims(&[]), None);
        let mut opens: Vec<String> = (0..30).map(|n| format!("x-made/kind{n}")).collect();
        opens.push("x-scheme-handler/garden".to_owned());
        let said = claims(&opens).unwrap().say_plain();
        assert!(said.contains("opens garden:, x-made/kind0, "), "{said}");
        assert!(said.contains("x-made/kind29:"), "{said}");
    }
}
