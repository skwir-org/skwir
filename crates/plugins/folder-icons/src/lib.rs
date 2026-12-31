//! A folder's own icon (ADR-156): read from the folder's `.directory`, as
//! Dolphin keeps it ([`directory`]), into [`keys::ICON`], which every
//! view draws in place of the theme's folder, and answered for a
//! `.directory` through `App::fields`, which the places ask for the
//! folders the sidebar lists: this plugin is the file's one reader;
//! changed through Change Icon…, one plan with one undoable step per
//! folder, chosen among the folder icons the icon theme in use offers
//! (`folder-cloud`, `folder-git`…) or a picture of the user's.
//!
//! A theme's name is kept rather than a picture's path where one is
//! chosen: the theme draws it at every size (the sidebar's rows, the
//! grid's tiles) and in its own colors, and follows when the theme does.
//!
//! Linux's alone for now (ADR-035): Windows and macOS keep a folder's
//! icon their own way (a `desktop.ini`, Finder's), and have no icon theme
//! to choose from; there the commands say so (`system::not_yet_words`).

mod directory;

use std::ffi::OsStr;
use std::path::Path;
use std::sync::{Arc, Weak};

use skwir_core::app::App;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::entry::{Entry, FileId, Provenance, Value, keys};
use skwir_core::fields::FieldProvider;
use skwir_core::form::{Answer, Field, Form, Kind};
use skwir_core::metadata::MetadataProvider;
use skwir_core::op::{Change, EntryArg, EntryRef, Operation, Plan, StepContext, StepStatus};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::registry::{Icon, MenuItem};
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;

const ID: &str = "folder-icons";
const KIND: &str = "set_folder_icon";
const PUT_BACK: &str = "put_back_folder_directory";

/// The field of the form that holds the icon chosen.
const ICON_FIELD: &str = "icon";
/// The field that holds a picture's path, in place of a theme's icon.
const PATH_FIELD: &str = "path";

pub struct FolderIconsPlugin;

impl Plugin for FolderIconsPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> Words {
        words!(folder_icons_plugin_title = "Folder icons")
    }
    fn description(&self) -> Words {
        words!(
            folder_icons_plugin_description = "A folder's own icon, chosen from the icon theme or a picture, kept in the folder's .directory as Dolphin keeps it",
            note = "A plugin's description in Settings. .directory is a file's name, as written."
        )
    }
    fn group(&self) -> Option<Group> {
        Some(Group::TagsNotes)
    }
    fn register(&self, app: &App) {
        // Read and offered on Linux alone (ADR-035); the commands are
        // everywhere, saying elsewhere that it is not there yet.
        if HERE {
            app.metadata
                .register(ID, Arc::new(Provider { app: app.weak() }));
            app.fields.register(ID, Arc::new(IconField));
        }
        app.ops.register::<SetFolderIcon>(ID);
        app.ops.register::<PutBack>(ID);
        app.commands
            .register::<SetArgs, _>(
                ID,
                Topic::Files,
                "folder_icons.set",
                words!(folder_icons_set = "Set folder icon"),
                words!(
                    folder_icons_set_description = "Give the folders given, or the selected ones, the icon `icon`: an icon theme's name (folder-cloud) or the absolute path of an SVG or PNG picture; omitted, they get the theme's folder icon back. Kept in each folder's .directory.",
                    note = "Read by agents and in F1's list of actions. folder-cloud and .directory are written as is."
                ),
                |a, app| set_plan(app, a).map(Outcome::Plan),
            )
            .plans();
        app.commands.register::<ChooseArgs, _>(
            ID,
            Topic::Files,
            "folder_icons.choose",
            words!(folder_icons_choose = "Change folder icon…"),
            words!(
                folder_icons_choose_description = "Ask which icon the folders given, or the selected ones, should have, among the icon theme's folder icons or a picture.",
                note = "Read in F1's list of actions."
            ),
            choose,
        );
        if !HERE {
            return;
        }
        app.registry.menus.add(
            ID,
            MenuItem {
                menu: "context".into(),
                title: words!(folder_icons_menu = "Change Icon…"),
                command: Invocation::new("folder_icons.choose"),
                // Folders only, never a place's row.
                when: Some("selection dir !place".into()),
                order: 575,
                icon: Some("folder".into()),
                submenu: None,
                checked: None,
                choice: None,
                color: None,
                same: None,
            },
        );
    }
}

/// Fills [`keys::ICON`] for the folders of a batch from their `.directory`:
/// one read in each folder shown. On a remote, as its thumbnails are read
/// (`App::shows_thumbnail`, a `.directory` read being [`directory::LIMIT`]
/// at most): where they are not, each would be a round trip to the server
/// for every folder listed (docs/invariants/remote.md).
struct Provider {
    app: Weak<App>,
}

impl MetadataProvider for Provider {
    fn id(&self) -> &'static str {
        ID
    }
    fn fill(&self, dir: &Path, entries: &mut [Entry]) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        // The folders on the way named once, for the batch's folder and
        // the lanes of the folders it lists.
        let met = skwir_core::fs::reach::Met::default();
        let file = skwir_core::fs::reach::Reads::path(dir.join(directory::FILE));
        if !app.shows_thumbnail_in(&file, Some(directory::LIMIT), &met) {
            return;
        }
        // What is read is the folder each entry opens (a link's, where it
        // leads, by its resolved path), and only where this folder's work
        // runs: a link onto another mount would read that server in this
        // folder's lane (ADR-077), so its icon is read where its own
        // folder is listed. A link whose path could not be resolved is
        // not read through.
        let here = skwir_core::fs::reach::lane_named(dir, None, &met);
        for e in entries.iter_mut().filter(|e| e.is_dir()) {
            let unresolved =
                e.is_link() && e.target.as_ref().and_then(|t| t.path.as_ref()).is_none();
            let Some(opens) = e.content(&dir.join(&e.name)).filter(|_| !unresolved) else {
                continue;
            };
            if skwir_core::fs::reach::lane_named(&opens.path, Some(opens.id), &met) != here {
                continue;
            }
            if let Some(icon) = directory::read(&opens.path) {
                e.metadata.set(
                    keys::ICON,
                    Value::Text(Arc::from(icon.as_str())),
                    Provenance::User,
                );
            }
        }
    }
}

/// A `.directory`'s icon, for `App::fields`: what the places ask of the
/// folders the sidebar lists, kept by the file's identity, so a file
/// changed is read again. Answers nothing with the plugin off.
struct IconField;

impl FieldProvider for IconField {
    fn id(&self) -> &'static str {
        ID
    }
    fn keys(&self) -> &'static [&'static str] {
        &[keys::ICON]
    }
    fn accepts(&self, key: &str, name: &OsStr) -> bool {
        key == keys::ICON && name == directory::FILE
    }
    fn read(
        &self,
        _key: &str,
        path: &Path,
        _cancel: &skwir_core::CancelToken,
    ) -> anyhow::Result<Option<Value>> {
        let text = skwir_core::fs::file::read_regular_text(path, directory::LIMIT)?;
        Ok(directory::icon_in(&text).map(|icon| Value::Text(Arc::from(icon.as_str()))))
    }
}

/// Whether a folder's own icon is offered on this system: Linux's alone
/// for now (ADR-035). A constant, so every system compiles the same code.
const HERE: bool = cfg!(target_os = "linux");

/// Elsewhere than on Linux: what a command says (ADR-035).
fn not_here() -> anyhow::Error {
    skwir_core::system::not_yet_words(words!(
        folder_icons_not_yet = "A folder's own icon is not available on { $system } yet",
        system = skwir_core::system::named(),
        note =
            "Why Change Icon… did nothing. system: the operating system's name (Windows, macOS)."
    ))
    .into()
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SetArgs {
    /// The folders, by absolute path; the pane's selection when omitted.
    #[serde(default)]
    entries: Vec<EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
    /// An icon theme's name or the absolute path of a picture, an SVG or a
    /// PNG (another is refused); omitted, the theme's folder icon.
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ChooseArgs {
    /// The folders, by absolute path; the pane's selection when omitted.
    #[serde(default)]
    entries: Vec<EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

/// An icon as kept: trimmed, nothing for none.
fn kept(icon: Option<String>) -> Option<String> {
    icon.map(|i| i.trim().to_owned()).filter(|i| !i.is_empty())
}

fn plan_title(icon: Option<&str>) -> Words {
    match icon {
        Some(icon) => words!(
            folder_icons_plan = "set folder icon { $icon }",
            icon = Name(icon.to_owned()),
            note = "A plan's title. icon: the icon's name (folder-cloud) or a picture's path."
        ),
        None => words!(
            folder_icons_plan_reset = "give folders the theme's icon",
            note = "A plan's title: the folders' own icons are taken away."
        ),
    }
}

fn plan_for(refs: Vec<EntryRef>, icon: Option<&str>) -> Plan {
    let mut plan = Plan::new(plan_title(icon));
    for entry in refs {
        plan.push(SetFolderIcon {
            entry,
            to: icon.map(str::to_owned),
        });
    }
    plan
}

fn set_plan(app: &App, a: SetArgs) -> anyhow::Result<Plan> {
    if !HERE {
        return Err(not_here());
    }
    let icon = kept(a.icon);
    if let Some(icon) = &icon
        && icon.contains(['\n', '\r'])
    {
        anyhow::bail!(words!(
            folder_icons_bad_icon = "An icon's name is one line",
            note = "Why a folder's icon was refused: the name given holds a line break."
        ));
    }
    Ok(plan_for(app.targets(a.pane, a.entries)?, icon.as_deref()))
}

/// `folder_icons.choose`: the form asked on a worker, the plan applied once
/// answered.
fn choose(a: ChooseArgs, app: &App) -> anyhow::Result<Outcome> {
    if !HERE {
        return Err(not_here());
    }
    let refs = app.targets(a.pane, a.entries)?;
    let weak = app.weak();
    let cancel = app.lifetime().child();
    // The folder's icon, which the form shows first, is read where the
    // folder is, a link's where it leads (`reach::as_listed`, which reads
    // nothing on a remote), and in that folder's lane, as a folder on a
    // server that stopped answering waits for good (ADR-077): a link onto
    // a server, read in the lane of the folder holding it, would hold
    // that lane instead. The answer is waited for on the shared pool: a
    // form stays open as long as the user likes, and held in a server's
    // lane it would take one of the few jobs that lane runs at once
    // (`scheduler::LANE_RUNS`) from everything else asked of the server.
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Visible,
        "folder_icons.choose",
        cancel.clone(),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let [one] = refs.as_slice() else {
                answer(&app, refs, None, &cancel);
                return;
            };
            // Named as the mount table names it: its path tells its remote.
            let folder = skwir_core::fs::reach::as_listed(&one.path);
            let lane = skwir_core::fs::reach::of(&folder)
                .map_or(skwir_core::scheduler::Lane::SHARED, |remote| remote.lane());
            if lane == skwir_core::scheduler::Lane::SHARED {
                let now = directory::read(&folder);
                answer(&app, refs, now.as_deref(), &cancel);
                return;
            }
            let weak = app.weak();
            app.scheduler.spawn_in(
                lane,
                skwir_core::scheduler::Priority::Visible,
                "folder_icons.choose_read",
                cancel.clone(),
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    let now = directory::read(&folder);
                    let weak = app.weak();
                    app.scheduler.spawn(
                        skwir_core::scheduler::Priority::Visible,
                        "folder_icons.choose_form",
                        cancel.clone(),
                        move || {
                            if let Some(app) = weak.upgrade() {
                                answer(&app, refs, now.as_deref(), &cancel);
                            }
                        },
                    );
                },
            );
        },
    );
    Ok(Outcome::Done)
}

/// Ask which icon `refs` should have, whose icon is `now`, and give it
/// them once answered: waits for the form, on the shared pool (`choose`).
fn answer(app: &App, refs: Vec<EntryRef>, now: Option<&str>, cancel: &skwir_core::CancelToken) {
    let form = form_for(&refs, now);
    answer_form(app, refs, form, cancel);
}

/// Have `form` filled for `refs` and give them what is chosen. Waits for
/// the form alone, on the shared pool: a picture's path is read in its
/// own lane (`picture_refusal`, `picture_unread`; ADR-077), whence the
/// plan is applied, or the form asked again with why it was refused, so
/// a server that stopped answering holds its own lane, never this worker.
fn answer_form(app: &App, refs: Vec<EntryRef>, mut form: Form, cancel: &skwir_core::CancelToken) {
    loop {
        let Some(Answer::Accepted(values)) = app.fill(form.clone(), cancel) else {
            return;
        };
        let typed = values.get(PATH_FIELD).trim();
        if typed.is_empty() {
            // A theme's icon or one of Skwir's own, kept by its name alone:
            // a `.directory` names a theme's.
            let icon = match Icon::read(values.get(ICON_FIELD)) {
                Some(Icon::Theme(name) | Icon::Own(name)) => Some(name),
                None => None,
            };
            give(app, refs, icon.as_deref());
            return;
        }
        let path = from_typed(typed);
        if !path.is_absolute() {
            form.error = Some(no_picture(&path));
            continue;
        }
        let (weak, again) = (app.weak(), cancel.clone());
        app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::path(&path),
            skwir_core::scheduler::Priority::Visible,
            "folder_icons.picture",
            cancel.clone(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                // What the views draw (an SVG or a PNG they can read), as
                // they read it: refused here rather than written and drawn
                // as a folder. The path is the `.directory`'s text.
                let refused = picture_refusal(&path).or_else(|| picture_unread(&path));
                if let (None, Some(taken)) = (&refused, path.to_str()) {
                    give(&app, refs, Some(taken));
                    return;
                }
                form.error = refused;
                let weak = app.weak();
                app.scheduler.spawn(
                    skwir_core::scheduler::Priority::Visible,
                    "folder_icons.choose_form",
                    again.clone(),
                    move || {
                        if let Some(app) = weak.upgrade() {
                            answer_form(&app, refs, form, &again);
                        }
                    },
                );
            },
        );
        return;
    }
}

/// Give `refs` the icon `icon` (`None`: the theme's folder), as the
/// user's action, unless the plugin was turned off meanwhile.
fn give(app: &App, refs: Vec<EntryRef>, icon: Option<&str>) {
    if app.plugins.is_enabled(ID) {
        app.apply_whole(plan_for(refs, icon));
    }
}

/// The form that asks which icon `refs` should have, whose icon is `now`
/// (read for one folder alone).
fn form_for(refs: &[EntryRef], now: Option<&str>) -> Form {
    let picture_now = now.filter(|n| Path::new(n).is_absolute());
    let title = match refs {
        [one] => words!(
            folder_icons_form_title_one = "Icon of { $name }",
            name = Name::of(&one.path),
            note = "The title of the form that chooses a folder's icon. name: the folder's name."
        ),
        _ => words!(
            folder_icons_form_title = "Icon of { $count } folders",
            count = refs.len(),
            note = "The title of the form that chooses the icon of several folders."
        ),
    };
    // The icon theme's, in the window's grid, opened on its folder icons;
    // none chosen: the theme's folder.
    let mut icon = Field::new(
        ICON_FIELD,
        words!(
            folder_icons_field = "Icon",
            note = "The label of the button that opens the grid of icons."
        ),
        Kind::Icon,
    )
    .help(words!(
        folder_icons_field_help = "Left empty, the folder keeps the icon theme's folder icon.",
        note =
            "Said under the icon's button: a folder with no icon chosen is drawn as every folder."
    ))
    .filtered("folder")
    // None, offered above the grid whatever is typed: the theme's folder,
    // which also takes the place of a picture given.
    .unset_as(
        words!(
            folder_icons_unset = "The theme's folder",
            note = "The row above the grid of icons that gives a folder back the icon theme's \
                folder icon, which every folder has."
        ),
        Icon::Theme("folder".to_owned()).named(),
    )
    .clears(PATH_FIELD);
    if let Some(now) = now.filter(|_| picture_now.is_none()) {
        icon = icon.value(Icon::Theme(now.to_owned()).named());
    }
    let mut picture = Field::text(
        PATH_FIELD,
        words!(
            folder_icons_path = "Or a picture",
            note =
                "The label of the field that holds a picture's path, in place of a theme's icon."
        ),
    )
    .help(words!(
        folder_icons_path_help = "An SVG or PNG file, by its whole path.",
        note = "Said under the field that holds a picture's path."
    ))
    .placeholder(Words::as_written("~/Pictures/icon.svg"))
    .advanced();
    if let Some(now) = picture_now {
        picture = picture.value(now.to_owned());
    }
    Form::new(
        title,
        words!(folder_icons_accept = "Set", note = "The form's answer."),
    )
    .field(icon)
    .field(picture)
}

/// What a folder's icon may be drawn from as a picture, as the form's help
/// says: an SVG or a PNG, by its type (`skwir_platform::mime`). Not a
/// compressed SVG (`.svgz`), which the views do not draw.
static PICTURES: skwir_platform::mime::Types =
    skwir_platform::mime::Types::new(&["image/png", "image/svg+xml"]);

/// The most of a picture the views read to draw it as an icon, as of a
/// preview's picture (`inspection::limits::BINARY_INPUT`).
const PICTURE_BYTES: u64 = skwir_platform::inspection::limits::BINARY_INPUT as u64;

/// Why `path` is no picture: nothing there, or no file.
fn no_picture(path: &Path) -> Words {
    words!(
        folder_icons_no_picture = "{ $path } is no picture file",
        path = Name::of(path),
        note = "Why a picture's path was refused as a folder's icon: no file is there."
    )
}

/// Why the picture at `path` cannot be a folder's icon, from what the file
/// is and its type by its name (no byte read): `None` where it can. A
/// `.directory` holds UTF-8 text, which names the path whole; the views
/// draw an SVG or a PNG from a regular file of at most `PICTURE_BYTES`.
fn picture_refusal(path: &Path) -> Option<Words> {
    if path.to_str().is_none() {
        return Some(words!(
            folder_icons_picture_unnamed =
                "{ $path } cannot be written in a .directory, which holds UTF-8 text alone",
            path = Name::of(path),
            note = "Why a picture was refused as a folder's icon: its path holds bytes that are no UTF-8 text, which the folder's .directory file cannot hold. .directory is a file's name, as written."
        ));
    }
    let Some(file) = std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)
    else {
        return Some(no_picture(path));
    };
    let typed = path
        .file_name()
        .and_then(skwir_platform::mime::by_name)
        .is_some_and(|mime| PICTURES.contains(mime.as_str()));
    if !typed {
        return Some(words!(
            folder_icons_not_svg_png = "{ $path } is neither an SVG nor a PNG picture",
            path = Name::of(path),
            note = "Why a picture was refused as a folder's icon: its type is another (a JPEG, a document). SVG and PNG are the formats' names."
        ));
    }
    if file.len() > PICTURE_BYTES {
        return Some(words!(
            folder_icons_picture_too_large =
                "{ $path } is larger than a folder's icon is drawn from ({ $size })",
            path = Name::of(path),
            size = skwir_core::words::Size(PICTURE_BYTES),
            note = "Why a picture was refused as a folder's icon: the file is larger than the views read. size: that bound."
        ));
    }
    None
}

/// Why the picture at `path` cannot be drawn, read and decoded as the
/// views read it (`inspection::picture`): `None` where it can. Reads the
/// file: on a worker.
fn picture_unread(path: &Path) -> Option<Words> {
    let read = skwir_core::fs::file::read_regular(path, PICTURE_BYTES)
        .map_err(anyhow::Error::from)
        .and_then(|bytes| skwir_platform::inspection::picture(&bytes, 64));
    let error = read.err()?;
    Some(words!(
        folder_icons_picture_unread = "{ $path } could not be read as a picture: { $error }",
        path = Name::of(path),
        error = Words::of_error(error),
        note = "Why a picture was refused as a folder's icon: it is no SVG or PNG the views can draw. error: what went wrong."
    ))
}

/// A path as typed, a leading `~` written as the home folder.
fn from_typed(typed: &str) -> std::path::PathBuf {
    match (typed.strip_prefix('~'), skwir_core::os_path::home()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => std::path::PathBuf::from(typed),
    }
}

/// Give one folder the icon `to`, or the theme's back for `None`: its
/// `.directory` written, the file removed where nothing else is left in
/// it. Its inverse ([`PutBack`]) puts the file back as it found it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct SetFolderIcon {
    entry: EntryRef,
    to: Option<String>,
}

impl skwir_core::op::Kind for SetFolderIcon {
    const KIND: &'static str = KIND;
}

/// Why a step leaves a folder's `.directory` alone.
enum Untaken {
    /// It is a link (a file kept elsewhere, a dotfiles manager's): written
    /// in its place, the link would become a file of its own, its target
    /// left as it was, and Undo could not make it a link again.
    Linked,
    /// It could not be read.
    Unread(std::io::Error),
}

impl Untaken {
    fn words(self) -> Words {
        match self {
            Untaken::Linked => words!(
                folder_icons_linked = "{ $name } is a link, which Skwir leaves as it is",
                name = Name(directory::FILE.to_owned()),
                note = "Why a step that sets a folder's icon cannot run: the folder's .directory is a link to a file kept elsewhere, which writing would turn into a file. name: the .directory file."
            ),
            Untaken::Unread(e) => words!(
                folder_icons_unreadable = "{ $name } could not be read: { $error }",
                name = Name(directory::FILE.to_owned()),
                error = Words::of_error(e.into()),
                note = "Why a step that sets a folder's icon cannot run. name: the .directory file. error: what went wrong."
            ),
        }
    }

    /// What a step's check says of it.
    fn status(self) -> StepStatus {
        StepStatus::Conflict {
            reason: self.words(),
        }
    }

    /// What a step's apply fails with.
    fn error(self) -> anyhow::Error {
        match self {
            Untaken::Unread(e) => e.into(),
            linked @ Untaken::Linked => anyhow::Error::msg(linked.words()),
        }
    }
}

impl From<std::io::Error> for Untaken {
    fn from(e: std::io::Error) -> Self {
        Untaken::Unread(e)
    }
}

/// What `folder`'s `.directory` holds now, byte for byte: `None` for no
/// such file. A link there is not read through (`Untaken::Linked`).
fn bytes_in(folder: &Path) -> Result<Option<Vec<u8>>, Untaken> {
    let file = folder.join(directory::FILE);
    match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(meta) if meta.file_type().is_symlink() => return Err(Untaken::Linked),
        _ => {}
    }
    match skwir_core::fs::file::read_regular(&file, directory::LIMIT) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// `bytes` as text: empty for none; an error where they are not UTF-8.
fn text_of(bytes: Option<&[u8]>) -> std::io::Result<String> {
    String::from_utf8(bytes.unwrap_or_default().to_vec())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Write `bytes` as `folder`'s `.directory`, as they are, or remove it for
/// `None`.
fn write_back(folder: &Path, bytes: Option<&[u8]>) -> std::io::Result<()> {
    let target = folder.join(directory::FILE);
    match bytes {
        Some(bytes) => skwir_core::notes::raw::replace(&target, bytes),
        None => match std::fs::remove_file(&target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// The folder a step acts on, or why it cannot.
fn folder_of(entry: &EntryRef) -> Result<std::path::PathBuf, StepStatus> {
    let path = entry
        .resolve()
        .map_err(|e| StepStatus::Conflict { reason: e.words() })?;
    if !path.is_dir() {
        return Err(StepStatus::Conflict {
            reason: words!(
                folder_icons_not_folder = "{ $name } is no folder",
                name = Name::of(&path),
                note = "Why a step that sets a folder's icon cannot run."
            ),
        });
    }
    Ok(path)
}

/// Tell what shows `folder` to read it again: the folder is shown by what
/// holds it, whose watch sees nothing of a file written inside it.
fn changed(ctx: &StepContext, folder: &Path) {
    if let Some(parent) = folder.parent() {
        ctx.changed_beside(parent);
    }
}

impl skwir_core::op::Effect for SetFolderIcon {
    fn file(&self) -> Option<FileId> {
        Some(self.entry.id)
    }
    fn describe(&self) -> Change {
        let name = || Name::of(&self.entry.path);
        let tenses = match &self.to {
            Some(icon) => skwir_core::op::Tenses {
                will: words!(
                    folder_icons_will = "give { $name } the icon { $icon }",
                    name = name(),
                    icon = Name(icon.clone()),
                    note = "A step of a plan, in its review. Begins in lower case."
                ),
                did: words!(
                    folder_icons_did = "gave { $name } the icon { $icon }",
                    name = name(),
                    icon = Name(icon.clone()),
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: Some(words!(
                    folder_icons_already = "{ $name } already had the icon { $icon }",
                    name = name(),
                    icon = Name(icon.clone()),
                    note = "What a step found done already, said once its plan ran."
                )),
            },
            None => skwir_core::op::Tenses {
                will: words!(
                    folder_icons_will_reset = "give { $name } the theme's folder icon",
                    name = name(),
                    note = "A step of a plan, in its review: the folder's own icon is taken away. Begins in lower case."
                ),
                did: words!(
                    folder_icons_did_reset = "gave { $name } the theme's folder icon",
                    name = name(),
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: Some(words!(
                    folder_icons_already_reset = "{ $name } already had the theme's folder icon",
                    name = name(),
                    note = "What a step found done already, said once its plan ran."
                )),
            },
        };
        Change::Metadata {
            path: self.entry.path.clone(),
            field: keys::ICON.into(),
            words: Some(tenses),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        let folder = match folder_of(&self.entry) {
            Ok(folder) => folder,
            Err(status) => return status,
        };
        let text =
            bytes_in(&folder).and_then(|bytes| text_of(bytes.as_deref()).map_err(Untaken::from));
        match text {
            Ok(text) if directory::icon_in(&text) == self.to => StepStatus::AlreadyDone,
            // A picture the views would not draw (an agent's, a script's:
            // the form refuses it first), never written: judged by its
            // type and size, not decoded. One in another lane than the
            // folder's is left alone: it is read in its own, and drawn as
            // the theme's folder where it cannot be (ADR-077).
            Ok(_) => match self
                .to
                .as_deref()
                .map(Path::new)
                .filter(|to| {
                    let met = skwir_core::fs::reach::Met::default();
                    to.is_absolute()
                        && skwir_core::fs::reach::lane_named(to, None, &met)
                            == skwir_core::fs::reach::lane_named(&folder, None, &met)
                })
                .and_then(picture_refusal)
            {
                Some(reason) => StepStatus::Conflict { reason },
                None => StepStatus::Pending { reversible: true },
            },
            Err(untaken) => untaken.status(),
        }
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let folder = self.entry.resolve()?;
        let was = bytes_in(&folder).map_err(Untaken::error)?;
        let text = text_of(was.as_deref())?;
        let written = directory::with_icon(&text, self.to.as_deref());
        let left = (!written.is_empty()).then(|| written.into_bytes());
        write_back(&folder, left.as_deref())?;
        changed(ctx, &folder);
        Ok(Some(Box::new(PutBack {
            entry: self.entry.clone(),
            icon: directory::icon_in(&text),
            was,
            left,
        })))
    }
}

/// The inverse of [`SetFolderIcon`]: the folder's `.directory` put back
/// byte for byte as the step found it (`was`; `None`, there was none),
/// where the file is still as the step left it (`left`). Changed since,
/// by Dolphin or by hand, only the icon goes back (`icon`), what was
/// written since kept. Its own inverse sets the icon the step had set.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct PutBack {
    entry: EntryRef,
    was: Option<Vec<u8>>,
    left: Option<Vec<u8>>,
    icon: Option<String>,
}

impl skwir_core::op::Kind for PutBack {
    const KIND: &'static str = PUT_BACK;
}

impl PutBack {
    /// The step that undoes this one: the icon the step had set, again.
    fn again(&self) -> SetFolderIcon {
        SetFolderIcon {
            entry: self.entry.clone(),
            to: text_of(self.left.as_deref())
                .ok()
                .and_then(|text| directory::icon_in(&text)),
        }
    }
}

impl skwir_core::op::Effect for PutBack {
    fn file(&self) -> Option<FileId> {
        Some(self.entry.id)
    }
    fn describe(&self) -> Change {
        skwir_core::op::Effect::describe(&SetFolderIcon {
            entry: self.entry.clone(),
            to: self.icon.clone(),
        })
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        let folder = match folder_of(&self.entry) {
            Ok(folder) => folder,
            Err(status) => return status,
        };
        match bytes_in(&folder) {
            Ok(now) if now == self.was => StepStatus::AlreadyDone,
            Ok(_) => StepStatus::Pending { reversible: true },
            Err(untaken) => untaken.status(),
        }
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let folder = self.entry.resolve()?;
        let now = bytes_in(&folder).map_err(Untaken::error)?;
        if now == self.left {
            write_back(&folder, self.was.as_deref())?;
        } else {
            let written = directory::with_icon(&text_of(now.as_deref())?, self.icon.as_deref());
            write_back(&folder, (!written.is_empty()).then_some(written.as_bytes()))?;
        }
        changed(ctx, &folder);
        Ok(Some(Box::new(self.again())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_icon_is_none() {
        assert_eq!(kept(Some("  ".into())), None);
        assert_eq!(
            kept(Some(" folder-git ".into())).as_deref(),
            Some("folder-git")
        );
    }

    #[test]
    fn sets_and_undoes_an_icon() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("a b");
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join(directory::FILE);
        std::fs::write(&file, "[Dolphin]\nViewMode=1\n").unwrap();
        let entry = EntryRef::from_path(&folder).unwrap();
        let ctx = StepContext::detached();
        let set = SetFolderIcon {
            entry: entry.clone(),
            to: Some("folder-cloud".into()),
        };
        assert!(matches!(
            skwir_core::op::Effect::check(&set, &ctx),
            StepStatus::Pending { .. }
        ));
        let undo = skwir_core::op::Effect::apply(&set, &ctx).unwrap().unwrap();
        assert_eq!(directory::read(&folder).as_deref(), Some("folder-cloud"));
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("ViewMode=1")
        );
        assert!(matches!(
            skwir_core::op::Effect::check(&set, &ctx),
            StepStatus::AlreadyDone
        ));
        undo.apply(&ctx).unwrap();
        assert_eq!(directory::read(&folder), None);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "[Dolphin]\nViewMode=1\n",
            "what Dolphin wrote is kept"
        );
    }

    /// Undo puts the file back as it was, byte for byte: KDE's
    /// `Icon[$e]` and Windows' line ends included.
    #[test]
    fn undo_puts_the_file_back_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(directory::FILE);
        let was = "[Desktop Entry]\r\nIcon[$e]=~/x.svg\r\n\r\n[Dolphin]\r\nViewMode=1\r\n";
        std::fs::write(&file, was).unwrap();
        let entry = EntryRef::from_path(dir.path()).unwrap();
        let ctx = StepContext::detached();
        let set = SetFolderIcon {
            entry,
            to: Some("folder-git".into()),
        };
        let undo = skwir_core::op::Effect::apply(&set, &ctx).unwrap().unwrap();
        assert_eq!(directory::read(dir.path()).as_deref(), Some("folder-git"));
        let redo = undo.apply(&ctx).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), was);
        redo.apply(&ctx).unwrap();
        assert_eq!(directory::read(dir.path()).as_deref(), Some("folder-git"));
    }

    /// Changed since the step, the file keeps what was written since; the
    /// icon alone goes back.
    #[test]
    fn undo_after_another_change_puts_back_the_icon_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(directory::FILE);
        std::fs::write(&file, "[Desktop Entry]\nIcon=folder-red\n").unwrap();
        let entry = EntryRef::from_path(dir.path()).unwrap();
        let ctx = StepContext::detached();
        let undo = skwir_core::op::Effect::apply(
            &SetFolderIcon {
                entry,
                to: Some("folder-git".into()),
            },
            &ctx,
        )
        .unwrap()
        .unwrap();
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str("\n[Dolphin]\nViewMode=2\n");
        std::fs::write(&file, &text).unwrap();
        undo.apply(&ctx).unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        assert_eq!(directory::icon_in(&now).as_deref(), Some("folder-red"));
        assert!(now.contains("ViewMode=2"), "what was written since is kept");
    }

    #[test]
    fn a_file_made_for_the_icon_alone_goes_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let entry = EntryRef::from_path(dir.path()).unwrap();
        let ctx = StepContext::detached();
        let undo = skwir_core::op::Effect::apply(
            &SetFolderIcon {
                entry,
                to: Some("folder-git".into()),
            },
            &ctx,
        )
        .unwrap()
        .unwrap();
        assert!(dir.path().join(directory::FILE).exists());
        undo.apply(&ctx).unwrap();
        assert!(!dir.path().join(directory::FILE).exists());
    }

    /// A `.directory` that is a link (a dotfiles manager's) is left as it
    /// is: the step says why, and nothing is written through it or in its
    /// place, which would make the link a file Undo could not bring back.
    #[cfg(unix)]
    #[test]
    fn a_linked_directory_file_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("linked");
        std::fs::create_dir(&folder).unwrap();
        let kept = dir.path().join("kept elsewhere");
        std::fs::write(&kept, "[Desktop Entry]\nIcon=folder-red\n").unwrap();
        let file = folder.join(directory::FILE);
        std::os::unix::fs::symlink(&kept, &file).unwrap();
        let ctx = StepContext::detached();
        let set = SetFolderIcon {
            entry: EntryRef::from_path(&folder).unwrap(),
            to: Some("folder-git".into()),
        };
        assert!(matches!(
            skwir_core::op::Effect::check(&set, &ctx),
            StepStatus::Conflict { .. }
        ));
        assert!(skwir_core::op::Effect::apply(&set, &ctx).is_err());
        assert!(std::fs::symlink_metadata(&file).unwrap().is_symlink());
        assert_eq!(
            std::fs::read_to_string(&kept).unwrap(),
            "[Desktop Entry]\nIcon=folder-red\n"
        );
    }

    /// A picture is taken as the views draw it: an SVG or a PNG by its
    /// type, a regular file, of at most what they read, that they can
    /// decode; a JPEG (which Dolphin would show, and Skwir would draw as a
    /// folder), nothing, a folder or a path no `.directory` can hold are
    /// refused, the step's check saying why to an agent too.
    #[test]
    fn a_picture_is_taken_only_where_the_views_draw_it() {
        let tmp = tempfile::tempdir().unwrap();
        let svg = tmp.path().join("my icon.svg");
        std::fs::write(
            &svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#,
        )
        .unwrap();
        assert!(picture_refusal(&svg).is_none());
        assert!(picture_unread(&svg).is_none());
        let jpeg = tmp.path().join("cat.jpg");
        std::fs::write(&jpeg, b"\xff\xd8\xff\xe0").unwrap();
        let folder = tmp.path().join("folder.png");
        std::fs::create_dir(&folder).unwrap();
        for refused in [&jpeg, &folder, &tmp.path().join("gone.png")] {
            assert!(picture_refusal(refused).is_some(), "{}", refused.display());
        }
        let large = tmp.path().join("large.png");
        std::fs::File::create(&large)
            .unwrap()
            .set_len(PICTURE_BYTES + 1)
            .unwrap();
        assert!(picture_refusal(&large).is_some(), "too large");
        let text = tmp.path().join("text.png");
        std::fs::write(&text, "no picture").unwrap();
        assert!(picture_refusal(&text).is_none(), "a PNG by its name");
        assert!(
            picture_unread(&text).is_some(),
            "that the views cannot draw"
        );
        // APFS refuses a name that is not UTF-8.
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use std::os::unix::ffi::OsStrExt;
            let unnamed = tmp.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9.png"));
            std::fs::copy(&svg, &unnamed).unwrap();
            assert!(picture_refusal(&unnamed).is_some(), "no UTF-8 text");
        }
        let into = tmp.path().join("into");
        std::fs::create_dir(&into).unwrap();
        let set = |to: &Path| SetFolderIcon {
            entry: EntryRef::from_path(&into).unwrap(),
            to: Some(to.to_str().unwrap().to_owned()),
        };
        let ctx = StepContext::detached();
        assert!(matches!(
            skwir_core::op::Effect::check(&set(&jpeg), &ctx),
            StepStatus::Conflict { .. }
        ));
        assert!(matches!(
            skwir_core::op::Effect::check(&set(&svg), &ctx),
            StepStatus::Pending { .. }
        ));
    }

    /// A link to a folder shows the icon of the folder it leads to, read
    /// there by its resolved path; a link whose path is not known is not
    /// read through.
    #[cfg(unix)]
    #[test]
    fn a_link_shows_the_icon_of_the_folder_it_leads_to() {
        use skwir_core::entry::{EntryId, EntryKind, LinkTarget};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let dir = tmp.path().join("files");
        let music = dir.join("music");
        std::fs::create_dir_all(&music).unwrap();
        std::fs::write(
            music.join(directory::FILE),
            "[Desktop Entry]\nIcon=folder-music\n",
        )
        .unwrap();
        for name in ["to music", "unresolved"] {
            std::os::unix::fs::symlink(&music, dir.join(name)).unwrap();
        }
        let entry = |n: u64, name: &str, kind: EntryKind, path: Option<&Path>| {
            let mut entry = Entry::new(
                EntryId::at_path(FileId::new(1, n), &dir.join(name)),
                name,
                kind,
            );
            if kind == EntryKind::Symlink {
                entry.target = Some(LinkTarget {
                    kind: EntryKind::Directory,
                    id: FileId::new(1, 1),
                    path: path.map(Path::to_path_buf),
                });
            }
            entry
        };
        let mut entries = [
            entry(1, "music", EntryKind::Directory, None),
            entry(2, "to music", EntryKind::Symlink, Some(&music)),
            entry(3, "unresolved", EntryKind::Symlink, None),
        ];
        Provider { app: app.weak() }.fill(&dir, &mut entries);
        let icon = |e: &Entry| {
            e.metadata
                .value(keys::ICON)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        assert_eq!(icon(&entries[0]).as_deref(), Some("folder-music"));
        assert_eq!(
            icon(&entries[1]).as_deref(),
            Some("folder-music"),
            "the link's"
        );
        assert_eq!(icon(&entries[2]), None, "not read through");
    }

    /// Change Icon… opens on the folder's icon, read before the form is
    /// asked (in the folder's lane), and the icon chosen in the form is
    /// given to the folder once answered (the wait for it on the shared
    /// pool, `choose`).
    #[cfg(target_os = "linux")]
    #[test]
    fn change_icon_opens_on_the_icon_and_gives_the_one_chosen() {
        use std::time::{Duration, Instant};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        app.plugins.add(Arc::new(FolderIconsPlugin), &app);
        app.set_window_shown();
        let folder = tmp.path().join("l'été au lac");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(
            folder.join(directory::FILE),
            "[Desktop Entry]\nIcon=folder-music\n\n[Dolphin]\nViewMode=1\n",
        )
        .unwrap();
        let choose = Invocation::new("folder_icons.choose").with(
            "entries",
            [EntryArg::from(EntryRef::from_path(&folder).unwrap())],
        );
        app.dispatch(&choose).unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let asked = loop {
            app.pump();
            if let Some(asked) = app.take_forms().pop() {
                break asked;
            }
            assert!(Instant::now() < deadline, "no form was asked");
            std::thread::sleep(Duration::from_millis(20));
        };
        let field = |key: &str| {
            asked
                .form
                .fields
                .iter()
                .find(|field| field.key == key)
                .unwrap_or_else(|| panic!("no field {key}"))
                .value
                .clone()
        };
        assert_eq!(
            field(ICON_FIELD),
            Icon::Theme("folder-music".into()).named(),
            "it opens on the folder's icon"
        );
        assert_eq!(field(PATH_FIELD), "", "no picture");
        let mut values = skwir_core::form::Values::default();
        values.set(ICON_FIELD, Icon::Theme("folder-git".into()).named());
        values.set(PATH_FIELD, "");
        assert!(app.answer_form(asked.id, Some(Answer::Accepted(values))));
        while directory::read(&folder).as_deref() != Some("folder-git") || app.executor.is_busy() {
            assert!(Instant::now() < deadline, "the icon chosen was not given");
            app.pump();
            std::thread::sleep(Duration::from_millis(20));
        }
        let kept = std::fs::read_to_string(folder.join(directory::FILE)).unwrap();
        assert!(kept.contains("[Dolphin]\nViewMode=1"), "{kept}");
    }

    /// A picture given in the form is read in its own lane, then given;
    /// one the views would not draw brings the form back saying why.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_picture_given_in_the_form_is_read_then_given_or_asked_again() {
        use std::time::{Duration, Instant};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        app.plugins.add(Arc::new(FolderIconsPlugin), &app);
        app.set_window_shown();
        let folder = tmp.path().join("covers");
        std::fs::create_dir(&folder).unwrap();
        let svg = tmp.path().join("cover.svg");
        std::fs::write(
            &svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#,
        )
        .unwrap();
        let jpeg = tmp.path().join("cover.jpg");
        std::fs::write(&jpeg, b"\xff\xd8\xff\xe0").unwrap();
        let choose = Invocation::new("folder_icons.choose").with(
            "entries",
            [EntryArg::from(EntryRef::from_path(&folder).unwrap())],
        );
        app.dispatch(&choose).unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let asked = |app: &App| loop {
            app.pump();
            if let Some(asked) = app.take_forms().pop() {
                break asked;
            }
            assert!(Instant::now() < deadline, "no form was asked");
            std::thread::sleep(Duration::from_millis(20));
        };
        let answer = |app: &App, id: u64, path: &Path| {
            let mut values = skwir_core::form::Values::default();
            values.set(ICON_FIELD, "");
            values.set(PATH_FIELD, path.to_str().unwrap());
            assert!(app.answer_form(id, Some(Answer::Accepted(values))));
        };
        let first = asked(&app);
        assert!(first.form.error.is_none());
        answer(&app, first.id, &jpeg);
        let again = asked(&app);
        assert!(again.form.error.is_some(), "asked again, saying why");
        assert_eq!(directory::read(&folder), None, "nothing given");
        answer(&app, again.id, &svg);
        while directory::read(&folder).as_deref() != svg.to_str() || app.executor.is_busy() {
            assert!(Instant::now() < deadline, "the picture was not given");
            app.pump();
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
