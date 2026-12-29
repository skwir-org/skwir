//! skwir plugin: copies in another format (ADR-179). Convert To, a
//! submenu of a selection's menu, offers each format every selected file
//! reaches, its own left out; each file then gets a copy beside it named
//! with the format's ending (`photo.webp` → `photo.png`), made by the
//! print helper's `--convert` mode (`skwir_platform::convert_job`), which
//! links the engine (`skwir-shrink`'s `convert`). JPEG asks its quality
//! first (`dialog`); every other format converts at once. What a copy
//! could not keep (transparency, frames, depth, a profile, metadata) is
//! said after, for its file.
//!
//! Each copy is a step of a plan, undone to the trash, as a copy is.
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use skwir_core::App;
use skwir_core::app::NotifyLevel;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::convert::{Format, JPEG_QUALITY, Job, READS};
use skwir_core::op::CouldntExt as _;
use skwir_core::op::{
    self, Change, EntryArg, EntryRef, Made, Operation, Plan, StepContext, StepStatus, Tenses,
};
use skwir_core::os_path::PathArg;
use skwir_core::plugin::{AppRef, Plugin};
use skwir_core::registry::MenuItem;
use skwir_core::scheduler::Priority;
use skwir_core::settings::SettingSpec;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::mime::{self, Mime, Types};
use skwir_platform::process::Metered;

mod dialog;

const ID: &str = "convert";

/// The step's kind in a plan.
const KIND: &str = "convert_copy";

/// Whether a copy leaves out where a picture was taken.
pub const LEAVE_LOCATION_OUT: &str = "convert.leave_location_out";

/// The settings' section it is under, on the Privacy page.
const SECTION: &str = "convert";

/// The types the engine converts, as the database knows them.
static CONVERTS: Types = Types::new(READS);

/// What Convert To is asked with, by its menu or a script.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ConvertArgs {
    /// The files; the selection's without.
    #[serde(default)]
    pub entries: Vec<EntryArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// The format each copy is made in.
    pub to: Format,
    /// A JPEG copy's quality, 1 to 100 (90 without).
    #[serde(default)]
    pub quality: Option<u8>,
    /// Whether a copy keeps where a picture was taken; the setting
    /// (`convert.leave_location_out`) says without.
    #[serde(default)]
    pub location: Option<bool>,
    /// The folder the copies are made in; each file's own without.
    #[serde(default)]
    pub dest: Option<PathArg>,
}

/// The convert plugin, one for each app it is added to.
#[derive(Default)]
pub struct ConvertPlugin {
    held: Held,
}

/// What the plugin holds for its app, cloned into its commands and steps:
/// the app, for a step (a step is data, not the app's: `AppRef`), and the
/// dialog's last choice. Never a static: two apps in one process hold
/// their own.
#[derive(Clone, Default)]
struct Held {
    app: AppRef,
    last: dialog::Last,
}

impl Plugin for ConvertPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(convert_plugin_title = "Convert To")
    }

    fn description(&self) -> Words {
        words!(
            convert_plugin_description = "Make a copy of pictures in another format beside them: PNG, JPEG, WebP, TIFF, BMP or PDF",
            note = "The formats' names, as written."
        )
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        // Reads what it converts, starts the print helper, writes copies.
        skwir_core::permissions::Capabilities::of(&[
            Capability::Read,
            Capability::Write,
            Capability::Programs,
        ])
    }

    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        vec![
            skwir_platform::print_job::WORKER
                .requirement(words!(
                    convert_requirement = "Converting files",
                    note =
                        "What stops working without the print helper program, on the Plugins page."
                ))
                .required(),
        ]
    }

    fn register(&self, app: &App) {
        self.held.app.hold(app);
        app.settings.declare(
            SettingSpec::toggle(
                LEAVE_LOCATION_OUT,
                words!(
                    convert_setting_location = "Leave out where pictures were taken",
                    note = "A switch's title, on the Privacy page: a picture's copy in another format (Convert To) keeps no location."
                ),
                words!(
                    convert_setting_location_description = "A picture's copy in another format keeps its date and camera, without its location.",
                    note = "The description of the switch leaving a location out of converted pictures."
                ),
                false,
            )
            .page(skwir_core::settings::page::PRIVACY)
            .section_of(
                SECTION,
                words!(
                    convert_section = "Converted copies",
                    note = "A section of the Privacy page: copies of files made in another format by Convert To."
                ),
            ),
        );
        // A step rebuilt from its data (a plan kept, redone) reaches the
        // app as one made here does.
        let rebuilt = self.held.app.clone();
        app.ops.register_with(ID, KIND, move |data| {
            let step = ConvertCopy {
                app: rebuilt.clone(),
                ..serde_json::from_value(data)?
            };
            Ok(Box::new(step))
        });
        let made = self.held.app.clone();
        app.commands
            .register::<ConvertArgs, _>(
                ID,
                Topic::Files,
                "convert.to",
                words!(convert_to = "Convert To a Format"),
                words!(
                    convert_to_description = "Make a copy of each picture (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, TGA, Netpbm, QOI, SVG) in the format `to` (png, jpeg, webp, tiff, bmp, pdf) beside it, or in `dest`, named with the format's ending; `quality` a JPEG's, 1 to 100; `location` false leaves out where it was taken (the setting says without). What the format cannot keep is said (plan)",
                    note = "Read by agents and in F1's list of actions: the words in backticks are the command's arguments, png to pdf the values `to` takes, as written, and the formats' names as written."
                ),
                move |a, app| Ok(Outcome::Plan(plan_of(app, &a, &made)?)),
            )
            .plans();
        let held = self.held.clone();
        app.commands
            .register::<ConvertArgs, _>(
                ID,
                Topic::Files,
                "convert.to_ask",
                words!(convert_to_ask = "Convert To…"),
                words!(
                    convert_to_ask_description = "Make a copy of each picture in another format beside it, as `convert.to` does, asking a JPEG's quality first"
                ),
                move |a, app| {
                    match resolved(app, a) {
                        Ok(args) => ask_first(app, args, held.clone()),
                        Err(error) => app.notify(NotifyLevel::Error, Words::of_error(error)),
                    }
                    Ok(Outcome::Done)
                },
            )
            // A dialog for the user, which runs what they answer as their
            // own: never an agent's.
            .user_only();
        menus(app);
    }

    fn on_disable(&self, _app: &App) {
        self.held.last.forget();
        // A step of a plan made before is refused from here on.
        self.held.app.release();
    }
}

/// One item a format in Convert To, offered where every selected file is
/// of a type the engine reads other than the format's own.
fn menus(app: &App) {
    for (index, to) in (0..).zip(Format::ALL) {
        let from: Vec<&str> = READS
            .iter()
            .copied()
            .filter(|&mime| mime != to.mime())
            .collect();
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                to.words(),
                "image",
                330 + index,
                Invocation::new("convert.to_ask").with("to", to.key()),
            )
            .when(&format!(
                "selection !place !restores kind:{}",
                from.join(",")
            ))
            .submenu(skwir_core::registry::submenus::convert_to()),
        );
    }
}

/// `args` with what they name taken now, as the menu is chosen: the pane
/// and the files selected there, so the copies are of what was asked
/// whatever the window shows by the time they are made.
fn resolved(app: &App, args: ConvertArgs) -> anyhow::Result<ConvertArgs> {
    let pane = app.pane_or_active(args.pane);
    let entries = app
        .targets(Some(pane), args.entries)?
        .into_iter()
        .map(EntryArg::from)
        .collect();
    Ok(ConvertArgs {
        entries,
        pane: Some(pane),
        ..args
    })
}

/// On a worker: JPEG's dialog where JPEG is asked, then the plan applied
/// as the user's action.
fn ask_first(app: &App, args: ConvertArgs, held: Held) {
    let weak = app.weak();
    app.scheduler.spawn(
        Priority::Normal,
        "convert-dialog",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let cancel = app.lifetime().child();
            if let Err(error) = asked_then(&app, args, &held, &cancel) {
                app.notify(NotifyLevel::Error, Words::of_error(error));
            }
            app.wake();
        },
    );
}

fn asked_then(
    app: &Arc<App>,
    args: ConvertArgs,
    held: &Held,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    let args = if args.to == Format::Jpeg && args.quality.is_none() {
        let files = typed(app, &args)?;
        let first = files
            .first()
            .map_or_else(String::new, |(entry, _)| display_name(&entry.path));
        let Some(quality) = dialog::ask(app, files.len(), &first, &held.last, cancel) else {
            return Ok(());
        };
        ConvertArgs {
            quality: Some(quality),
            ..args
        }
    } else {
        args
    };
    app.apply_whole(plan_of(app, &args, &held.app)?);
    Ok(())
}

/// The files `args` name (the selection's without), each with the type
/// the engine reads it as; one it does not read, or already of the
/// format, is refused, named.
fn typed(app: &App, args: &ConvertArgs) -> anyhow::Result<Vec<(EntryRef, String)>> {
    let typed = app.targets_typed(args.pane, args.entries.clone())?;
    anyhow::ensure!(
        !typed.is_empty(),
        words!(convert_nothing = "Nothing to convert")
    );
    let mimes = mime::of_all(typed.iter().map(|(_, typed)| typed));
    let own = Mime(args.to.mime().to_owned());
    typed
        .into_iter()
        .zip(mimes)
        .map(|((entry, typed), mime)| {
            // A file alone: a folder, a pipe or a package is none.
            let lineage = mime
                .filter(|_| typed.file().is_some())
                .map(|mime| mime::lineage(&mime))
                .unwrap_or_default();
            let Some(from) = lineage.iter().find(|m| CONVERTS.contains(m.as_str())) else {
                anyhow::bail!(words!(
                    convert_not_a_picture = "{ $name } is not a picture Skwir converts",
                    name = Name::of(&entry.path),
                    note = "Skwir is the program's name."
                ));
            };
            anyhow::ensure!(
                !lineage.contains(&own),
                words!(
                    convert_already = "{ $name } is already a { $format } file",
                    name = Name::of(&entry.path),
                    format = args.to.words(),
                    note = "format: a format's name, as written (PNG, JPEG)."
                )
            );
            Ok((entry, from.as_str().to_owned()))
        })
        .collect()
}

/// The plan of `args`: a step a file, each copy beside its file (in
/// `dest` when named), each reaching the app as `reach` holds it.
fn plan_of(app: &App, args: &ConvertArgs, reach: &AppRef) -> anyhow::Result<Plan> {
    let files = typed(app, args)?;
    let quality = args.quality.unwrap_or(JPEG_QUALITY);
    anyhow::ensure!(
        (1..=100).contains(&quality),
        words!(
            convert_quality_range = "A JPEG's `quality` is from 1 to 100",
            note = "An error an agent or a script reads: `quality` is the command's argument, as written."
        )
    );
    let leave_location_out = match args.location {
        Some(kept) => !kept,
        None => app
            .settings
            .get::<bool>(LEAVE_LOCATION_OUT)
            .unwrap_or(false),
    };
    let mut plan = Plan::new(words!(
        convert_plan = "{ $count ->
            [1] convert { $name } to { $format }
           *[other] convert { $count } files to { $format }
        }",
        count = files.len(),
        name = files
            .first()
            .map_or_else(|| Name(String::new()), |(entry, _)| Name::of(&entry.path)),
        format = args.to.words(),
        note = "A plan's title, in its review, Activity and the History: the file, or how many, and the format (PNG, JPEG), as written. Begins in lower case: said inside other words too."
    ));
    for (entry, from) in files {
        let dest_dir = match &args.dest {
            Some(PathArg(dest)) => dest.clone(),
            None => entry
                .path
                .parent()
                .with_context(|| {
                    words!(
                        convert_no_folder = "The file is in no folder",
                        note = "An error an agent or a script reads: the file named is a root."
                    )
                })?
                .to_owned(),
        };
        let name = copy_name(&entry.path, args.to);
        plan.push(ConvertCopy {
            entry,
            from,
            to: args.to,
            dest_dir,
            name,
            quality,
            leave_location_out,
            app: reach.clone(),
        });
    }
    Ok(plan)
}

/// What the copy of `path` in `to` is named: its name with the format's
/// ending in place of its own.
fn copy_name(path: &Path, to: Format) -> OsString {
    let mut name = path.file_stem().unwrap_or(path.as_os_str()).to_owned();
    name.push(".");
    name.push(to.extension());
    name
}

/// A name as shown: its last part, as it reads.
fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// A copy of `entry`, of type `from`, made in `to` in `dest_dir` as
/// `name`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConvertCopy {
    pub entry: EntryRef,
    pub from: String,
    pub to: Format,
    #[serde(with = "skwir_core::os_path")]
    #[schemars(with = "PathArg")]
    pub dest_dir: PathBuf,
    #[serde(with = "skwir_core::os_path")]
    #[schemars(with = "PathArg")]
    pub name: OsString,
    #[serde(default = "jpeg_quality")]
    pub quality: u8,
    #[serde(default)]
    pub leave_location_out: bool,
    /// The app it is made in, as the plugin holds it: no part of its data.
    #[serde(skip)]
    #[schemars(skip)]
    pub app: AppRef,
}

fn jpeg_quality() -> u8 {
    JPEG_QUALITY
}

impl ConvertCopy {
    fn target(&self) -> PathBuf {
        self.dest_dir.join(&self.name)
    }
}

impl op::Kind for ConvertCopy {
    const KIND: &'static str = KIND;
}

impl op::Effect for ConvertCopy {
    /// Its file's bytes: the plan's time left told from its start.
    fn work(&self, _: &StepContext, _: Option<u64>) -> u64 {
        std::fs::metadata(&self.entry.path).map_or(0, |meta| meta.len())
    }

    fn footprint(&self, _: &op::footprint::Volumes) -> Option<op::footprint::Footprint> {
        // A name taken there is kept beside when its turn comes.
        Some(
            op::footprint::Footprint::default()
                .read(&self.entry.path)
                .settles_name(&self.target(), true)
                .heavy_if(true),
        )
    }

    fn describe(&self) -> Change {
        let what = || Name::of(&self.entry.path);
        let copy = || Name::of(&self.target());
        let format = || self.to.words();
        Change::Create {
            path: self.target(),
            directory: false,
            words: Some(Tenses {
                will: words!(
                    convert_make = "make { $copy }, { $file } in { $format }",
                    copy = copy(),
                    file = what(),
                    format = format(),
                    note = "A step of a plan, in its review: the copy's name, its file's, then the format (PNG, JPEG) as written. Begins in lower case."
                ),
                did: words!(
                    convert_made = "made { $copy }, { $file } in { $format }",
                    copy = copy(),
                    file = what(),
                    format = format(),
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: Some(words!(
                    convert_made_already = "{ $copy } was already { $file } in { $format }",
                    copy = copy(),
                    file = what(),
                    format = format()
                )),
            }),
        }
    }

    fn check(&self, ctx: &StepContext) -> StepStatus {
        let conflict = |reason: Words| StepStatus::Conflict { reason };
        if let Err(invalid) = op::valid_file_name(&self.name) {
            return conflict(Words::of_error(invalid));
        }
        if let Err(error) = self.entry.resolve() {
            return conflict(error.words());
        }
        if !ctx.is_folder(&self.dest_dir) {
            return conflict(words!(
                convert_not_a_folder = "{ $name } is not a folder",
                name = Name::of(&self.dest_dir),
                note = "Why a copy in another format is not made: where it goes is no folder."
            ));
        }
        // A copy is made aside and moved into place, which a folder that
        // takes only copies written in place (a camera, a phone) does not do.
        if !ctx.stages_in(&self.dest_dir) {
            return conflict(words!(
                convert_in_place_only =
                    "{ $name } takes only copies written in place: no converted copy is made there",
                name = Name::of(&self.dest_dir),
                note = "Why a copy in another format is not made: the folder (a camera's or a phone's) cannot take a file made aside and moved in."
            ));
        }
        if ctx.exists(&self.target()) {
            return conflict(words!(
                convert_already_there = "{ $name } is already there",
                name = Name::of(&self.target())
            ));
        }
        StepStatus::Pending { reversible: true }
    }

    fn makes(&self, _: &StepContext) -> Option<Made> {
        Some(Made {
            target: self.target(),
            from: self.entry.path.clone(),
            inputs: vec![self.entry.path.clone()],
            folder: false,
            size: None,
            words: op::MakeWords {
                verb: words!(
                    convert_make_verb = "Convert",
                    note = "The button of the question asking what becomes of the name a converted copy finds taken: make it, once that is answered."
                ),
                waiting: words!(
                    convert_nothing_made = "Nothing is converted until you choose.",
                    note = "Under the title of the question asking what becomes of the name a converted copy finds taken."
                ),
                cancelled: words!(
                    convert_clash_cancelled = "Cancelled: nothing was converted",
                    note = "A converted copy found its name taken, asked what becomes of it, and the user cancelled it."
                ),
            },
        })
    }

    fn made_as(&self, name: OsString) -> Option<Box<dyn Operation>> {
        Some(Box::new(ConvertCopy {
            name,
            ..self.clone()
        }))
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let target = self.target();
        let app = self.app.get().with_context(|| {
            words!(
                convert_plugin_off = "Converting needs the Convert To plugin on",
                note = "Why a step of a plan made before was refused: the plugin was turned off since."
            )
        })?;
        let cancel = ctx.cancel_token();
        let source = self.entry.resolve()?;
        // Made in a folder of Skwir's cache, in the lane of what it reads:
        // only the copy goes where it is kept, staged there and put in
        // place; the folder goes when it is done.
        let work = work_folder(&app).with_context(|| {
            words!(
                convert_work_folder = "A folder to make the copy in",
                note = "What could not be made, before why: a folder in Skwir's cache."
            )
        })?;
        let job = Job {
            input: source.clone(),
            from: self.from.clone(),
            output: PathBuf::new(),
            to: self.to,
            quality: self.quality,
            leave_location_out: self.leave_location_out,
        };
        let name = format!("copy.{}", self.to.extension());
        let (weak, token, at, gauge) = (
            app.weak(),
            cancel.clone(),
            work.path().to_owned(),
            ctx.gauge(),
        );
        let made = in_lane(&app, &source, "convert", cancel, move || {
            let _app = weak.upgrade().with_context(|| {
                words!(
                    convert_closing = "Skwir is closing",
                    note = "Why a converted copy was not made. Skwir is the program's name."
                )
            })?;
            // Its size announced, read here in its lane, so the window
            // shows the copy being made, with Cancel, however long it takes.
            let size = std::fs::metadata(&job.input).map_or(1, |meta| meta.len().max(1));
            gauge.announce(size);
            let metered = Mutex::new(Metered::new(gauge.clone(), size));
            let meter = || metered.lock().unwrap_or_else(PoisonError::into_inner);
            let went = |fraction: f64| meter().went(fraction);
            let held = || gauge.is_paused();
            let follow = skwir_platform::process::Follow::new(&went, &held);
            let made = skwir_platform::convert_job::made(job, &at, &name, &token, &follow);
            meter().went(1.0);
            made
        });
        if cancel.is_cancelled() && made.is_err() {
            return Err(op::Cancelled.into());
        }
        let (copy, made) = made?;
        for loss in made.losses {
            ctx.say(words!(
                convert_loss_note = "{ $name }: { $said }",
                name = Name::of(&self.entry.path),
                said = loss.words(),
                note =
                    "What a file's copy in another format could not keep, after the file's name."
            ));
        }
        ctx.check_cancelled()?;
        let staging = ctx.stage(&self.dest_dir)?;
        let staged = staging.path().join("made");
        // Read from the file as it was checked, never again by its name,
        // which the helper could have left a link at.
        let kept = copied(copy.file, &staged);
        let result = kept.map_err(anyhow::Error::from).and_then(|()| {
            ctx.check_cancelled()?;
            staging.place(&staged, &target).couldnt(|| {
                skwir_core::op::Couldnt::new(
                    &target,
                    words!(
                        convert_not_placed = "{ $name } could not be placed in { $folder }",
                        name = Name::of(&target),
                        folder = Name::of(&self.dest_dir),
                        note = "A converted copy could not be put in place; why follows."
                    ),
                )
            })
        });
        if let Err(e) = staging.remove() {
            tracing::warn!("a staging folder stays: {e}");
        }
        if cancel.is_cancelled() && result.is_err() {
            return Err(op::Cancelled.into());
        }
        result?;
        let made = EntryRef::from_path(&target).with_context(|| {
            words!(
                convert_went_missing = "{ $name } went missing as it was made",
                name = Name::of(&target)
            )
        })?;
        // Undone to the trash, as a copy is: it may have been changed since.
        Ok(Some(Box::new(op::Trash { entry: made })))
    }
}

/// A folder of its own in the plugin's corner of Skwir's cache, for a
/// copy being made, removed when dropped.
fn work_folder(app: &App) -> std::io::Result<tempfile::TempDir> {
    let folder = app.cache.namespace(ID).folder("work");
    std::fs::create_dir_all(&folder)?;
    tempfile::Builder::new().prefix("copy-").tempdir_in(folder)
}

/// What `from` holds written at `to`, a name nothing has.
fn copied(mut from: std::fs::File, to: &Path) -> std::io::Result<()> {
    let mut out = std::fs::File::create_new(to)?;
    std::io::copy(&mut from, &mut out)?;
    out.sync_all()
}

/// `work` run in the lane of `path` (its remote's, a link on the way
/// followed, the shared one elsewhere: `fs::reach::Reads`) and waited for
/// here, so a server that stopped answering holds its own lane (AGENTS.md,
/// remote paths). An error when `cancel` fires first.
fn in_lane<T: Send + 'static>(
    app: &App,
    path: &Path,
    label: &'static str,
    cancel: &CancelToken,
    work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    let (said, heard) = std::sync::mpsc::sync_channel(1);
    app.scheduler.spawn_reading(
        skwir_core::fs::reach::Reads::path(path),
        Priority::Normal,
        label,
        cancel.clone(),
        move || {
            let _ = said.send(work());
        },
    );
    loop {
        match heard.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return result,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
            Err(_) => anyhow::bail!(words!(convert_cancelled = "Converting was cancelled")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_takes_the_format_s_ending_in_place_of_its_own() {
        assert_eq!(
            copy_name(Path::new("/example/photo.webp"), Format::Png),
            "photo.png"
        );
        assert_eq!(
            copy_name(Path::new("/example/IMG 0001.HEIC.png"), Format::Jpeg),
            "IMG 0001.HEIC.jpg"
        );
        assert_eq!(
            copy_name(Path::new("/example/scan"), Format::Pdf),
            "scan.pdf"
        );
        assert!(
            op::valid_file_name(&copy_name(Path::new("/example/l'été.gif"), Format::Webp)).is_ok()
        );
    }

    #[test]
    fn every_format_is_offered_from_every_type_but_its_own() {
        for to in Format::ALL {
            let from: Vec<&str> = READS.iter().copied().filter(|&m| m != to.mime()).collect();
            assert_eq!(
                from.len(),
                READS.len() - usize::from(READS.contains(&to.mime()))
            );
            assert!(from.iter().all(|m| mime::names_types(m)), "{to:?}");
        }
    }
}
