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
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use skwir_core::App;
use skwir_core::app::NotifyLevel;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::convert::{Family, Format, JPEG_QUALITY, Job, NOT_READS, READS};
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
use skwir_platform::convert_job::{self, Paged, Pager};
use skwir_platform::copy_work::keep;
use skwir_platform::magick::Magick;
use skwir_platform::media_job::{self, Ffmpeg};
use skwir_platform::mime::{self, Mime, Types};
use skwir_platform::pandoc::{self, Pandoc};
use skwir_platform::process::Metered;
use skwir_platform::shrink_job::Copy;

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
    tools: Tools,
}

impl Plugin for ConvertPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        words!(convert_plugin_title = "Convert To")
    }

    fn description(&self) -> skwir_core::words::Words {
        words!(
            convert_plugin_description = "Make a copy of a file in another format beside it: pictures, documents, books, sound and films",
            note = "What the Convert To plugin does, said in Settings › Plugins."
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
                    convert_setting_location = "Leave out where pictures and films were taken",
                    note = "A switch's title, on the Privacy page: a picture's, a film's or a sound's copy in another format (Convert To) keeps no location."
                ),
                words!(
                    convert_setting_location_description = "A copy in another format keeps its date and camera, without its location.",
                    note = "The description of the switch leaving a location out of converted pictures, films and sound."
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
        let (rebuilt, tools) = (self.held.app.clone(), self.held.tools.clone());
        app.ops.register_with(ID, KIND, move |data| {
            let step = ConvertCopy {
                app: rebuilt.clone(),
                tools: tools.clone(),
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
                    convert_to_description = "Make a copy of each file in the format `to` (png, jpeg, webp, tiff, bmp, pdf, avif, heic, jxl, docx, odt, xlsx, ods, pptx, odp, html, markdown, epub, azw3, mp3, opus, flac, wav, m4a, mp4, webm) beside it, or in `dest`, named with the format's ending, by what is installed: a picture by Skwir (and what ImageMagick reads) to a picture's format or a PDF, AVIF, HEIC and JPEG XL where ImageMagick or the system writes them; an office document by LibreOffice to a PDF or its family's formats; markup and a word processor's document by Pandoc to DOCX, ODT, HTML, Markdown or EPUB; a book by calibre to EPUB, AZW3, PDF or DOCX; sound and films by ffmpeg, a film to MP4 or WebM and either to a sound format; a PDF's or a DjVu's pages, by Poppler or DjVuLibre, to a folder of pictures, a page each. `quality` a lossy picture's (JPEG, AVIF, HEIC, JPEG XL), 1 to 100; `location` false leaves out where a picture, a film or a sound was taken (the setting says without). What the format cannot keep is said (plan)",
                    note = "Read by agents and in F1's list of actions: the words in backticks are the command's arguments, png to webm the values `to` takes, as written, and the formats' and programs' names as written."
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
                    convert_to_ask_description = "Make a copy of each file in another format beside it, as `convert.to` does, asking a JPEG's quality first"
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
        menus(app, &Found::default());
        widened(app, &self.held.tools);
    }

    fn on_disable(&self, _app: &App) {
        self.held.last.forget();
        // A step of a plan made before is refused from here on.
        self.held.app.release();
    }
}

/// One item a format in Convert To, offered where every selected file is
/// of a type that reaches it, other than its own: what the engine reads,
/// and `ImageMagick` (`found.pictures`), to a picture's format or a PDF;
/// an office document, where `LibreOffice` is (`found.office`), to a PDF
/// or its family's formats; markup, and a word processor's document,
/// where Pandoc reads it (`found.markup`), to DOCX, ODT, HTML or
/// Markdown, and to a PDF where `LibreOffice` is too. A camera's raw
/// file, which the database says is a TIFF, is not offered by the
/// engine's types alone (`NOT_READS`). Every format has its item, never
/// shown while nothing reaches it: the items change, never how many.
fn menus(app: &App, found: &Found) {
    app.registry.menus.replace_owner(ID, items(found));
}

/// What the programs found read, beside the engine.
#[derive(Clone, Debug, Default)]
struct Found {
    /// The pictures' types `ImageMagick` reads and the engine does not.
    pictures: Vec<String>,
    /// The office documents' types, each with its family where it has
    /// one, where `LibreOffice` is.
    office: Vec<(String, Option<Family>)>,
    /// The types Pandoc reads among those Convert To asks it.
    markup: Vec<String>,
    /// What draws a paged document's pages, where it is installed.
    pages: Vec<Pager>,
    /// The sound and film formats ffmpeg writes here.
    media: Vec<Format>,
    /// The pictures' formats `ImageMagick` writes here (AVIF, HEIC, JPEG
    /// XL), from the engine's PNG.
    written: Vec<Format>,
    /// Whether calibre converts books here.
    books: bool,
}

fn items(found: &Found) -> Vec<MenuItem> {
    let not_read = if found.pictures.is_empty() {
        format!(" !has:{},video/*", NOT_READS.join(","))
    } else {
        " !has:video/*".to_owned()
    };
    let office = !found.office.is_empty();
    (0..)
        .zip(Format::ALL)
        .map(|(index, to)| {
            let pictures = READS
                .iter()
                .copied()
                .chain(found.pictures.iter().map(String::as_str))
                .filter(|_| to.is_picture_target() || found.written.contains(&to));
            let documents = found
                .office
                .iter()
                .filter(|(_, family)| reaches(to, *family))
                .map(|(mime, _)| mime.as_str());
            let markup = found
                .markup
                .iter()
                .map(String::as_str)
                .filter(|_| to.is_text_target() || (to == Format::Pdf && office));
            let pages = found
                .pages
                .iter()
                .filter(|pager| pager.writes().contains(&to))
                .map(|pager| pager.reads());
            let books = convert_job::BOOKS
                .names()
                .iter()
                .copied()
                .filter(|_| found.books && to.is_book_target());
            // Sound from any sound or film, a film from a film, ffmpeg's.
            let media = found.media.contains(&to);
            let sound = ["audio/*"]
                .into_iter()
                .filter(|_| media && to.is_sound_target());
            let films = ["video/*"].into_iter().filter(|_| media);
            let mut seen = HashSet::new();
            let from: Vec<&str> = sound
                .chain(films)
                .chain(pictures)
                .chain(documents)
                .chain(markup)
                .chain(pages)
                .chain(books)
                .filter(|&mime| mime != to.mime() && seen.insert(mime))
                .collect();
            // A picture's format: raw files and films left out of the
            // types they descend from; sound's: what holds none, and its
            // own.
            let not_sound;
            let not_read = if is_picture(to) {
                not_read.as_str()
            } else if media {
                not_sound = format!(" !has:{}", not_sound_types(to).join(","));
                not_sound.as_str()
            } else {
                ""
            };
            MenuItem::new(
                "context",
                to.words(),
                if is_picture(to) { "image" } else { "document" },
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

/// Whether an office document of `family` (none: a drawing) converts to
/// `to` by `LibreOffice`.
fn reaches(to: Format, family: Option<Family>) -> bool {
    match family {
        Some(family) => to.reached_by(family),
        None => to == Format::Pdf,
    }
}

/// On a worker: the programs looked for, and Convert To offered for what
/// they read beside the engine, the same items widened (refused once the
/// plugin is off: `replace_owner`).
fn widened(app: &App, tools: &Tools) {
    let (weak, tools) = (app.weak(), tools.clone());
    app.scheduler.spawn(
        Priority::Background,
        "convert.tools",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let mut found = Found::default();
            let have = tools.found(&app);
            if let Some(magick) = have.magick {
                // A paged document's pages are its pager's, never its
                // first page alone.
                found.pictures = mime::known()
                    .into_iter()
                    .filter(|mime| magick.format(mime.as_str(), None).is_some())
                    .filter(|mime| {
                        let lineage = mime::lineage(mime);
                        paged(&lineage).is_none() && by_engine(&lineage).is_none()
                    })
                    .map(|mime| mime.0)
                    .collect();
            }
            found.pages = have.pagers.iter().map(|(pager, _)| *pager).collect();
            found.written = Format::ALL
                .into_iter()
                .filter(|&to| writes(have, to))
                .collect();
            found.books = have.calibre.is_some();
            if let Some(ffmpeg) = have.ffmpeg {
                found.media = Format::ALL
                    .into_iter()
                    .filter(|&to| ffmpeg.writes(to))
                    .collect();
            }
            if have.office.is_some() {
                found.office = skwir_platform::preview::office_types()
                    .iter()
                    .map(|&mime| (mime.to_owned(), family_of(&Mime(mime.to_owned()))))
                    .collect();
            }
            if let Some(pandoc) = have.pandoc {
                found.markup = pandoc::readers()
                    .filter(|(_, reader)| pandoc.reads(reader))
                    .map(|(mime, _)| mime.to_owned())
                    .collect();
            }
            if !(found.pictures.is_empty()
                && found.office.is_empty()
                && found.markup.is_empty()
                && found.pages.is_empty()
                && found.media.is_empty()
                && found.written.is_empty()
                && !found.books)
            {
                menus(&app, &found);
            }
        },
    );
}

/// An office document's family, as the database's kinds say (a drawing
/// has none).
fn family_of(mime: &Mime) -> Option<Family> {
    let kinds = mime::kinds(mime);
    if kinds.contains(&mime::Kind::Spreadsheet) {
        Some(Family::Sheets)
    } else if kinds.contains(&mime::Kind::Presentation) {
        Some(Family::Slides)
    } else if kinds.contains(&mime::Kind::Document) {
        Some(Family::Text)
    } else {
        None
    }
}

/// The programs that convert beside the engine, each looked for once and
/// shared by the plugin's commands and steps.
#[derive(Clone, Debug, Default)]
struct Tools {
    magick: Arc<OnceLock<Option<Magick>>>,
    office: Arc<OnceLock<Option<PathBuf>>>,
    pandoc: Arc<OnceLock<Option<Pandoc>>>,
    pagers: Arc<OnceLock<Vec<(Pager, PathBuf)>>>,
    ffmpeg: Arc<OnceLock<Option<Ffmpeg>>>,
    calibre: Arc<OnceLock<Option<PathBuf>>>,
    isolates: Arc<OnceLock<bool>>,
}

/// The programs as far as they are known.
#[derive(Clone, Copy, Debug, Default)]
struct Have<'a> {
    magick: Option<&'a Magick>,
    office: Option<&'a Path>,
    pandoc: Option<&'a Pandoc>,
    pagers: &'a [(Pager, PathBuf)],
    ffmpeg: Option<&'a Ffmpeg>,
    calibre: Option<&'a Path>,
    /// Whether a program can run isolated here (`sandbox::available`):
    /// `ImageMagick`, `LibreOffice`, Pandoc and calibre run only so.
    /// Taken to, while not known.
    cannot_isolate: bool,
}

impl Tools {
    /// Each looked for, the first time: a worker's. `ImageMagick`'s answer
    /// is kept in the plugin's cache by the programs' paths and times;
    /// `LibreOffice` is where the converters' sandbox is.
    fn found(&self, app: &App) -> Have<'_> {
        Have {
            magick: self
                .magick
                .get_or_init(|| Magick::find_kept(Some(&app.cache.namespace(ID))))
                .as_ref(),
            office: self
                .office
                .get_or_init(skwir_platform::preview::office)
                .as_deref(),
            pandoc: self.pandoc.get_or_init(Pandoc::find).as_ref(),
            pagers: self.pagers.get_or_init(|| {
                Pager::ALL
                    .into_iter()
                    .filter_map(|pager| Some((pager, pager.find()?)))
                    .collect()
            }),
            ffmpeg: self.ffmpeg.get_or_init(Ffmpeg::find).as_ref(),
            calibre: self.calibre.get_or_init(convert_job::calibre).as_deref(),
            cannot_isolate: !*self
                .isolates
                .get_or_init(skwir_platform::sandbox::available),
        }
    }

    /// What is known of them without waiting: the window's thread never
    /// looks for them.
    fn known(&self, app: &App) -> Have<'_> {
        if skwir_core::scheduler::on_window_thread() {
            Have {
                magick: self.magick.get().and_then(Option::as_ref),
                office: self.office.get().and_then(Option::as_deref),
                pandoc: self.pandoc.get().and_then(Option::as_ref),
                pagers: self.pagers.get().map_or(&[], Vec::as_slice),
                ffmpeg: self.ffmpeg.get().and_then(Option::as_ref),
                calibre: self.calibre.get().and_then(Option::as_deref),
                cannot_isolate: self.isolates.get().is_some_and(|isolates| !isolates),
            }
        } else {
            self.found(app)
        }
    }
}

/// How a file is converted to a format.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    /// By the engine, read as this type of those it reads.
    Engine(String),
    /// Read by `ImageMagick` first, as the file's own type says.
    Magick(String),
    /// By `LibreOffice`.
    Office,
    /// By Pandoc, read by this reader.
    Pandoc(&'static str),
    /// By Pandoc into an ODT, then by `LibreOffice` into a PDF.
    PandocThenOffice(&'static str),
    /// Its pages drawn by a pager.
    Pages(Pager),
    /// Sound or a film, by ffmpeg.
    Media,
    /// A book, by calibre.
    Calibre,
}

/// Whether a file of type `lineage` is a book calibre reads.
fn is_book(lineage: &[Mime]) -> bool {
    lineage
        .iter()
        .any(|mime| convert_job::BOOKS.contains(mime.as_str()))
}

/// What a menu of what sound becomes leaves out: what holds no sound of
/// its own (a playlist, MIDI's notes), and the format's own type.
fn not_sound_types(to: Format) -> Vec<&'static str> {
    skwir_platform::preview::playlist_types()
        .chain(["audio/midi", to.mime()])
        .collect()
}

/// The pager of a document of type `lineage`, a PDF or a `DjVu`, installed
/// or not.
fn paged(lineage: &[Mime]) -> Option<Pager> {
    lineage
        .iter()
        .find_map(|mime| Pager::reading(mime.as_str()))
}

/// The type Skwir's engine reads a picture of type `lineage` as: its own,
/// or one it descends from, unless it descends from one it does not read
/// (a raw file).
fn by_engine(lineage: &[Mime]) -> Option<&Mime> {
    let not_read = lineage.iter().any(|m| NOT_READS.contains(&m.as_str()));
    lineage
        .iter()
        .find(|m| !not_read && CONVERTS.contains(m.as_str()))
}

/// How a file of type `lineage` (its own type first, then those it
/// descends from) is converted to `to` with what is here: an office
/// document by `LibreOffice` where it reaches the format; markup, or a
/// word processor's document, by Pandoc where it reads it; a picture by
/// the engine where it is, or descends from, a type the engine reads and
/// from none it does not (a raw file), else by `ImageMagick` where it
/// reads it; none otherwise.
fn route(lineage: &[Mime], path: &Path, to: Format, have: Have) -> Option<Route> {
    let own = lineage.first()?;
    // A paged document is its pager's alone: never its first page as a
    // picture of ImageMagick's.
    if let Some(pager) = paged(lineage) {
        let here = have.pagers.iter().any(|(each, _)| *each == pager);
        return (here && pager.writes().contains(&to)).then_some(Route::Pages(pager));
    }
    if matches!(own.top_level(), "audio" | "video") {
        let sound = lineage.iter().all(|mime| {
            not_sound_types(to)
                .iter()
                .all(|not| mime::unalias(&Mime((*not).to_owned())) != mime::unalias(mime))
        });
        let reaches = to.is_sound_target() || (to.is_film_target() && own.top_level() == "video");
        let writes = have.ffmpeg.is_some_and(|ffmpeg| ffmpeg.writes(to));
        return (sound && reaches && writes).then_some(Route::Media);
    }
    let office_document = skwir_platform::preview::is_office(path, Some(own.as_str()));
    if office_document && have.office.is_some() && reaches(to, family_of(own)) {
        return Some(Route::Office);
    }
    if is_book(lineage) && have.calibre.is_some() && to.is_book_target() {
        return Some(Route::Calibre);
    }
    let reader = lineage
        .iter()
        .find_map(|mime| pandoc::reader_of(mime.as_str()))
        .filter(|reader| have.pandoc.is_some_and(|pandoc| pandoc.reads(reader)));
    if let Some(reader) = reader {
        if to.is_text_target() {
            return Some(Route::Pandoc(reader));
        }
        if to == Format::Pdf && have.office.is_some() && !office_document {
            return Some(Route::PandocThenOffice(reader));
        }
    }
    if own.top_level() != "image" || !(to.is_picture_target() || writes(have, to)) {
        return None;
    }
    if let Some(read) = by_engine(lineage) {
        return Some(Route::Engine(read.as_str().to_owned()));
    }
    have.magick
        .and_then(|magick| magick.format(own.as_str(), Some(path)))
        .map(|_| Route::Magick(own.as_str().to_owned()))
}

/// Why a file nothing here converts to any format is not converted: the
/// program it would take, where one would, else that Skwir does not.
fn not_converted(lineage: &[Mime], path: &Path, have: Have) -> skwir_core::words::Words {
    let Some(own) = lineage.first() else {
        return none_converts(path);
    };
    if let Some(pager) = paged(lineage)
        && !have.pagers.iter().any(|(each, _)| *each == pager)
    {
        return no_program(
            path,
            match pager {
                Pager::Poppler => "Poppler",
                Pager::DjVuLibre => "DjVuLibre",
            },
        );
    }
    if have.office.is_none() && skwir_platform::preview::is_office(path, Some(own.as_str())) {
        return needs(path, "LibreOffice", have);
    }
    if have.pandoc.is_none()
        && lineage
            .iter()
            .any(|mime| pandoc::reader_of(mime.as_str()).is_some())
    {
        return needs(path, "Pandoc", have);
    }
    if have.calibre.is_none() && is_book(lineage) {
        return needs(path, "calibre", have);
    }
    if have.ffmpeg.is_none() && matches!(own.top_level(), "audio" | "video") {
        return no_program(path, "ffmpeg");
    }
    if have.magick.is_none() && own.top_level() == "image" {
        return needs(path, "ImageMagick", have);
    }
    none_converts(path)
}

fn none_converts(path: &Path) -> skwir_core::words::Words {
    words!(
        convert_not_converted = "Skwir does not convert { $name }",
        name = Name::of(path),
        note = "Skwir is the program's name. Said of a file no program here converts."
    )
}

/// Why a file is not converted here by `program`, which runs only
/// isolated: that it cannot be where nothing here isolates it (installing
/// it would change nothing), else to install it.
fn needs(path: &Path, program: &str, have: Have) -> skwir_core::words::Words {
    if have.cannot_isolate {
        skwir_platform::sandbox::needed_words()
    } else {
        no_program(path, program)
    }
}

/// Why a file is not converted here: the program that would.
fn no_program(path: &Path, program: &str) -> skwir_core::words::Words {
    words!(
        convert_install_program = "Install { $program } to convert { $name }",
        program = skwir_core::words::Words::as_written(program.to_owned()),
        name = Name::of(path),
        note = "program: a program's name, as written (LibreOffice, Pandoc, ImageMagick)."
    )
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
        let files = typed(app, &args, &held.tools)?;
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
/// converted; one nothing here converts to the format, or already of it,
/// is refused, named.
fn typed(app: &App, args: &ConvertArgs, tools: &Tools) -> anyhow::Result<Vec<(EntryRef, Route)>> {
    let have = tools.known(app);
    let typed = app.targets_typed(args.pane, args.entries.clone())?;
    anyhow::ensure!(
        !typed.is_empty(),
        words!(convert_nothing = "Nothing to convert")
    );
    let mimes = mime::of_all(typed.iter().map(|(_, typed)| typed));
    let own = mime::unalias(&Mime(args.to.mime().to_owned()));
    typed
        .into_iter()
        .zip(mimes)
        .map(|((entry, typed), mime)| {
            // A file alone: a folder, a pipe or a package is none.
            let lineage = mime
                .filter(|_| typed.file().is_some())
                .map(|mime| mime::lineage(&mime))
                .unwrap_or_default();
            // Its own type, not what it descends from: a camera's raw file
            // is a TIFF to the database, and is made one; a DOCM a DOCX.
            anyhow::ensure!(
                lineage.first() != Some(&own),
                words!(
                    convert_already = "{ $name } is already a { $format } file",
                    name = Name::of(&entry.path),
                    format = args.to.words(),
                    note = "format: a format's name, as written (PNG, JPEG)."
                )
            );
            if let Some(route) = route(&lineage, &entry.path, args.to, have) {
                return Ok((entry, route));
            }
            let elsewhere = Format::ALL
                .into_iter()
                .any(|to| to != args.to && route(&lineage, &entry.path, to, have).is_some());
            if elsewhere {
                anyhow::bail!(words!(
                    convert_not_to = "{ $name } cannot be converted to { $format }",
                    name = Name::of(&entry.path),
                    format = args.to.words(),
                    note = "format: a format's name, as written (PNG, DOCX)."
                ));
            }
            anyhow::bail!(not_converted(&lineage, &entry.path, have))
        })
        .collect()
}

/// The plan of `args`: a step a file, each copy beside its file (in
/// `dest` when named), each reaching the app as `held` holds it.
fn plan_of(app: &App, args: &ConvertArgs, held: &Held) -> anyhow::Result<Plan> {
    let files = typed(app, args, &held.tools)?;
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
        let (from, via) = match route {
            Route::Engine(from) => (from, Via::Engine),
            Route::Magick(from) => (from, Via::Magick),
            Route::Office => (String::new(), Via::Office),
            Route::Pandoc(reader) => (reader.to_owned(), Via::Pandoc),
            Route::PandocThenOffice(reader) => (reader.to_owned(), Via::PandocThenOffice),
            Route::Pages(pager) => (pager.reads().to_owned(), Via::Pages),
            Route::Media => (String::new(), Via::Media),
            Route::Calibre => (String::new(), Via::Calibre),
        };
        let name = copy_name(&entry.path, args.to, via);
        plan.push(ConvertCopy {
            entry,
            from,
            via,
            to: args.to,
            dest_dir,
            name,
            quality,
            leave_location_out,
            app: held.app.clone(),
            tools: held.tools.clone(),
        });
    }
    Ok(plan)
}

/// What the copy of `path` in `to` is named: its name with the format's
/// ending in place of its own.
/// The copy's name: the file's, with the format's ending; a folder of
/// pages is named as the file without its ending.
fn copy_name(path: &Path, to: Format, via: Via) -> OsString {
    let mut name = path.file_stem().unwrap_or(path.as_os_str()).to_owned();
    if !holds_pages(via, to) {
        name.push(".");
        name.push(to.extension());
    }
    name
}

/// Whether a picture's format the engine does not write is written here
/// from its PNG: by `ImageMagick` where its build writes it, else by the
/// system (a Mac's HEIC).
fn writes(have: Have, to: Format) -> bool {
    to.magick_name()
        .is_some_and(|name| have.magick.is_some_and(|magick| magick.writes(name)))
        || convert_job::system_writes(to)
}

/// Whether `to` is a picture's format: the engine's, or `ImageMagick`'s
/// from it.
fn is_picture(to: Format) -> bool {
    to.is_picture_target() || to.magick_name().is_some()
}

/// Whether a copy is a folder of pictures, a page each.
fn holds_pages(via: Via, to: Format) -> bool {
    via == Via::Pages && to.is_picture_target() && to != Format::Pdf
}

/// A name as shown: its last part, as it reads.
fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// A copy of `entry`, of type `from`, made in `to` in `dest_dir` as
/// `name`, by what `via` says.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ConvertCopy {
    pub entry: EntryRef,
    pub from: String,
    #[serde(default)]
    pub via: Via,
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
    /// The programs, as the plugin found them: no part of its data.
    #[serde(skip)]
    #[schemars(skip)]
    tools: Tools,
}

/// What makes a copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    /// Skwir's engine.
    #[default]
    Engine,
    /// `ImageMagick` reads it first, the engine converts what it wrote.
    Magick,
    /// `LibreOffice`.
    Office,
    /// Pandoc, `from` naming its reader.
    Pandoc,
    /// Pandoc into an ODT, `LibreOffice` from it into a PDF.
    PandocThenOffice,
    /// A pager, `from` naming the type it reads: a folder of pictures, a
    /// page each, or one PDF.
    Pages,
    /// ffmpeg.
    Media,
    /// calibre.
    Calibre,
}

impl PartialEq for ConvertCopy {
    fn eq(&self, other: &Self) -> bool {
        let data = |step: &ConvertCopy| {
            (
                step.entry.clone(),
                step.from.clone(),
                step.via,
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
            directory: holds_pages(self.via, self.to),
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
            folder: holds_pages(self.via, self.to),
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
        // Made in a staging folder, in the lane of what it reads: in Skwir's
        // cache, only the copy going where it is kept, staged there and put
        // in place; or, for a confidential volume's file, where the copy
        // goes, so that nothing of it is in the clear off its volume
        // (ADR-172, 5). Each program has a folder of its own there.
        let no_folder = || {
            words!(
                convert_work_folder = "A folder to make the copy in",
                note = "What could not be made, before why: a folder in Skwir's cache, or beside the copy for a file of an encrypted drive."
            )
        };
        let made_in = skwir_platform::copy_work::folder(
            app.cache.keeper(),
            &app.cache.namespace(ID).folder("work"),
            &source,
            &self.dest_dir,
        )
        .with_context(no_folder)?;
        let making = ctx.stage(&made_in).with_context(no_folder)?;
        let own_folder = |name: &str| {
            let folder = making.path().join(name);
            std::fs::create_dir(&folder)
                .with_context(no_folder)
                .map(|()| folder)
        };
        let at = own_folder("copy")?;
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
        // helper's, which reads it as it would the file; LibreOffice makes
        // the copy itself.
        let first = match self.via {
            Via::Engine => First::Engine,
            Via::Magick => {
                let magick = self
                    .tools
                    .found(&app)
                    .magick
                    .cloned()
                    .with_context(|| no_program(&self.entry.path, "ImageMagick"))?;
                First::Magick(magick, own_folder("read")?)
            }
            Via::Office => First::Office(office(&self.tools, &app, &self.entry.path)?),
            Via::Calibre => First::Calibre(
                self.tools
                    .found(&app)
                    .calibre
                    .map(Path::to_owned)
                    .with_context(|| no_program(&self.entry.path, "calibre"))?,
            ),
            Via::Media => First::Media(
                self.tools
                    .found(&app)
                    .ffmpeg
                    .cloned()
                    .with_context(|| no_program(&self.entry.path, "ffmpeg"))?,
            ),
            Via::Pages => {
                let pager =
                    Pager::reading(&self.from).with_context(|| none_converts(&self.entry.path))?;
                let program = self
                    .tools
                    .found(&app)
                    .pagers
                    .iter()
                    .find(|(each, _)| *each == pager)
                    .map(|(_, program)| program.clone())
                    .with_context(|| {
                        not_converted(
                            &[Mime(self.from.clone())],
                            &self.entry.path,
                            Have::default(),
                        )
                    })?;
                First::Pages(pager, program)
            }
            Via::Pandoc => First::Pandoc(pandoc(&self.tools, &app, &self.entry.path)?),
            Via::PandocThenOffice => First::PandocThenOffice(
                pandoc(&self.tools, &app, &self.entry.path)?,
                office(&self.tools, &app, &self.entry.path)?,
                own_folder("read")?,
            ),
        };
        // A format ImageMagick writes is written from the engine's PNG, in
        // a folder of its own.
        let writer = match self.to.magick_name() {
            Some(format) => {
                let magick = self
                    .tools
                    .found(&app)
                    .magick
                    .filter(|magick| magick.writes(format))
                    .cloned();
                anyhow::ensure!(
                    magick.is_some() || convert_job::system_writes(self.to),
                    no_program(&self.entry.path, "ImageMagick")
                );
                Some((magick, format, own_folder("written")?))
            }
            None => None,
        };
        if writer.is_some() {
            job.to = Format::Png;
        }
        let name = format!("copy.{}", job.to.extension());
        let (weak, token, gauge) = (app.weak(), cancel.clone(), ctx.gauge());
        let (job_quality, to) = (job.quality, self.to);
        // The folder goes with the work, and comes back with the copy:
        // given up on, it is removed once the program writing there ended,
        // which this step waits for no longer.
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
            let made = match &first {
                First::Office(office) => skwir_platform::convert_job::by_office(
                    office,
                    &job.input,
                    job.to.extension(),
                    &at,
                    &token,
                )
                .map(|copy| (Paged::One(copy), skwir_core::convert::Made::default())),
                First::Pages(pager, program) => skwir_platform::convert_job::by_pages(
                    *pager,
                    program,
                    &job.input,
                    job.to,
                    job.quality,
                    &at,
                    &token,
                )
                .map(|paged| (paged, skwir_core::convert::Made::default())),
                First::Magick(magick, folder) => {
                    let Some(read) = magick.converted(&job.input, &job.from, folder, &token)?
                    else {
                        return Err(op::Cancelled.into());
                    };
                    meter().went(0.5);
                    job.input = read;
                    "image/png".clone_into(&mut job.from);
                    job.upright = true;
                    skwir_platform::convert_job::made(job, &at, &name, &token, &follow)
                        .map(|(copy, made)| (Paged::One(copy), made))
                }
                First::Pandoc(pandoc) => skwir_platform::convert_job::by_pandoc(
                    pandoc, &job.input, &job.from, job.to, &at, &token,
                )
                .map(|copy| (Paged::One(copy), skwir_core::convert::Made::default())),
                First::PandocThenOffice(pandoc, office, folder) => {
                    // The ODT Pandoc writes, then LibreOffice's PDF of it.
                    let odt = skwir_platform::convert_job::by_pandoc(
                        pandoc,
                        &job.input,
                        &job.from,
                        Format::Odt,
                        folder,
                        &token,
                    )?;
                    meter().went(0.5);
                    skwir_platform::convert_job::by_office(office, &odt.path, "pdf", &at, &token)
                        .map(|copy| (Paged::One(copy), skwir_core::convert::Made::default()))
                }
                First::Calibre(calibre) => {
                    convert_job::by_calibre(calibre, &job.input, job.to, &at, &token)
                        .map(|copy| (Paged::One(copy), skwir_core::convert::Made::default()))
                }
                First::Media(ffmpeg) => {
                    let streams = media_job::probe(ffmpeg, &job.input, &at, &token)?;
                    media_job::by_ffmpeg(ffmpeg, &job, &streams, &at, &token, &follow).map(
                        |(copy, losses)| {
                            (
                                Paged::One(copy),
                                skwir_core::convert::Made { bytes: 0, losses },
                            )
                        },
                    )
                }
                First::Engine => {
                    skwir_platform::convert_job::made(job, &at, &name, &token, &follow)
                        .map(|(copy, made)| (Paged::One(copy), made))
                }
            };
            let made = match (made, &writer) {
                (Ok((Paged::One(png), made)), Some((magick, format, folder))) => {
                    meter().went(0.8);
                    let Some(magick) = magick else {
                        let copy =
                            convert_job::by_system(&png.path, to, job_quality, folder, &token)?;
                        meter().went(1.0);
                        return Ok((making, Paged::One(copy), made));
                    };
                    let Some(written) =
                        magick.written(&png.path, format, job_quality, folder, &token)?
                    else {
                        return Err(op::Cancelled.into());
                    };
                    let file = skwir_core::fs::file::open_regular_unfollowed(&written)?;
                    let size = file.metadata()?.len();
                    Ok((
                        Paged::One(Copy {
                            path: written,
                            file,
                            size,
                        }),
                        made,
                    ))
                }
                (made, _) => made,
            };
            meter().went(1.0);
            made.map(|(output, made)| (making, output, made))
        });
        if cancel.is_cancelled() && made.is_err() {
            return Err(op::Cancelled.into());
        }
        let (making, output, made) = made?;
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
        let beside = (made_in != self.dest_dir)
            .then(|| ctx.stage(&self.dest_dir))
            .transpose()?;
        let staging = beside.as_ref().unwrap_or(&making);
        let staged = staging.path().join("made");
        let kept = match output {
            Paged::One(copy) => keep(copy, staging.path(), &staged),
            Paged::Pages(pages) => pages_into(&pages, staging.path(), &staged, &self.name, self.to),
        };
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
        for staging in beside.into_iter().chain([making]) {
            if let Err(e) = staging.remove() {
                tracing::warn!("a staging folder stays: {e}");
            }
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

/// `LibreOffice`, as a step needs it.
fn office(tools: &Tools, app: &App, path: &Path) -> anyhow::Result<PathBuf> {
    tools
        .found(app)
        .office
        .map(Path::to_owned)
        .with_context(|| no_program(path, "LibreOffice"))
}

/// Pandoc, as a step needs it.
fn pandoc(tools: &Tools, app: &App, path: &Path) -> anyhow::Result<Pandoc> {
    tools
        .found(app)
        .pandoc
        .cloned()
        .with_context(|| no_program(path, "Pandoc"))
}

/// What reads the file before, or instead of, the engine.
enum First {
    Engine,
    /// `ImageMagick`, writing in a folder of its own.
    Magick(Magick, PathBuf),
    /// `LibreOffice`, which makes the copy.
    Office(PathBuf),
    /// Pandoc, which makes the copy.
    Pandoc(Pandoc),
    /// Pandoc, writing an ODT in a folder of its own, then `LibreOffice`.
    PandocThenOffice(Pandoc, PathBuf, PathBuf),
    /// A pager, by its program.
    Pages(Pager, PathBuf),
    /// ffmpeg, which makes the copy.
    Media(Ffmpeg),
    /// calibre's `ebook-convert`, which makes the copy.
    Calibre(PathBuf),
}

/// The pages a pager drew, in order, put in a new folder `to` of the
/// staging folder `staging`, each named as the folder with its page's
/// number, as wide as the last's (`report 01.png`), and the format's
/// ending. Each read as the file it is, never through a link.
fn pages_into(
    pages: &[PathBuf],
    staging: &Path,
    to: &Path,
    name: &OsStr,
    format: Format,
) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    let width = pages.len().to_string().len();
    for (number, page) in (1..).zip(pages) {
        let file = skwir_core::fs::file::open_regular_unfollowed(page)?;
        let size = file.metadata()?.len();
        let mut each = name.to_owned();
        each.push(format!(" {number:0width$}.{}", format.extension()));
        let page = Copy {
            path: page.clone(),
            file,
            size,
        };
        keep(page, staging, &to.join(each))?;
    }
    Ok(())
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
            copy_name(Path::new("/example/photo.webp"), Format::Png, Via::Engine),
            "photo.png"
        );
        assert_eq!(
            copy_name(
                Path::new("/example/IMG 0001.HEIC.png"),
                Format::Jpeg,
                Via::Engine
            ),
            "IMG 0001.HEIC.jpg"
        );
        assert_eq!(
            copy_name(Path::new("/example/scan"), Format::Pdf, Via::Engine),
            "scan.pdf"
        );
        assert!(
            op::valid_file_name(&copy_name(
                Path::new("/example/l'été.gif"),
                Format::Webp,
                Via::Engine
            ))
            .is_ok()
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
        let with = Have {
            magick: Some(&magick),
            ..Have::default()
        };
        let png = Format::Png;
        let raw = lineage(&["image/x-canon-cr2", "image/x-dcraw", "image/tiff"]);
        let at = Path::new("/example/IMG_0001.CR2");
        assert_eq!(
            route(&raw, at, png, Have::default()),
            None,
            "never its TIFF preview"
        );
        assert_eq!(
            route(&raw, at, png, with),
            Some(Route::Magick("image/x-canon-cr2".to_owned()))
        );
        assert_eq!(route(&raw, at, Format::Docx, with), None);
        let psd = lineage(&["image/vnd.adobe.photoshop"]);
        assert_eq!(
            route(&psd, Path::new("/example/poster.psd"), Format::Jpeg, with),
            Some(Route::Magick("image/vnd.adobe.photoshop".to_owned()))
        );
        let pbm = lineage(&["image/x-portable-bitmap", "image/x-portable-anymap"]);
        assert_eq!(
            route(&pbm, Path::new("/example/a.pbm"), png, with),
            Some(Route::Engine("image/x-portable-anymap".to_owned()))
        );
        let gif = lineage(&["image/gif"]);
        assert_eq!(
            route(&gif, Path::new("/example/a.gif"), png, with),
            Some(Route::Engine("image/gif".to_owned())),
            "the engine first"
        );
        let film = lineage(&["video/x-mjpeg", "image/jpeg"]);
        assert_eq!(route(&film, Path::new("/example/a.mjpg"), png, with), None);
    }

    /// A PDF's and a `DjVu`'s pages are their pager's, to the formats it
    /// writes, and never `ImageMagick`'s first page; without the pager, the
    /// program to install is said.
    #[test]
    fn a_paged_document_goes_to_its_pager_alone() {
        let listing = "   Format  Mode  Description
     DJVU  r--   Deja vu format
";
        let magick = Magick::listing(PathBuf::from("/x/magick"), listing);
        let pagers = [
            (Pager::Poppler, PathBuf::from("/x/pdftoppm")),
            (Pager::DjVuLibre, PathBuf::from("/x/ddjvu")),
        ];
        let have = Have {
            magick: Some(&magick),
            pagers: &pagers,
            ..Have::default()
        };
        let pdf = vec![Mime("application/pdf".to_owned())];
        let at = Path::new("/example/report.pdf");
        assert_eq!(
            route(&pdf, at, Format::Png, have),
            Some(Route::Pages(Pager::Poppler))
        );
        assert_eq!(
            route(&pdf, at, Format::Jpeg, have),
            Some(Route::Pages(Pager::Poppler))
        );
        assert_eq!(route(&pdf, at, Format::Docx, have), None);
        let djvu = vec![Mime("image/vnd.djvu".to_owned())];
        let scan = Path::new("/example/scan.djvu");
        assert_eq!(
            route(&djvu, scan, Format::Pdf, have),
            Some(Route::Pages(Pager::DjVuLibre))
        );
        assert_eq!(
            route(&djvu, scan, Format::Png, have),
            None,
            "never ImageMagick's"
        );
        let without = Have {
            magick: Some(&magick),
            ..Have::default()
        };
        assert_eq!(route(&djvu, scan, Format::Tiff, without), None);
        assert_eq!(
            not_converted(&djvu, scan, without).to_string(),
            "Install DjVuLibre to convert “scan.djvu”"
        );
        assert_eq!(
            not_converted(&pdf, at, without).to_string(),
            "Install Poppler to convert “report.pdf”"
        );
        assert_eq!(
            copy_name(at, Format::Png, Via::Pages),
            OsString::from("report")
        );
        assert_eq!(
            copy_name(scan, Format::Pdf, Via::Pages),
            OsString::from("scan.pdf")
        );
        let found = Found {
            pages: vec![Pager::Poppler, Pager::DjVuLibre],
            ..Found::default()
        };
        let when: Vec<(Format, String)> = Format::ALL
            .into_iter()
            .zip(items(&found))
            .map(|(to, item)| (to, item.when.unwrap_or_default()))
            .collect();
        let lists = |to: Format, mime: &str| {
            when.iter().any(|(each, when)| {
                *each == to
                    && when
                        .split([' ', ','])
                        .any(|w| w.trim_start_matches("kind:") == mime)
            })
        };
        assert!(lists(Format::Png, "application/pdf") && lists(Format::Tiff, "image/vnd.djvu"));
        assert!(lists(Format::Pdf, "image/vnd.djvu") && !lists(Format::Pdf, "application/pdf"));
        assert!(!lists(Format::Webp, "application/pdf") && !lists(Format::Png, "image/vnd.djvu"));
    }

    /// Sound becomes sound, a film a film or sound, by ffmpeg; a playlist
    /// is none, and without ffmpeg it is named.
    #[cfg(target_os = "linux")]
    #[test]
    fn sound_and_films_go_to_ffmpeg() {
        let Some(ffmpeg) = Ffmpeg::find() else {
            eprintln!("skipped: no ffmpeg here");
            return;
        };
        let have = Have {
            ffmpeg: Some(&ffmpeg),
            ..Have::default()
        };
        let lineage = |name: &str| mime::lineage(&Mime(name.to_owned()));
        let song = lineage("audio/flac");
        let at = Path::new("/example/song.flac");
        assert_eq!(route(&song, at, Format::Mp3, have), Some(Route::Media));
        assert_eq!(
            route(&song, at, Format::Mp4, have),
            None,
            "no film of sound"
        );
        let film = lineage("video/x-matroska");
        let clip = Path::new("/example/clip.mkv");
        assert_eq!(route(&film, clip, Format::Webm, have), Some(Route::Media));
        assert_eq!(route(&film, clip, Format::Opus, have), Some(Route::Media));
        assert_eq!(route(&film, clip, Format::Png, have), None);
        let list = lineage("audio/x-mpegurl");
        assert_eq!(
            route(&list, Path::new("/example/a.m3u"), Format::Mp3, have),
            None
        );
        assert_eq!(
            not_converted(&song, at, Have::default()).to_string(),
            "Install ffmpeg to convert “song.flac”"
        );
        let found = Found {
            media: Format::ALL
                .into_iter()
                .filter(|to| to.is_sound_target() || to.is_film_target())
                .collect(),
            ..Found::default()
        };
        let items = items(&found);
        let when = |to: Format| {
            items[Format::ALL.iter().position(|&f| f == to).unwrap()]
                .when
                .clone()
                .unwrap_or_default()
        };
        assert!(when(Format::Mp3).contains("kind:audio/*,video/* !has:audio/x-mpegurl"));
        assert!(
            when(Format::Mp3).ends_with(",audio/midi,audio/mpeg"),
            "{}",
            when(Format::Mp3)
        );
        assert!(when(Format::Webm).contains("kind:video/* "));
        assert!(!when(Format::Png).contains("audio/*"));
    }

    /// What `ImageMagick` reads and the engine does not goes to it, though
    /// Skwir shows it itself: the engine converts no HEIC, no AVIF, no JPEG
    /// XL, whatever draws them. What it does not read is not converted.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_picture_skwir_shows_and_does_not_convert_goes_to_imagemagick() {
        let listing = "     AVIF  rw+   AV1\n     HEIC  rw+   HEIF\n      JXL* rw+   JPEG XL\n      EXR  rw-   EXR\n      PNG* rw-   PNG\n";
        let magick = Magick::listing(PathBuf::from("/x/magick"), listing);
        let with = Have {
            magick: Some(&magick),
            ..Have::default()
        };
        for (mime, name) in [
            ("image/heif", "IMG 0001.HEIC"),
            ("image/avif", "sky l'été.avif"),
            ("image/jxl", "sky.jxl"),
            ("image/x-exr", "light.exr"),
        ] {
            let lineage = mime::lineage(&Mime(mime.to_owned()));
            let at = Path::new("/example").join(name);
            for to in [Format::Jpeg, Format::Png, Format::Pdf] {
                assert_eq!(
                    route(&lineage, &at, to, with),
                    Some(Route::Magick(mime.to_owned())),
                    "{mime} to {to:?}"
                );
            }
            assert!(by_engine(&lineage).is_none(), "{mime}");
        }
        let png = mime::lineage(&Mime("image/png".to_owned()));
        assert_eq!(
            route(&png, Path::new("/example/a.png"), Format::Jpeg, with),
            Some(Route::Engine("image/png".to_owned()))
        );
        let xcf = mime::lineage(&Mime("image/x-xcf".to_owned()));
        assert_eq!(
            route(&xcf, Path::new("/example/a.xcf"), Format::Png, with),
            None
        );
    }

    /// A book goes to calibre where it is; `FictionBook`, which Pandoc reads
    /// too, to Pandoc where calibre is not; markup to an EPUB by Pandoc.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_book_goes_to_calibre_and_markup_to_pandoc() {
        let calibre = Path::new("/x/ebook-convert");
        let with = Have {
            calibre: Some(calibre),
            ..Have::default()
        };
        let lineage = |name: &str| mime::lineage(&Mime(name.to_owned()));
        let epub = lineage("application/epub+zip");
        let at = Path::new("/example/novel.epub");
        assert_eq!(route(&epub, at, Format::Azw3, with), Some(Route::Calibre));
        assert_eq!(route(&epub, at, Format::Pdf, with), Some(Route::Calibre));
        assert_eq!(route(&epub, at, Format::Png, with), None);
        assert_eq!(
            not_converted(&epub, at, Have::default()).to_string(),
            "Install calibre to convert “novel.epub”"
        );
        let found = Found {
            books: true,
            ..Found::default()
        };
        let items = items(&found);
        let when = |to: Format| {
            items[Format::ALL.iter().position(|&f| f == to).unwrap()]
                .when
                .clone()
                .unwrap_or_default()
        };
        assert!(when(Format::Azw3).contains("application/epub+zip"));
        assert!(
            !when(Format::Epub).contains("application/epub+zip,"),
            "never its own"
        );
        assert!(!when(Format::Odt).contains("epub"));
        if let Some(pandoc) = Pandoc::find() {
            let both = Have {
                pandoc: Some(&pandoc),
                ..Have::default()
            };
            let fb2 = lineage("application/x-fictionbook+xml");
            let tale = Path::new("/example/tale.fb2");
            assert_eq!(
                route(&fb2, tale, Format::Epub, both),
                Some(Route::Pandoc("fb2"))
            );
            let notes = lineage("text/markdown");
            assert_eq!(
                route(&notes, Path::new("/example/notes.md"), Format::Epub, both),
                Some(Route::Pandoc("markdown"))
            );
        }
    }

    #[test]
    fn a_raw_file_and_a_film_are_not_offered_by_the_engine_s_types_alone() {
        let when = |item: &MenuItem| item.when.clone().unwrap_or_default();
        let alone = items(&Found::default());
        assert_eq!(alone.len(), Format::ALL.len());
        let pictures = |items: &[MenuItem]| -> Vec<String> {
            Format::ALL
                .iter()
                .zip(items)
                .filter(|(to, _)| to.is_picture_target())
                .map(|(_, item)| when(item))
                .collect()
        };
        assert!(
            pictures(&alone)
                .iter()
                .all(|when| when.ends_with(" !has:image/x-dcraw,video/*")),
            "{:?}",
            pictures(&alone)
        );
        assert!(!when(&alone[0]).contains("image/png"), "PNG's own left out");
        let widened = items(&Found {
            pictures: vec!["image/x-canon-cr2".to_owned()],
            ..Found::default()
        });
        assert_eq!(widened.len(), alone.len(), "the same items, widened");
        assert!(
            pictures(&widened)
                .iter()
                .all(|when| when.contains(",image/x-canon-cr2 ") && !when.contains("x-dcraw"))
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
            assert!(mime::names_types(to.mime()), "{to:?}");
        }
    }

    /// With `LibreOffice`, an office document is offered a PDF and its
    /// family's formats, never a picture's; a picture never a document's.
    #[cfg(target_os = "linux")]
    #[test]
    fn office_documents_are_offered_a_pdf_and_their_family_s_formats() {
        let found = Found {
            office: skwir_platform::preview::office_types()
                .iter()
                .map(|&mime| (mime.to_owned(), family_of(&Mime(mime.to_owned()))))
                .collect(),
            markup: pandoc::readers().map(|(mime, _)| mime.to_owned()).collect(),
            ..Found::default()
        };
        let odt = "application/vnd.oasis.opendocument.text";
        let ods = "application/vnd.oasis.opendocument.spreadsheet";
        let odg = "application/vnd.oasis.opendocument.graphics";
        let family = |mime: &str| {
            found
                .office
                .iter()
                .find(|(m, _)| m == mime)
                .and_then(|(_, f)| *f)
        };
        assert_eq!(family(odt), Some(Family::Text));
        assert_eq!(family(ods), Some(Family::Sheets));
        assert_eq!(
            family("application/vnd.openxmlformats-officedocument.presentationml.presentation"),
            Some(Family::Slides)
        );
        assert_eq!(family("application/rtf"), Some(Family::Text));
        assert_eq!(family(odg), None, "a drawing");
        let when: std::collections::HashMap<Format, String> = Format::ALL
            .into_iter()
            .zip(items(&found))
            .map(|(to, item)| (to, item.when.unwrap_or_default()))
            .collect();
        let lists = |to: Format, mime: &str| {
            when[&to]
                .split([' ', ','])
                .any(|word| word.trim_start_matches("kind:") == mime)
        };
        for mime in [odt, ods, odg, "image/png"] {
            assert!(lists(Format::Pdf, mime), "{mime} to a PDF");
        }
        assert!(lists(Format::Docx, odt) && !lists(Format::Docx, ods));
        assert!(!lists(Format::Odt, odt), "never to its own");
        assert!(lists(Format::Ods, "application/vnd.ms-excel") && !lists(Format::Ods, odg));
        assert!(!lists(Format::Png, odt) && !lists(Format::Docx, "image/png"));
        // Markup: to Pandoc's formats, and to a PDF with LibreOffice.
        assert!(lists(Format::Html, "text/markdown") && lists(Format::Pdf, "text/markdown"));
        assert!(lists(Format::Markdown, odt) && !lists(Format::Markdown, "text/markdown"));
        assert!(!lists(Format::Xlsx, "text/markdown") && !lists(Format::Png, "text/x-rst"));
        assert!(
            when.values().all(|when| {
                let words: Vec<&str> = when.split([' ', ',']).collect();
                words.len() == words.iter().collect::<HashSet<_>>().len()
            }),
            "no type listed twice"
        );
        assert!(
            !when[&Format::Docx].contains("!has:"),
            "{}",
            when[&Format::Docx]
        );
        // Without it, a document's format lists nothing, so shows for none.
        let alone = items(&Found::default());
        assert!(
            alone[Format::ALL.iter().position(|&f| f == Format::Docx).unwrap()]
                .when
                .as_deref()
                .is_some_and(|when| when.ends_with("kind:"))
        );
    }

    /// An office document goes to `LibreOffice` for its family's formats
    /// and a PDF, to Pandoc for a page or Markdown; markup to Pandoc, and to
    /// a PDF by both; what is missing is said by the program's name.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_document_goes_to_the_program_that_reaches_the_format() {
        let office = Path::new("/x/libreoffice");
        let Some(pandoc) = Pandoc::find() else {
            eprintln!("skipped: no Pandoc here");
            return;
        };
        let both = Have {
            office: Some(office),
            pandoc: Some(&pandoc),
            ..Have::default()
        };
        let odt = vec![Mime("application/vnd.oasis.opendocument.text".to_owned())];
        let at = Path::new("/example/letter d'été.odt");
        assert_eq!(route(&odt, at, Format::Pdf, Have::default()), None);
        assert_eq!(route(&odt, at, Format::Pdf, both), Some(Route::Office));
        assert_eq!(route(&odt, at, Format::Docx, both), Some(Route::Office));
        assert_eq!(
            route(&odt, at, Format::Markdown, both),
            Some(Route::Pandoc("odt"))
        );
        assert_eq!(route(&odt, at, Format::Xlsx, both), None);
        assert_eq!(route(&odt, at, Format::Png, both), None);
        let markdown = mime::lineage(&Mime("text/markdown".to_owned()));
        let notes = Path::new("/example/notes [draft].md");
        assert_eq!(
            route(&markdown, notes, Format::Docx, both),
            Some(Route::Pandoc("markdown"))
        );
        assert_eq!(
            route(&markdown, notes, Format::Pdf, both),
            Some(Route::PandocThenOffice("markdown"))
        );
        let alone = Have {
            pandoc: Some(&pandoc),
            ..Have::default()
        };
        assert_eq!(route(&markdown, notes, Format::Pdf, alone), None);
        assert_eq!(
            route(&odt, at, Format::Docx, alone),
            Some(Route::Pandoc("odt")),
            "Pandoc where LibreOffice is not"
        );
        let said = |lineage: &[Mime], at: &Path, have| not_converted(lineage, at, have).to_string();
        assert_eq!(
            said(&odt, at, Have::default()),
            "Install LibreOffice to convert “letter d'été.odt”"
        );
        assert_eq!(
            said(&markdown, notes, Have::default()),
            "Install Pandoc to convert “notes [draft].md”"
        );
        // Where nothing isolates a program, installing it changes nothing:
        // that is what is said.
        let cannot = Have {
            cannot_isolate: true,
            ..Have::default()
        };
        assert_eq!(
            said(&odt, at, cannot),
            skwir_platform::sandbox::needed_words().english()
        );
        let text = mime::lineage(&Mime("text/plain".to_owned()));
        assert_eq!(
            said(&text, Path::new("/example/a.txt"), both),
            "Skwir does not convert “a.txt”"
        );
    }
}
