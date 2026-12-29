//! skwir plugin: copies in another format (ADR-179). Convert To, a
//! submenu of a selection's menu, offers each format every selected file
//! reaches, its own left out; each file then gets a copy beside it named
//! with the format's ending (`photo.webp` → `photo.png`), made by the
//! print helper's `--convert` mode (`skwir_platform::convert_job`), which
//! links the engine (`skwir-shrink`'s `convert`). A picture the engine
//! does not read (a camera's raw file, a Photoshop document, HEIC where
//! its build reads it) is read by `ImageMagick` where it is installed, run
//! isolated, into a PNG the engine then converts. JPEG asks its quality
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
use skwir_core::convert::{Format, JPEG_QUALITY, Job, NOT_READS, READS};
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
use skwir_platform::magick::Magick;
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

/// Whether `ImageMagick` is installed and runs isolated here, and what it
/// reads: asked once, on a worker, shared by the plugin's commands and
/// steps.
type Probe = Arc<std::sync::OnceLock<Option<Magick>>>;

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
    magick: Probe,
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
        let (rebuilt, probe) = (self.held.app.clone(), self.held.magick.clone());
        app.ops.register_with(ID, KIND, move |data| {
            let step = ConvertCopy {
                app: rebuilt.clone(),
                magick: probe.clone(),
                ..serde_json::from_value(data)?
            };
            Ok(Box::new(step))
        });
        let made = self.held.clone();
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
        menus(app, &[]);
        widened(app, &self.held.magick);
    }

    fn on_disable(&self, _app: &App) {
        self.held.last.forget();
        // A step of a plan made before is refused from here on.
        self.held.app.release();
    }
}

/// One item a format in Convert To, offered where every selected file is
/// of a type the engine reads, or `ImageMagick` does (`more`), other than
/// the format's own. A camera's raw file, which the database says is a
/// TIFF, is not offered by the engine's types alone (`NOT_READS`).
fn menus(app: &App, more: &[String]) {
    app.registry.menus.replace_owner(ID, items(more));
}

fn items(more: &[String]) -> Vec<MenuItem> {
    let not_read = if more.is_empty() {
        format!(" !has:{},video/*", NOT_READS.join(","))
    } else {
        " !has:video/*".to_owned()
    };
    (0..)
        .zip(Format::ALL)
        .map(|(index, to)| {
            let from: Vec<&str> = READS
                .iter()
                .copied()
                .chain(more.iter().map(String::as_str))
                .filter(|&mime| mime != to.mime())
                .collect();
            MenuItem::new(
                "context",
                to.words(),
                "image",
                330 + index,
                Invocation::new("convert.to_ask").with("to", to.key()),
            )
            .when(&format!(
                "selection !place !restores kind:{}{not_read}",
                from.join(",")
            ))
            .submenu(skwir_core::registry::submenus::convert_to())
        })
        .collect()
}

/// On a worker: `ImageMagick` looked for, and Convert To offered for what
/// it reads beside the engine, the same items widened (refused once the
/// plugin is off: `replace_owner`).
fn widened(app: &App, probe: &Probe) {
    let (weak, probe) = (app.weak(), probe.clone());
    app.scheduler.spawn(
        Priority::Background,
        "convert.magick",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(magick) = found(&app, &probe) else {
                return;
            };
            let more: Vec<String> = mime::known()
                .into_iter()
                .filter(|mime| !CONVERTS.contains(mime.as_str()) && magick.draws(mime.as_str()))
                .map(|mime| mime.0)
                .collect();
            if !more.is_empty() {
                menus(&app, &more);
            }
        },
    );
}

/// `ImageMagick`, looked for once (its answer kept in the plugin's cache by
/// the programs' paths and times). Runs it the first time: a worker's.
fn found<'a>(app: &App, probe: &'a Probe) -> Option<&'a Magick> {
    probe
        .get_or_init(|| Magick::find_kept(Some(&app.cache.namespace(ID))))
        .as_ref()
}

/// `ImageMagick` as far as it is known without waiting: the window's thread
/// never runs it to find out.
fn known<'a>(app: &App, probe: &'a Probe) -> Option<&'a Magick> {
    if skwir_core::scheduler::on_window_thread() {
        probe.get().and_then(Option::as_ref)
    } else {
        found(app, probe)
    }
}

/// How a file is converted.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    /// By the engine, read as this type of those it reads.
    Engine(String),
    /// Read by `ImageMagick` first, as the file's own type says.
    Magick(String),
}

/// How a file of type `lineage` (its own type first, then those it
/// descends from) is converted: by the engine where it is, or descends
/// from, a type the engine reads and from none it does not (a raw file);
/// else by `ImageMagick` where it reads it; none for what is no picture.
fn route(lineage: &[Mime], path: &Path, magick: Option<&Magick>) -> Option<Route> {
    let own = lineage.first()?;
    if own.top_level() != "image" {
        return None;
    }
    let not_read = lineage.iter().any(|m| NOT_READS.contains(&m.as_str()));
    if !not_read && let Some(read) = lineage.iter().find(|m| CONVERTS.contains(m.as_str())) {
        return Some(Route::Engine(read.as_str().to_owned()));
    }
    magick
        .and_then(|magick| magick.format(own.as_str(), Some(path)))
        .map(|_| Route::Magick(own.as_str().to_owned()))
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
        let files = typed(app, &args, &held.magick)?;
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
    app.apply_whole(plan_of(app, &args, held)?);
    Ok(())
}

/// The files `args` name (the selection's without), each with how it is
/// converted; one neither the engine nor `ImageMagick` reads, or already of
/// the format, is refused, named.
fn typed(app: &App, args: &ConvertArgs, probe: &Probe) -> anyhow::Result<Vec<(EntryRef, Route)>> {
    let magick = known(app, probe);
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
            let Some(route) = route(&lineage, &entry.path, magick) else {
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
            Ok((entry, route))
        })
        .collect()
}

/// The plan of `args`: a step a file, each copy beside its file (in
/// `dest` when named), each reaching the app as `held` holds it.
fn plan_of(app: &App, args: &ConvertArgs, held: &Held) -> anyhow::Result<Plan> {
    let files = typed(app, args, &held.magick)?;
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
    for (entry, route) in files {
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
        let (from, by_magick) = match route {
            Route::Engine(from) => (from, false),
            Route::Magick(from) => (from, true),
        };
        plan.push(ConvertCopy {
            entry,
            from,
            by_magick,
            to: args.to,
            dest_dir,
            name,
            quality,
            leave_location_out,
            app: held.app.clone(),
            magick: held.magick.clone(),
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
/// `name`; read by `ImageMagick` first where `by_magick`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ConvertCopy {
    pub entry: EntryRef,
    pub from: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_magick: bool,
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
    /// `ImageMagick`, as the plugin found it: no part of its data.
    #[serde(skip)]
    #[schemars(skip)]
    magick: Probe,
}

impl PartialEq for ConvertCopy {
    fn eq(&self, other: &Self) -> bool {
        let data = |step: &ConvertCopy| {
            (
                step.entry.clone(),
                step.from.clone(),
                step.by_magick,
                step.to,
                step.dest_dir.clone(),
                step.name.clone(),
                step.quality,
                step.leave_location_out,
            )
        };
        data(self) == data(other)
    }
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
        let mut job = Job {
            input: source.clone(),
            from: self.from.clone(),
            output: PathBuf::new(),
            to: self.to,
            quality: self.quality,
            leave_location_out: self.leave_location_out,
            upright: false,
        };
        // ImageMagick's picture is made in a folder of its own beside the
        // helper's, which reads it as it would the file.
        let read_first = if self.by_magick {
            let magick = found(&app, &self.magick).cloned().with_context(|| {
                words!(
                    convert_no_magick = "Install ImageMagick to convert { $name }",
                    name = Name::of(&self.entry.path),
                    note = "ImageMagick is a program's name, as written: it reads pictures Skwir does not."
                )
            })?;
            let folder = work_folder(&app).with_context(|| {
                words!(
                    convert_work_folder = "A folder to make the copy in",
                    note = "What could not be made, before why: a folder in Skwir's cache."
                )
            })?;
            Some((magick, folder))
        } else {
            None
        };
        let name = format!("copy.{}", self.to.extension());
        let (weak, token, at, gauge) = (
            app.weak(),
            cancel.clone(),
            work.path().to_owned(),
            ctx.gauge(),
        );
        let first = read_first
            .as_ref()
            .map(|(magick, folder)| (magick.clone(), folder.path().to_owned()));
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
            if let Some((magick, folder)) = first {
                let Some(read) = magick.converted(&job.input, &job.from, &folder, &token)? else {
                    return Err(op::Cancelled.into());
                };
                meter().went(0.5);
                job.input = read;
                "image/png".clone_into(&mut job.from);
                job.upright = true;
            }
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

    /// A raw file, which the database says is a TIFF, is `ImageMagick`'s
    /// alone; Netpbm's are read as their parent; a film is none.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_goes_to_the_engine_where_it_reads_it_else_to_imagemagick() {
        let listing = "   Format  Mode  Description
      CR2  r--   Canon Digital Camera Raw Image Format
      PSD* rw+   Adobe Photoshop bitmap
      PNG* rw-   Portable Network Graphics
";
        let magick = Magick::listing(PathBuf::from("/x/magick"), listing);
        let lineage = |names: &[&str]| -> Vec<Mime> {
            names.iter().map(|name| Mime((*name).to_owned())).collect()
        };
        let raw = lineage(&["image/x-canon-cr2", "image/x-dcraw", "image/tiff"]);
        let at = Path::new("/example/IMG_0001.CR2");
        assert_eq!(route(&raw, at, None), None, "never its TIFF preview");
        assert_eq!(
            route(&raw, at, Some(&magick)),
            Some(Route::Magick("image/x-canon-cr2".to_owned()))
        );
        let psd = lineage(&["image/vnd.adobe.photoshop"]);
        assert_eq!(
            route(&psd, Path::new("/example/poster.psd"), Some(&magick)),
            Some(Route::Magick("image/vnd.adobe.photoshop".to_owned()))
        );
        let pbm = lineage(&["image/x-portable-bitmap", "image/x-portable-anymap"]);
        assert_eq!(
            route(&pbm, Path::new("/example/a.pbm"), Some(&magick)),
            Some(Route::Engine("image/x-portable-anymap".to_owned()))
        );
        let png = lineage(&["image/png"]);
        assert_eq!(
            route(&png, Path::new("/example/a.png"), Some(&magick)),
            Some(Route::Engine("image/png".to_owned())),
            "the engine first"
        );
        let film = lineage(&["video/x-mjpeg", "image/jpeg"]);
        assert_eq!(
            route(&film, Path::new("/example/a.mjpg"), Some(&magick)),
            None
        );
    }

    #[test]
    fn a_raw_file_and_a_film_are_not_offered_by_the_engine_s_types_alone() {
        let when = |item: &MenuItem| item.when.clone().unwrap_or_default();
        let alone = items(&[]);
        assert_eq!(alone.len(), Format::ALL.len());
        assert!(
            alone
                .iter()
                .all(|item| when(item).ends_with(" !has:image/x-dcraw,video/*")),
            "{:?}",
            alone.iter().map(when).collect::<Vec<_>>()
        );
        assert!(!when(&alone[0]).contains("image/png"), "PNG's own left out");
        let widened = items(&["image/x-canon-cr2".to_owned()]);
        assert_eq!(widened.len(), alone.len(), "the same items, widened");
        assert!(widened.iter().all(|item| {
            when(item).contains(",image/x-canon-cr2 ") && !when(item).contains("x-dcraw")
        }));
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
