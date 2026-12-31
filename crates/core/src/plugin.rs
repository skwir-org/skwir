//! Plugins: compile-time crates that register contributions into the core
//! and can be toggled at runtime. A plugin depends only on the core, never
//! on another plugin.

use std::sync::Arc;

use parking_lot::RwLock;

use crate::app::App;
use crate::command::Topic;
use crate::words::Words;

/// The app a plugin was added to, as the plugin holds it (one plugin
/// value for each app): what a step made of its data reaches beyond what
/// it says (the previews a PDF is made with, the readers a copy is
/// checked with). The plugin holds it while it is on (`hold`, in
/// `register`) and clones it into each step it makes or rebuilds
/// (`OpRegistry::register_with`); turned off, it lets go of it
/// (`release`), and a step made before is refused. Never in a plugin's
/// statics: two apps in one process each hold their own. No part of a
/// step's data: never serialized, any two alike.
#[derive(Clone, Default)]
pub struct AppRef(Arc<RwLock<Option<std::sync::Weak<App>>>>);

impl AppRef {
    /// Hold `app`: the plugin is on in it.
    pub fn hold(&self, app: &App) {
        *self.0.write() = Some(app.weak());
    }

    /// Let go of the app: the plugin is off, its steps are refused.
    pub fn release(&self) {
        *self.0.write() = None;
    }

    /// The app, while the plugin is on in it and it runs.
    pub fn get(&self) -> Option<Arc<App>> {
        self.0.read().as_ref().and_then(std::sync::Weak::upgrade)
    }
}

impl PartialEq for AppRef {
    /// No part of what a step is: two steps alike but their app are alike.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for AppRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AppRef")
    }
}

/// A plugin. `register` contributes commands, operations, providers, views,
/// places, settings, and so on, all tagged with `id()` so they can be
/// withdrawn on disable.
pub trait Plugin: Send + Sync {
    /// Stable identifier, used as the owner tag and the settings namespace.
    fn id(&self) -> &'static str;
    /// The ids it was known by before, once people used them: its toggle
    /// (`plugins.<id>.enabled`) follows it from each (`Settings::rename`),
    /// and it moves its own settings itself, in `register`.
    fn former_ids(&self) -> &'static [&'static str] {
        &[]
    }
    /// Its name where plugins are listed: a message (`words!`), or a
    /// plugin from outside's own title as written.
    fn title(&self) -> crate::words::Words;
    /// What it does, under its name.
    fn description(&self) -> crate::words::Words {
        crate::words::Words::as_written("")
    }
    /// The group it belongs to (ADR-153): what turns it on and off with
    /// others of its kind, and where the Plugins page lists it. Every
    /// plugin built in names one; `None` only for a plugin from outside
    /// skwir, listed apart and never switched by a group.
    fn group(&self) -> Option<Group>;
    /// The crate it is built in, as Rust names it (`skwir_plugin_tags`):
    /// the catalogs shipped for that crate are its words in other
    /// languages, registered while it is enabled. Read from its type's
    /// name; a plugin from outside answers its host's.
    fn crate_ident(&self) -> &'static str {
        let name = std::any::type_name::<Self>();
        name.split("::").next().unwrap_or(name)
    }
    /// Whether the plugin is on until the user turns it off. A plugin that
    /// changes what standard keys do (a key scheme) waits to be asked.
    fn enabled_by_default(&self) -> bool {
        true
    }
    /// Whether a viewer's program registers it (`skwir view`, ADR-151): it
    /// shows files (a preview, a way of looking, a thumbnail, a map's
    /// background) or acts on the file shown (Open With, Print). The others
    /// are the file manager's, never started there. One that registers a
    /// preview, a thumbnail or map tiles says yes
    /// (`crates/skwir/tests/plugins_toggle.rs`).
    fn for_viewer(&self) -> bool {
        false
    }
    /// Contribute to the app. Called on enable.
    fn register(&self, app: &App);
    /// Apply changed preferences on a worker. Read-through settings need no hook.
    /// Refresh only affected contributions, preserving unrelated plugin state.
    /// `keys` are the plugin's own and those it follows
    /// ([`follows_settings`](Self::follows_settings)), no other.
    fn on_settings_changed(&self, _app: &App, _keys: &[String]) {}
    /// The settings of core's (`core.*`) whose changes
    /// [`on_settings_changed`](Self::on_settings_changed) is told too.
    fn follows_settings(&self) -> &'static [&'static str] {
        &[]
    }
    /// A window came to the front (`App::set_window_focused`): someone
    /// looks at Skwir again, maybe after hours. Ask again here what may
    /// have changed meanwhile that no watch tells (how full a volume is),
    /// and start what is asked only while someone looks
    /// (`App::looked_at`). On a worker; start work, never wait for it.
    /// The window may be one answering another program's dialog
    /// (ADR-141): what asks the user unasked (`App::ask_quietly`) asks,
    /// and counts it asked, only at a look of the user's own
    /// (`App::looked_at_own`).
    fn on_looked_at(&self, _app: &App) {}
    /// Release resources the registries do not know about. Called on disable.
    fn on_disable(&self, _app: &App) {}
    /// Skwir ends, the plugin on: end what must not be left half done (a
    /// decrypted file being edited, ADR-173). Called once, on the thread
    /// that ends the program, which waits for it: brief, and nothing for a
    /// plugin whose work may stop where it is. A program killed calls none.
    fn on_quit(&self, _app: &App) {}
    /// The user's files it holds open in another application, whose saves
    /// it puts back while Skwir runs (an encrypted file being edited,
    /// ADR-173): what is saved there once Skwir ended is lost, so the
    /// window asks before it closes for good or Skwir quits. Answered from
    /// memory, on the window's thread.
    fn being_edited(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    /// End the edits of [`Plugin::being_edited`], as the user answered:
    /// each a task (`App::tasks`) begun before this returns, never waited
    /// for here, so that Skwir finishes it without its window (ADR-115).
    /// One that fails goes on, said.
    fn end_edits(&self, _app: &App) {}
    /// What it may do beyond naming and listing files (ADR-044): read what
    /// files hold, change them, use the network, start programs. A plugin
    /// built into skwir says it, for the Plugins page; one from outside
    /// gets what it declares and nothing more, from its host.
    fn capabilities(&self) -> crate::permissions::Capabilities {
        crate::permissions::Capabilities::NONE
    }
    /// Where a plugin from outside skwir comes from (its folder), said on
    /// the Plugins page; `None` for one built in.
    fn origin(&self) -> Option<String> {
        None
    }
    /// External tools and workers this plugin uses. Probes run on a worker
    /// when a settings UI asks; they are never called during registration.
    fn requirements(&self) -> Vec<Requirement> {
        Vec::new()
    }
    /// What to look for on the system that makes a plugin off by default
    /// worth offering, once, to who never chose it (ADR-153, 11). Asked
    /// while it is off: nothing of it is registered then.
    fn suggested(&self) -> Option<Suggestion> {
        None
    }
}

/// How a plugin that is off is offered ([`Plugin::suggested`]).
pub struct Suggestion {
    /// What is asked: what was found, and what the plugin would do.
    pub question: Words,
    /// Its one button, which turns the plugin on.
    pub accept: Words,
    /// Look for what makes it of use, and say it was found
    /// ([`Found::tell`]). Called on a worker, once a start, where the
    /// plugin may be offered: brief, reading what may be remote or slow in
    /// jobs of its own (`Scheduler::spawn_reading`), under
    /// `App::lifetime`.
    pub look: Box<dyn FnOnce(&App, Found) + Send>,
}

/// What a plugin looked for ([`Suggestion::look`]), told once found.
#[derive(Clone)]
pub struct Found {
    app: std::sync::Weak<App>,
    id: &'static str,
    question: Words,
    accept: Words,
}

impl Found {
    /// It is here: the plugin is offered, where it still may be. Told again
    /// (by another job's look), nothing more.
    pub fn tell(&self) {
        if let Some(app) = self.app.upgrade() {
            app.plugins.offer(self, &app);
        }
    }
}

/// What a plugin is for, as a person choosing what to use reads it
/// (ADR-153): each plugin built in belongs to one, and a group's switch
/// turns all of its plugins on or off with their own ticks. Essentials has
/// no switch. The ids are the settings' (`plugin_groups.<id>.enabled`) and
/// the packages' (`skwir-<id>`, ADR-041).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    /// Browsing, searching, copying, moving, renaming, trashing and
    /// opening files; archives; thumbnails of pictures.
    Essentials,
    /// Documents, books, comics, Markdown, tables and the like, read in the
    /// preview panel, and printing them.
    Documents,
    /// Music and films played in the preview panel.
    Media,
    /// Maps, 3D models and circuit boards.
    MapsModels,
    /// Tags, ratings and comments, kept as other applications keep them.
    TagsNotes,
    /// Servers, remotes, phones and cameras as folders.
    Remote,
    /// Ways of finding and of seeing a disk whole.
    Finding,
    /// What people who live in their file manager use.
    Tools,
}

impl Group {
    pub const ALL: [Group; 8] = [
        Group::Essentials,
        Group::Documents,
        Group::Media,
        Group::MapsModels,
        Group::TagsNotes,
        Group::Remote,
        Group::Finding,
        Group::Tools,
    ];

    /// Its id, as settings, commands and packages name it.
    pub fn id(self) -> &'static str {
        match self {
            Group::Essentials => "essentials",
            Group::Documents => "documents",
            Group::Media => "media",
            Group::MapsModels => "maps-models",
            Group::TagsNotes => "tags-notes",
            Group::Remote => "remote",
            Group::Finding => "finding",
            Group::Tools => "tools",
        }
    }

    /// The group an id names.
    pub fn parse(id: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|group| group.id() == id)
    }

    /// Whether it has a switch: every group but Essentials, which keeps
    /// the window's keys, menus and sidebar.
    pub fn has_switch(self) -> bool {
        self != Group::Essentials
    }

    /// The setting holding its switch, beside the plugins' own ticks.
    pub fn switch_key(self) -> String {
        format!("plugin_groups.{}.enabled", self.id())
    }

    /// Its name, where plugins are listed.
    pub fn title(self) -> crate::words::Words {
        use crate::words;
        match self {
            Group::Essentials => words!(
                plugins_group_essentials = "Essentials",
                note = "A group of plugins: what a plain file manager does. A heading above plugins in the settings, and an answer of the question asked at first start."
            ),
            Group::Documents => words!(
                plugins_group_documents = "Documents and reading",
                note = "A group of plugins, a heading above them in the settings."
            ),
            Group::Media => words!(plugins_group_media = "Audio and video"),
            Group::MapsModels => words!(plugins_group_maps_models = "Maps, 3D and circuits"),
            Group::TagsNotes => words!(plugins_group_tags_notes = "Tags and notes"),
            Group::Remote => words!(plugins_group_remote = "Remote folders"),
            Group::Finding => words!(plugins_group_finding = "Finding and overview"),
            Group::Tools => words!(plugins_group_tools = "Power tools"),
        }
    }

    /// What it brings, said under its name.
    pub fn line(self) -> crate::words::Words {
        use crate::words;
        match self {
            Group::Essentials => words!(
                plugins_group_essentials_line = "Browse, search, copy, move, rename, trash and open files; archives; thumbnails of pictures",
                note = "What a group of plugins brings, under its name in the settings."
            ),
            Group::Documents => words!(
                plugins_group_documents_line = "Read PDFs, office files, books, comics, Markdown, tables, data files, emails and fonts in the preview panel, and print them"
            ),
            Group::Media => words!(
                plugins_group_media_line =
                    "Play music and films in the preview panel, with the desktop's media keys"
            ),
            Group::MapsModels => words!(
                plugins_group_maps_models_line =
                    "GPS tracks on maps, 3D models and prints, circuit boards"
            ),
            Group::TagsNotes => words!(
                plugins_group_tags_notes_line = "Tag, rate and comment files, as photo applications and TagSpaces do, and give folders icons of their own"
            ),
            Group::Remote => words!(
                plugins_group_remote_line = "Servers, cloud remotes, phones and cameras as folders"
            ),
            Group::Finding => words!(
                plugins_group_finding_line = "Jump to the folders you use, a timeline, disk usage, searches answered from an index"
            ),
            Group::Tools => words!(
                plugins_group_tools_line = "A terminal under the panes, commands and custom actions, bulk renaming, the shelf, Git, checksums, hexadecimal, smaller copies, Vim keys, agents and scripts"
            ),
        }
    }
}

/// What installs one of skwir's helpers where this copy came from
/// (ADR-041, amended 2026-11-28): the package of the Linux packages that
/// holds it, or the flag of Nix's package that builds it, as
/// `skwir_platform::packaged::installer` reads them. None is known in a
/// build from the source, or a bundle that carries every helper: the
/// helper is named itself.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Installer {
    /// A package of this system's (`skwir-documents`).
    Package(String),
    /// A flag of Nix's package (`withMermaid`).
    NixFlag(String),
}

/// An external tool a plugin relies on, with a probe for its presence.
#[derive(Clone)]
pub struct Requirement {
    /// Program or library name as the user would install it ("ffmpeg").
    pub name: String,
    /// What stops working without it, said where the settings show it.
    pub purpose: Words,
    /// `true` when the plugin is useless without it, `false` for a fallback.
    pub required: bool,
    /// Another way of the plugin's does the same where it is missing (a
    /// second PDF or `DjVu` engine, `MuPDF` beside the built-in books' one):
    /// its group says it lacks it only where the plugin names others and
    /// none is found (ADR-153, 8).
    pub alternative: bool,
    /// One of skwir's own helpers (`process::Worker::requirement`), which a
    /// package of skwir's brings: what a group says it lacks. A program of
    /// the system's that skwir uses where installed (`LibreOffice`, `ffmpeg`)
    /// is said on its plugin's row alone.
    pub helper: bool,
    /// Another of its plugin's requirements, by name, that this one is
    /// part of (a plugin set of the `GStreamer` the media helper plays
    /// with): listed only where that one is found, as whether it is there
    /// is not known otherwise.
    pub within: Option<String>,
    /// What installs it here, where a package or a flag can be named.
    pub installer: Option<Installer>,
    /// May touch the filesystem; call from a worker.
    pub probe: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl Requirement {
    pub fn new(
        name: &str,
        purpose: impl Into<Words>,
        probe: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        Requirement {
            name: name.into(),
            purpose: purpose.into(),
            required: false,
            alternative: false,
            helper: false,
            within: None,
            installer: None,
            probe: Arc::new(probe),
        }
    }

    /// A program looked up on `PATH`.
    pub fn program(name: &'static str, purpose: impl Into<Words>) -> Self {
        Self::new(name, purpose, move || on_path(name))
    }

    #[must_use]
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Another way of the plugin's does the same where it is missing.
    #[must_use]
    pub fn alternative(mut self) -> Self {
        self.alternative = true;
        self
    }

    /// One of skwir's own helpers, which a package of skwir's brings.
    #[must_use]
    pub fn helper(mut self) -> Self {
        self.helper = true;
        self
    }

    /// Part of what `requirement`, another of its plugin's, brings: listed
    /// only where that one is found.
    #[must_use]
    pub fn within(mut self, requirement: &str) -> Self {
        self.within = Some(requirement.to_owned());
        self
    }

    /// What installs it here, where one can be named.
    #[must_use]
    pub fn installed_by(mut self, installer: Option<Installer>) -> Self {
        self.installer = installer;
        self
    }
}

/// What a group lacks (ADR-153, 8): one of skwir's helpers not installed,
/// and what stops without it, said once whichever of its plugins need it;
/// or the engines of a plugin none of which is found, any one of which
/// would do.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Lack {
    /// The helper's name, as its package brings it; for a plugin's
    /// engines, each of them, one being enough.
    pub programs: Vec<String>,
    /// What stops without it, each plugin's words; for engines, their
    /// plugin's title.
    pub purposes: Vec<Words>,
    /// What installs them here, once each (a package holding two engines
    /// named once), where every one of them can be named; else none.
    pub installers: Vec<Installer>,
}

impl Lack {
    /// Whether any one of its programs would do (a plugin's engines).
    pub fn one_of(&self) -> bool {
        self.programs.len() > 1
    }
}

/// What `group` lacks, from its plugins' requirements as probed
/// (`PluginHost::probe_requirements`): each helper not found, but an
/// alternative where its plugin names others and one is found, or names
/// none (the plugin's own way does it). Where none of a plugin's engines
/// is found, they are one lack, any one of them doing. Whether the group
/// is on changes nothing: an off group says what it would lack.
pub fn lacks(group: Group, plugins: &[PluginInfo], probed: &[RequirementStatus]) -> Vec<Lack> {
    let of: std::collections::BTreeMap<&str, &PluginInfo> = plugins
        .iter()
        .filter(|plugin| plugin.group == Some(group))
        .map(|plugin| (plugin.id, plugin))
        .collect();
    let mut lacks: Vec<Lack> = Vec::new();
    // The plugins whose engines were said, once each.
    let mut engines_said = std::collections::BTreeSet::new();
    for status in probed
        .iter()
        .filter(|status| of.contains_key(status.plugin) && status.helper && !status.found)
    {
        let (programs, installers, purpose) = if status.alternative {
            let others: Vec<&RequirementStatus> = probed
                .iter()
                .filter(|other| other.plugin == status.plugin && other.alternative)
                .collect();
            if others.len() < 2
                || others.iter().any(|other| other.found)
                || !engines_said.insert(status.plugin)
            {
                continue;
            }
            let helpers: Vec<&&RequirementStatus> =
                others.iter().filter(|other| other.helper).collect();
            let programs: Vec<String> = helpers.iter().map(|other| other.name.clone()).collect();
            let mut installers: Vec<Installer> = Vec::new();
            for other in &helpers {
                match &other.installer {
                    Some(installer) if !installers.contains(installer) => {
                        installers.push(installer.clone());
                    }
                    Some(_) => {}
                    // One that cannot be named: the programs are.
                    None => {
                        installers.clear();
                        break;
                    }
                }
            }
            (programs, installers, of[status.plugin].title.clone())
        } else {
            (
                vec![status.name.clone()],
                status.installer.clone().into_iter().collect(),
                status.purpose.clone(),
            )
        };
        match lacks.iter_mut().find(|lack| lack.programs == programs) {
            Some(lack) => {
                if !lack
                    .purposes
                    .iter()
                    .any(|said| said.english() == purpose.english())
                {
                    lack.purposes.push(purpose);
                }
            }
            None => lacks.push(Lack {
                programs,
                purposes: vec![purpose],
                installers,
            }),
        }
    }
    lacks
}

/// A group as `plugins.groups` lists it.
#[derive(Clone, Debug, serde::Serialize)]
pub struct GroupInfo {
    pub id: Group,
    pub title: Words,
    pub line: Words,
    /// Its switch; `None` for Essentials, which has none.
    pub switch: Option<bool>,
    /// How many of its plugins are on, of how many.
    pub on: usize,
    pub of: usize,
    /// Whether the version running is the first to have it.
    pub new: bool,
    /// What it lacks; `None` where nothing was probed yet (asked on the
    /// window's thread, which never probes).
    pub lacks: Option<Vec<Lack>>,
}

/// Whether an executable called `program` is on `PATH`.
pub fn on_path(program: &str) -> bool {
    crate::os_path::find_program(program).is_some()
}

/// The outcome of probing one [`Requirement`].
// Each bool is what its requirement says, read as it is by a page and an
// agent: no state machine hides in them.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, serde::Serialize)]
pub struct RequirementStatus {
    pub plugin: &'static str,
    pub name: String,
    /// What stops working without it: said where the settings show it, in
    /// English to agents and scripts (ADR-139, 7); words describing the
    /// plugin, said in the reader's language while it is off too
    /// (`Words::describing`).
    pub purpose: Words,
    pub required: bool,
    /// As `Requirement::alternative` says.
    pub alternative: bool,
    /// As `Requirement::helper` says.
    pub helper: bool,
    /// As `Requirement::installer` says.
    pub installer: Option<Installer>,
    pub found: bool,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct AnswerArgs {
    /// `everything` or `essentials`.
    keep: Keep,
}

/// The question's answer `keep`, as its button runs it.
fn answer_with(keep: Keep) -> crate::command::Invocation {
    let keep = match keep {
        Keep::Everything => "everything",
        Keep::Essentials => "essentials",
    };
    crate::command::Invocation::with_args("plugins.answer", &serde_json::json!({ "keep": keep }))
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct SetGroupArgs {
    /// A group's id, as `plugins.list` gives it (`documents`, `media`…).
    group: Group,
    enabled: bool,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct SetEnabledArgs {
    /// Plugin id, as listed by `plugins.list`.
    id: String,
    enabled: bool,
}

/// Plugin management as commands, so the settings UI, the CLI and agents
/// share one surface. Lifecycle callbacks can block (a plugin joins its
/// threads on disable): with a window, the toggle runs on a worker, as a
/// plugin it stops may be the one whose connection asked (`settings.apply`
/// does the same). Without one (`skwir cmd`), it runs where it is asked
/// and answers once saved: the process may end as soon as it answers.
pub(crate) fn register(app: &App) {
    use crate::settings::SettingSpec;
    app.settings.declare(
        SettingSpec::toggle(
            LATER_KEY,
            crate::words!(
                plugins_later = "Turn on what later versions add",
                note = "A setting on the Plugins page: whether plugins and groups of plugins a later version of Skwir adds come on by themselves."
            ),
            (
                crate::words!(
                    plugins_later_description = "With this off, an update turns on nothing by itself; what it adds is marked New here."
                ),
                crate::words!(plugins_later_description_more = "Essentials always come."),
            ),
            true,
        )
        .page(crate::settings::page::PLUGINS),
    );
    app.settings.declare(SettingSpec::state(
        ASKED_KEY,
        crate::words!(plugins_asked = "Whether Skwir asked how much of it to use"),
        toml::Value::Boolean(false),
    ));
    app.settings.declare(SettingSpec::state(
        KNOWN_KEY,
        crate::words!(
            plugins_known =
                "The plugins and groups each start found, and the version that first found them"
        ),
        toml::Value::Table(toml::map::Map::new()),
    ));
    app.settings.declare(SettingSpec::state(
        SUGGESTED_KEY,
        crate::words!(plugins_suggested = "The plugins Skwir offered to turn on"),
        toml::Value::Array(Vec::new()),
    ));
    app.commands.register::<SetEnabledArgs, _>(
        "core", Topic::Skwir,
        "plugins.set_enabled",
        crate::words!(plugins_set_enabled = "Enable or disable a plugin"),
        crate::words!(
            plugins_set_enabled_description = "Tick a plugin on or off at runtime and remember the choice; it is on only while its group is too (`plugins.set_group`); with the window open, completion is signalled by a wake and `plugins.list`",
            note = "Read by agents and in F1's list of actions; `plugins.list` and `plugins.set_group` are actions' names. A plugin's tick is its own choice; a group of plugins has a switch of its own."
        ),
        |args, app| {
            anyhow::ensure!(
                app.plugins.list().iter().any(|p| p.id == args.id),
                crate::words!(
                    plugins_unknown = "unknown plugin: { $id }",
                    id = args.id.clone(),
                    note = "Said to an agent or a script: no plugin has this id (as written)."
                )
            );
            if !crate::scheduler::has_window() {
                app.plugins.set_enabled(&args.id, args.enabled, app);
                app.settings
                    .save()
                    .map_err(|error| anyhow::Error::new(not_saved(error)))?;
                return Ok(crate::command::Outcome::Done);
            }
            let weak = app.weak();
            app.scheduler.spawn(
                crate::scheduler::Priority::Normal,
                "plugin-toggle",
                app.lifetime().child(),
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.plugins.set_enabled(&args.id, args.enabled, &app);
                    if let Err(error) = app.settings.save() {
                        app.notify(crate::app::NotifyLevel::Error, not_saved(error));
                    }
                    app.wake();
                },
            );
            Ok(crate::command::Outcome::Done)
        },
    )
    // The Plugins page's switch: no list of actions runs it.
    .asked_only();
    app.commands.register::<SetGroupArgs, _>(
        "core",
        Topic::Skwir,
        "plugins.set_group",
        crate::words!(
            plugins_set_group = "Turn a group of plugins on or off",
            note = "Read by agents and in F1's list of actions: a group's switch on the Plugins page (ADR-153)."
        ),
        crate::words!(
            plugins_set_group_description = "Switch a group of plugins and remember the choice: its plugins ticked turn on with it, all of them off; each keeps its own tick"
        ),
        |args, app| {
            anyhow::ensure!(args.group.has_switch(), essentials_always());
            if !crate::scheduler::has_window() {
                app.plugins.set_group(args.group, args.enabled, app);
                app.settings
                    .save()
                    .map_err(|error| anyhow::Error::new(not_saved(error)))?;
                return Ok(crate::command::Outcome::Done);
            }
            let weak = app.weak();
            app.scheduler.spawn(
                crate::scheduler::Priority::Normal,
                "plugin-group",
                app.lifetime().child(),
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.plugins.set_group(args.group, args.enabled, &app);
                    if let Err(error) = app.settings.save() {
                        app.notify(crate::app::NotifyLevel::Error, not_saved(error));
                    }
                    app.wake();
                },
            );
            Ok(crate::command::Outcome::Done)
        },
    )
    // A heading's switch on the Plugins page: no list of actions runs it.
    .asked_only();
    let answer = app.commands.register::<AnswerArgs, _>(
        "core",
        Topic::Skwir,
        "plugins.answer",
        crate::words!(
            plugins_answer = "Answer how much of Skwir to use",
            note = "Read in F1's list of actions: the answer to the question Skwir asks once (ADR-153)."
        ),
        crate::words!(
            plugins_answer_description = "The answer to the question Skwir asks once: keep every group of plugins on, or only the essentials; what later versions add follows"
        ),
        |args, app| {
            if !crate::scheduler::has_window() {
                app.plugins.answer(args.keep, app);
                app.settings
                    .save()
                    .map_err(|error| anyhow::Error::new(not_saved(error)))?;
                return Ok(crate::command::Outcome::Done);
            }
            let weak = app.weak();
            app.scheduler.spawn(
                crate::scheduler::Priority::Normal,
                "plugins-answer",
                app.lifetime().child(),
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.plugins.answer(args.keep, &app);
                    if let Err(error) = app.settings.save() {
                        app.notify(crate::app::NotifyLevel::Error, not_saved(error));
                    }
                    if args.keep == Keep::Essentials {
                        app.notify_undoable(
                            crate::words!(
                                plugins_essentials_kept = "Everything but the essentials is off. Tags stay on your files, and a group turned on again comes back as it was.",
                                note = "Said once the user chose to keep only the essentials of Skwir: Undo turns everything back on."
                            ),
                            false,
                            answer_with(Keep::Everything),
                        );
                    }
                    app.wake();
                },
            );
            Ok(crate::command::Outcome::Done)
        },
    );
    // The question's buttons alone run it, the user's alone.
    answer.asked_only();
    answer.effect(crate::command::Effect::UserOnly);
    app.commands
        .register::<crate::command::NoArgs, _>(
            "core",
            Topic::Skwir,
            "plugins.list",
            crate::words!(plugins_list = "List plugins"),
            crate::words!(
                plugins_list_description = "Every plugin with its title, description, group, whether it is on (`enabled`: its own tick and its group's switch), its tick (`ticked`), its group's switch (`group_enabled`) and whether this version is the first to have it (`new`)",
                note = "Read by agents and in F1's list of actions: the words in backquotes are the fields of what it gives, as written."
            ),
            |_, app| {
                Ok(crate::command::Outcome::Value(serde_json::to_value(
                    app.plugins.list(),
                )?))
            },
        )
        .data();
    app.commands
        .register::<crate::command::NoArgs, _>(
            "core",
            Topic::Skwir,
            "plugins.groups",
            crate::words!(
                plugins_groups = "List groups of plugins",
                note = "Read by agents and in F1's list of actions (ADR-153)."
            ),
            crate::words!(
                plugins_groups_description = "Every group of plugins with its switch, how many of its plugins are on, whether it is new, and which of Skwir's helpers it lacks"
            ),
            |_, app| {
                // The window's thread never probes: what it lacks then is
                // the last probe's.
                let probe = !crate::scheduler::on_window_thread();
                Ok(crate::command::Outcome::Value(serde_json::to_value(
                    app.plugins.groups(app, probe),
                )?))
            },
        )
        .data();
}

/// Why Essentials is not switched: it has no switch (ADR-153, 2).
pub fn essentials_always() -> crate::words::Words {
    crate::words!(
        plugins_essentials_always = "Essentials has no switch: its plugins are always on",
        note = "Said to an agent, a script or a settings file's check that would switch the Essentials group of plugins off."
    )
}

/// Why a plugin turned on or off is not remembered: the settings could
/// not be saved, why after.
fn not_saved(error: anyhow::Error) -> crate::words::Words {
    crate::words!(
        plugins_not_saved = "The plugin choice was not saved: { $error }",
        error = error,
        note = "A plugin was turned on or off, but the settings could not be written: why follows."
    )
}

/// Whether what later versions add turns on (ADR-153, 3): a setting of
/// core's, on the Plugins page.
pub const LATER_KEY: &str = "core.later_plugins";

/// What the starts found of plugins and groups (ADR-153, 3): kept in the
/// state file, each with the version that first found it.
pub const KNOWN_KEY: &str = "core.plugins_known";

/// Whether the question of how much of Skwir to use was asked (ADR-153,
/// 5): kept in the state file, counted as it is shown.
pub const ASKED_KEY: &str = "core.plugins_asked";

/// Who asks the question (`App::ask_quietly`): no plugin's, so no plugin
/// turned off takes it back.
pub const QUESTION_OWNER: &str = "plugins";

/// The plugins offered so far (ADR-153, 11): their ids, kept in the state
/// file, each counted as its question is shown.
pub const SUGGESTED_KEY: &str = "core.plugins_suggested";

/// Who offers a plugin that is off: no plugin's, whose own gate is closed.
pub const SUGGESTION_OWNER: &str = "plugins.suggestion";

/// The plugins offered so far ([`SUGGESTED_KEY`]).
fn offered_before(app: &App) -> Vec<String> {
    app.settings.get(SUGGESTED_KEY).unwrap_or_default()
}

/// The answers to the question asked once (ADR-153, 6), but Choose…,
/// which opens the Plugins page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Keep {
    /// Every group on, and what later versions add.
    Everything,
    /// Every group off, and later versions turn nothing on.
    Essentials,
}

/// What the starts found: each plugin and group id with the version of
/// skwir that first found it, `""` for what was there when the record
/// began. Plugins from outside skwir are not in it (never New, never
/// decided).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Known {
    #[serde(default)]
    plugins: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    groups: std::collections::BTreeMap<String, String>,
}

impl Known {
    fn read(app: &App) -> Option<Known> {
        app.settings
            .stored::<toml::Value>(KNOWN_KEY)
            .and_then(|value| value.try_into().ok())
    }
}

/// How this start meets what later versions add (`PluginHost::take_stock`).
/// A start that takes stock: the window's, which writes and records what
/// it decides, or one without it, which decides in memory alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Window,
    Apart,
}

struct Stock {
    /// The version running.
    running: String,
    /// No record yet: everything there is known, nothing an addition.
    first: bool,
    /// Whether additions are decided: there is a record, and
    /// `core.later_plugins` is off.
    decides: bool,
    /// Whether a decision is written in the settings (`Settings::writable`,
    /// the window's start alone); where not (Home Manager's file, a start
    /// without the window), it is held in memory for this start and the
    /// addition left out of the record, decided again at each start until
    /// the window's can write it.
    keeps: bool,
    /// Which start it is: the window's alone keeps the record
    /// (`found_all`).
    start: Start,
    /// The record as read.
    known: Known,
    /// The record as this start leaves it.
    found: Known,
}

/// Summary of a plugin for settings UIs.
// Each bool is a fact of its own, which a page and an agent read as it is
// (`plugins.list`): no state machine hides in them.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, serde::Serialize)]
pub struct PluginInfo {
    pub id: &'static str,
    /// Its title and what it does: words describing it, said in the
    /// reader's language while it is off too (`Words::describing`).
    pub title: crate::words::Words,
    pub description: crate::words::Words,
    /// Its group (`None` for a plugin from outside skwir).
    pub group: Option<Group>,
    /// Whether it is on: its own tick and its group's switch both on.
    pub enabled: bool,
    /// Its own tick (`plugins.<id>.enabled`), kept while its group is off.
    pub ticked: bool,
    /// Whether its group's switch is on (always, for Essentials and a
    /// plugin from outside).
    pub group_enabled: bool,
    /// Whether the version running is the first to have it (ADR-153, 3).
    pub new: bool,
    /// Whether skwir comes with it on (`Plugin::enabled_by_default`).
    pub enabled_by_default: bool,
    /// What it may do (`Plugin::capabilities`).
    pub capabilities: crate::permissions::Capabilities,
    /// Where it comes from, for one from outside skwir.
    pub origin: Option<String>,
}

/// Whether `key` is a choice of plugins the plugin host follows: a
/// plugin's tick (`plugins.<id>.enabled`) or a group's switch
/// (`plugin_groups.<id>.enabled`, ADR-153). Neither is a declared setting.
pub fn is_choice_key(key: &str) -> bool {
    ["plugins.", "plugin_groups."].into_iter().any(|prefix| {
        key.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(".enabled"))
            .is_some_and(|id| !id.is_empty() && !id.contains('.'))
    })
}

/// A plugin as the host holds it.
// Its tick and its group's switch are what the settings say; whether it is
// on follows from both; New from the record: no state machine hides here.
#[allow(clippy::struct_excessive_bools)]
struct Held {
    plugin: Arc<dyn Plugin>,
    /// Its own tick, as the settings say it.
    ticked: bool,
    /// Its group's switch, as the settings say it.
    group_on: bool,
    /// Whether it is on: its tick and its group's switch.
    on: bool,
    /// Whether the version running is the first to have it.
    new: bool,
}

/// Holds the plugins and their enabled state: a plugin is on when its own
/// tick and its group's switch both are (ADR-153, 2).
#[derive(Default)]
pub struct PluginHost {
    plugins: RwLock<Vec<Held>>,
    /// Serializes lifecycle callbacks without holding registry/state locks.
    /// Callbacks must not recursively enable/disable plugins.
    lifecycle: parking_lot::Mutex<()>,
    /// Advances on every enable/disable/add.
    revision: std::sync::atomic::AtomicU64,
    /// What this start meets of later versions' additions, from
    /// `take_stock` (the window's start) or `take_stock_apart` (one
    /// without the window) to `found_all`.
    stock: parking_lot::Mutex<Option<Stock>>,
    /// The groups the version running is the first to have.
    new_groups: RwLock<std::collections::BTreeSet<Group>>,
    /// The ticks and switches (their keys) this start decided off where
    /// the settings could not keep the decision (ADR-153, 3, amended):
    /// off while the settings say nothing of them.
    unkept: RwLock<std::collections::BTreeSet<String>>,
    /// Whether this is the window's start (`take_stock`): it alone asks
    /// how much of Skwir to use.
    window_start: std::sync::atomic::AtomicBool,
    /// Serializes the question's checks, so two looks ask it once.
    asking: parking_lot::Mutex<()>,
    /// Whether this start is done with the question: asked, or found it
    /// is not to be asked. A look then reads nothing more.
    question_done: std::sync::atomic::AtomicBool,
    /// Whether this start asked it: one question of plugins a start.
    question_asked: std::sync::atomic::AtomicBool,
    /// Whether this start looked for what suggests a plugin.
    suggested: std::sync::atomic::AtomicBool,
    /// The plugin this start offered: held while one is checked and
    /// offered, or taken back, so a choice made meanwhile is seen.
    offered: parking_lot::Mutex<Option<&'static str>>,
    /// The last probe of the requirements, for what `plugins.groups` says
    /// on the window's thread.
    probed: parking_lot::Mutex<Option<Vec<RequirementStatus>>>,
}

impl PluginHost {
    fn setting_key(id: &str) -> String {
        format!("plugins.{id}.enabled")
    }

    /// A tick or a switch (`key`) as the settings say it, else off where
    /// this start decided it so in memory (`unkept`).
    fn chosen(&self, key: &str, app: &App) -> Option<bool> {
        app.settings
            .get::<bool>(key)
            .or_else(|| self.unkept.read().contains(key).then_some(false))
    }

    /// Whether `group`'s switch is on: as `plugin_groups.<id>.enabled`
    /// says (or this start decided in memory), else on. Essentials has no
    /// switch, nor has a plugin from outside skwir (`None`): always on.
    pub fn group_enabled(&self, group: Option<Group>, app: &App) -> bool {
        match group {
            Some(group) if group.has_switch() => {
                self.chosen(&group.switch_key(), app).unwrap_or(true)
            }
            _ => true,
        }
    }

    /// A plugin's own tick: as `plugins.<id>.enabled` says (or this start
    /// decided in memory), else as the plugin says
    /// (`Plugin::enabled_by_default`).
    fn ticked(&self, plugin: &dyn Plugin, app: &App) -> bool {
        self.chosen(&Self::setting_key(plugin.id()), app)
            .unwrap_or_else(|| plugin.enabled_by_default())
    }

    /// Add a plugin. It is on when its tick (`plugins.<id>.enabled` in the
    /// settings, or, with none, as it said under a former id, else
    /// `Plugin::enabled_by_default`) and its group's switch both are.
    pub fn add(&self, plugin: Arc<dyn Plugin>, app: &App) {
        let _lifecycle = self.lifecycle.lock();
        for former in plugin.former_ids() {
            app.settings
                .rename(&Self::setting_key(former), &Self::setting_key(plugin.id()));
        }
        let new = self.decide(plugin.as_ref(), app);
        let ticked = self.ticked(plugin.as_ref(), app);
        let group_on = self.group_enabled(plugin.group(), app);
        let on = ticked && group_on;
        app.registry.set_owner_enabled(plugin.id(), on);
        if on {
            crate::words::register_shipped(plugin.id(), plugin.crate_ident());
            plugin.register(app);
        }
        self.plugins.write().push(Held {
            plugin,
            ticked,
            group_on,
            on,
            new,
        });
        self.bump();
    }

    /// Take stock of what later versions add, before the window's start
    /// adds its plugins (ADR-153, 3): what the state file's record says
    /// was found before, and, for a group it does not name, a decision.
    /// The window's start alone writes the decision and keeps the record
    /// (`found_all`); a start without it decides alike, in memory
    /// ([`PluginHost::take_stock_apart`]). The start that first keeps the
    /// record (a new user's, or the first after the update that brings it)
    /// records everything as known, so nothing is an addition then. Where
    /// the settings cannot keep a decision (Home Manager's file, unless
    /// `mutableSettings`), it is made all the same, in memory: nothing is
    /// written, and the addition is left out of the record, to be decided
    /// again at the next start (New until one can write it).
    pub fn take_stock(&self, app: &App, running: &str) {
        self.stock_taken(app, running, Start::Window);
    }

    /// Take stock as a start without the window does (`skwir cmd` with no
    /// window running, `skwir view`, `skwir index`): later versions'
    /// additions decided as the window's start decides them (ADR-153, 3,
    /// amended), in memory alone, so that a script, a viewer and the
    /// window agree on which plugins are on: nothing is written in the
    /// settings, no record is kept, nothing is asked.
    pub fn take_stock_apart(&self, app: &App, running: &str) {
        self.stock_taken(app, running, Start::Apart);
    }

    fn stock_taken(&self, app: &App, running: &str, start: Start) {
        let window = start == Start::Window;
        let known = Known::read(app);
        let first = known.is_none();
        let known = known.unwrap_or_default();
        let decides = !first && !app.settings.get::<bool>(LATER_KEY).unwrap_or(true);
        let keeps = window && app.settings.writable();
        let mut found = Known {
            plugins: std::collections::BTreeMap::new(),
            groups: known.groups.clone(),
        };
        let mut new_groups = std::collections::BTreeSet::new();
        let mut unkept = std::collections::BTreeSet::new();
        for group in Group::ALL {
            let version = match known.groups.get(group.id()) {
                Some(version) => version.clone(),
                None if first => String::new(),
                None => {
                    // A group a later version adds: left off where the user
                    // said what later versions add stays off.
                    let switch = group.switch_key();
                    if decides && app.settings.stored::<bool>(&switch).is_none() {
                        if !keeps {
                            unkept.insert(switch);
                            new_groups.insert(group);
                            continue;
                        }
                        app.settings.set(&switch, toml::Value::Boolean(false));
                    }
                    running.to_owned()
                }
            };
            if !version.is_empty() && version == running {
                new_groups.insert(group);
            }
            found.groups.insert(group.id().to_owned(), version);
        }
        *self.new_groups.write() = new_groups;
        *self.unkept.write() = unkept;
        if window {
            self.window_start
                .store(true, std::sync::atomic::Ordering::Release);
        }
        *self.stock.lock() = Some(Stock {
            running: running.to_owned(),
            first,
            decides,
            keeps,
            start,
            known,
            found,
        });
    }

    /// What this start makes of `plugin`, as `take_stock` set it out: an
    /// addition (one the record does not name, under its id or a former
    /// one) in a group that is on, where later versions' additions stay
    /// off, is written unticked; one in a group that is off waits for its
    /// group; Essentials' come. Unticked where the settings cannot keep it:
    /// in memory, and left out of the record. Whether the version running
    /// is the first to have it. Nothing for a plugin from outside skwir.
    fn decide(&self, plugin: &dyn Plugin, app: &App) -> bool {
        let mut stock = self.stock.lock();
        let (Some(stock), Some(group)) = (stock.as_mut(), plugin.group()) else {
            return false;
        };
        let id = plugin.id();
        let known = stock.known.plugins.get(id).or_else(|| {
            plugin
                .former_ids()
                .iter()
                .find_map(|former| stock.known.plugins.get(*former))
        });
        let version = match known {
            Some(version) => version.clone(),
            None if stock.first => String::new(),
            None => {
                let tick = Self::setting_key(id);
                if stock.decides
                    && group.has_switch()
                    && plugin.enabled_by_default()
                    && self.group_enabled(Some(group), app)
                    && app.settings.stored::<bool>(&tick).is_none()
                {
                    if !stock.keeps {
                        self.unkept.write().insert(tick);
                        return true;
                    }
                    app.settings.set(&tick, toml::Value::Boolean(false));
                }
                stock.running.clone()
            }
        };
        let new = !version.is_empty() && version == stock.running;
        stock.found.plugins.insert(id.to_owned(), version);
        new
    }

    /// The window's start has added its plugins: the record keeps what it
    /// found (the plugins named before and not built in here kept, for
    /// another build), and what was decided is saved, on a worker. A start
    /// without the window (`take_stock_apart`) is done deciding: nothing
    /// is kept.
    pub fn found_all(&self, app: &App) {
        let Some(stock) = self
            .stock
            .lock()
            .take()
            .filter(|stock| stock.start == Start::Window)
        else {
            return;
        };
        let mut found = stock.found;
        for (id, version) in &stock.known.plugins {
            found
                .plugins
                .entry(id.clone())
                .or_insert_with(|| version.clone());
        }
        if Known::read(app).as_ref() == Some(&found) {
            return;
        }
        if let Ok(value) = toml::Value::try_from(&found) {
            app.settings.set(KNOWN_KEY, value);
        }
        let weak = app.weak();
        app.scheduler.spawn(
            crate::scheduler::Priority::Background,
            "plugins-known",
            app.lifetime().child(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                if let Err(error) = app.settings.save() {
                    tracing::warn!(%error, "what the plugins found was not saved");
                }
            },
        );
    }

    /// Whether the version running is the first to have `group`.
    pub fn group_is_new(&self, group: Group) -> bool {
        self.new_groups.read().contains(&group)
    }

    /// Ask once how much of Skwir to use (ADR-153, 5), at a look of a
    /// window of the user's own: where this is the window's start, the
    /// settings can keep the answer, they hold no choice of plugins (no
    /// tick, no switch, no `core.later_plugins`: a new user, or one who
    /// never chose), it was never asked (`core.plugins_asked`, in the
    /// state file), and there is something to choose. Asked once a start,
    /// in a toast that stays, and counted asked once a window draws it
    /// (`App::ask_quietly_counted`): queued behind another question and
    /// gone with its window unseen, it is asked again at the next start.
    /// On a worker; after the first look, a look reads nothing.
    pub fn ask_how_much(&self, app: &App) {
        use std::sync::atomic::Ordering;
        if self.question_done.load(Ordering::Acquire) {
            return;
        }
        let _asking = self.asking.lock();
        if self.question_done.load(Ordering::Acquire) {
            return;
        }
        let choosable = || {
            self.plugins
                .read()
                .iter()
                .any(|held| held.plugin.group().is_some_and(Group::has_switch))
        };
        let chose = || {
            ["plugins", "plugin_groups"].into_iter().any(|section| {
                app.settings
                    .stored::<toml::Table>(section)
                    .is_some_and(|table| !table.is_empty())
            }) || app.settings.stored::<bool>(LATER_KEY).is_some()
        };
        if !self.window_start.load(Ordering::Acquire)
            || app.settings.get::<bool>(ASKED_KEY).unwrap_or(false)
            || !app.settings.writable()
            || !choosable()
            || chose()
        {
            self.question_done.store(true, Ordering::Release);
            return;
        }
        // A look at another program's dialog: asked at the next look.
        if !app.looked_at_own() {
            return;
        }
        self.question_asked.store(true, Ordering::Release);
        self.question_done.store(true, Ordering::Release);
        let button = |label: crate::words::Words, command| crate::app::NotifyAction {
            label,
            command,
            answers: true,
        };
        app.ask_quietly_counted(
            QUESTION_OWNER,
            crate::words!(
                plugins_ask = "Skwir has many features, all on now. Keep them all, or start from the essentials? You can change this at any time in Settings › Plugins.",
                note = "Asked once, in a message that stays, of a new user and of one who never turned a plugin on or off (ADR-153). Settings › Plugins is the page's place, as the settings window names it."
            ),
            vec![
                button(
                    crate::words!(
                        plugins_ask_everything = "Keep everything",
                        note = "A button of the question asked once: every feature stays on."
                    ),
                    answer_with(Keep::Everything),
                ),
                button(
                    crate::words!(
                        plugins_ask_essentials = "Essentials only",
                        note = "A button of the question asked once: only a plain file manager's features stay on."
                    ),
                    answer_with(Keep::Essentials),
                ),
                button(
                    crate::words!(
                        plugins_ask_choose = "Choose…",
                        note = "A button of the question asked once: opens the settings' Plugins page."
                    ),
                    crate::command::Invocation::with_args(
                        "ui.settings",
                        &serde_json::json!({ "page": crate::settings::page::PLUGINS }),
                    ),
                ),
            ],
            // Drawn: counted asked, and kept so.
            |app| {
                app.settings.set(ASKED_KEY, toml::Value::Boolean(true));
                if let Err(error) = app.settings.save() {
                    tracing::warn!(%error, "the question asked was not counted");
                }
            },
        );
    }

    /// Have the plugins that are off look for what makes them worth offering
    /// (ADR-153, 11), at a look of a window of the user's own: once a start
    /// of the window's, which did not ask how much of Skwir to use. On a
    /// worker, after [`Self::ask_how_much`]; after the first, a look reads
    /// nothing.
    pub fn suggest(&self, app: &App) {
        use std::sync::atomic::Ordering;
        if self.suggested.load(Ordering::Acquire)
            || !self.question_done.load(Ordering::Acquire)
            || !app.looked_at_own()
            || self.suggested.swap(true, Ordering::AcqRel)
            || !self.window_start.load(Ordering::Acquire)
            || self.question_asked.load(Ordering::Acquire)
        {
            return;
        }
        let known = offered_before(app);
        let plugins: Vec<Arc<dyn Plugin>> = {
            let held = self.plugins.read();
            held.iter().map(|held| Arc::clone(&held.plugin)).collect()
        };
        for plugin in plugins {
            let id = plugin.id();
            if known.iter().any(|known| known == id) || !self.may_offer(id, app) {
                continue;
            }
            if let Some(Suggestion {
                question,
                accept,
                look,
            }) = plugin.suggested()
            {
                let found = Found {
                    app: app.weak(),
                    id,
                    question: question.describing(),
                    accept: accept.describing(),
                };
                look(app, found);
            }
        }
    }

    /// Whether plugin `id` may be offered: off, never ticked nor unticked by
    /// the user, its group on, where an update may bring something
    /// (`core.later_plugins`) and the settings can keep the answer.
    fn may_offer(&self, id: &str, app: &App) -> bool {
        let group = {
            let plugins = self.plugins.read();
            let Some(held) = plugins.iter().find(|held| held.plugin.id() == id) else {
                return false;
            };
            if held.ticked {
                return false;
            }
            held.plugin.group()
        };
        self.group_enabled(group, app)
            && app
                .settings
                .stored::<bool>(&Self::setting_key(id))
                .is_none()
            && app.settings.get::<bool>(LATER_KEY).unwrap_or(true)
            && app.settings.writable()
    }

    /// Offer the plugin of `found`, in a toast that stays: one a start,
    /// each once ever, counted once a window draws it. The others found
    /// wait for the next start.
    fn offer(&self, found: &Found, app: &App) {
        let mut offered = self.offered.lock();
        if offered.is_some() || !self.may_offer(found.id, app) {
            return;
        }
        *offered = Some(found.id);
        let id = found.id;
        app.ask_quietly_counted(
            SUGGESTION_OWNER,
            found.question.clone(),
            vec![crate::app::NotifyAction {
                label: found.accept.clone(),
                command: crate::command::Invocation::with_args(
                    "plugins.set_enabled",
                    &serde_json::json!({ "id": id, "enabled": true }),
                ),
                answers: true,
            }],
            move |app| {
                let mut known = offered_before(app);
                known.push(id.to_owned());
                let known = known.into_iter().map(toml::Value::String).collect();
                app.settings.set(SUGGESTED_KEY, toml::Value::Array(known));
                if let Err(error) = app.settings.save() {
                    tracing::warn!(%error, "the plugin offered was not counted");
                }
            },
        );
    }

    /// A choice of plugins was made: the plugin offered is offered no more
    /// where it is on now, or may not be.
    pub(crate) fn settle_offer(&self, app: &App) {
        let offered = self.offered.lock();
        if offered.is_some_and(|id| !self.may_offer(id, app)) {
            app.take_back_question(SUGGESTION_OWNER);
        }
    }

    /// The question's answer (ADR-153, 6): every group's switch and
    /// `core.later_plugins` written on, or off; no tick. Worker-only.
    pub fn answer(&self, keep: Keep, app: &App) {
        let on = keep == Keep::Everything;
        app.settings.set(LATER_KEY, toml::Value::Boolean(on));
        for group in Group::ALL.into_iter().filter(|group| group.has_switch()) {
            self.set_group(group, on, app);
        }
        app.take_back_question(QUESTION_OWNER);
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(std::sync::atomic::Ordering::Acquire)
    }

    fn bump(&self) {
        self.revision
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }

    /// Probe every requirement of enabled and disabled plugins alike.
    /// Worker-only: probes touch the filesystem.
    pub fn probe_requirements(&self) -> Vec<RequirementStatus> {
        let plugins: Vec<_> = self
            .plugins
            .read()
            .iter()
            .map(|held| Arc::clone(&held.plugin))
            .collect();
        let mut probed: Vec<RequirementStatus> = Vec::new();
        for plugin in &plugins {
            let id = plugin.id();
            let statuses: Vec<(Option<String>, RequirementStatus)> = plugin
                .requirements()
                .into_iter()
                .map(|r| {
                    let found = (r.probe)();
                    let status = RequirementStatus {
                        plugin: id,
                        name: r.name,
                        // Shown on its row, on or off: it describes it.
                        purpose: r.purpose.describing(),
                        required: r.required,
                        alternative: r.alternative,
                        helper: r.helper,
                        installer: r.installer,
                        found,
                    };
                    (r.within, status)
                })
                .collect();
            // A part of what another brings is said only where that one is
            // found: without the media helper, nothing is known of the sets.
            let found: std::collections::BTreeSet<String> = statuses
                .iter()
                .filter(|(_, status)| status.found)
                .map(|(_, status)| status.name.clone())
                .collect();
            probed.extend(
                statuses
                    .into_iter()
                    .filter(|(within, _)| within.as_ref().is_none_or(|of| found.contains(of)))
                    .map(|(_, status)| status),
            );
        }
        *self.probed.lock() = Some(probed.clone());
        probed
    }

    /// The groups as `plugins.groups` lists them: what each lacks from the
    /// last probe where `probe` is false (on the window's thread, which
    /// never probes), else probed now.
    pub fn groups(&self, app: &App, probe: bool) -> Vec<GroupInfo> {
        let plugins = self.list();
        let probed = if probe {
            Some(self.probe_requirements())
        } else {
            self.probed.lock().clone()
        };
        Group::ALL
            .into_iter()
            .map(|group| {
                let of: Vec<&PluginInfo> = plugins
                    .iter()
                    .filter(|plugin| plugin.group == Some(group))
                    .collect();
                GroupInfo {
                    id: group,
                    title: group.title().describing(),
                    line: group.line().describing(),
                    switch: group
                        .has_switch()
                        .then(|| self.group_enabled(Some(group), app)),
                    on: of.iter().filter(|plugin| plugin.enabled).count(),
                    of: of.len(),
                    new: self.group_is_new(group),
                    lacks: probed
                        .as_deref()
                        .map(|probed| lacks(group, &plugins, probed)),
                }
            })
            .collect()
    }

    /// Skwir ends: every plugin on is told ([`Plugin::on_quit`]).
    pub fn quit(&self, app: &App) {
        for plugin in self.on() {
            plugin.on_quit(app);
        }
    }

    /// The user's files open in another application, whose saves are put
    /// back while Skwir runs ([`Plugin::being_edited`]).
    pub fn being_edited(&self) -> Vec<std::path::PathBuf> {
        (self.on().iter())
            .flat_map(|plugin| plugin.being_edited())
            .collect()
    }

    /// End what [`PluginHost::being_edited`] names, as tasks begun before
    /// this returns ([`Plugin::end_edits`]).
    pub fn end_edits(&self, app: &App) {
        for plugin in self.on() {
            plugin.end_edits(app);
        }
    }

    /// Turn `plugin` on or off. The gate closes before the withdrawal, so a
    /// worker of the plugin that publishes in between cannot bring its
    /// items back; what a pane's filter keeps is the reader's there is now.
    /// Under the lifecycle lock.
    fn turn(plugin: &Arc<dyn Plugin>, on: bool, app: &App) {
        let id = plugin.id();
        app.registry.set_owner_enabled(id, on);
        let readers = app.registry.filter_readers.owners();
        if on {
            crate::words::register_shipped(id, plugin.crate_ident());
            plugin.register(app);
        } else {
            app.unregister_owner(id);
            plugin.on_disable(app);
        }
        if app.registry.filter_readers.owners() != readers {
            app.read_filters_again();
        }
    }

    /// Set a plugin's own tick at runtime, and persist it. It turns on or
    /// off only where that changes whether it is on: a tick changed while
    /// its group is off is kept, and counts once the group is on.
    pub fn set_enabled(&self, id: &str, enabled: bool, app: &App) -> bool {
        let _lifecycle = self.lifecycle.lock();
        let (plugin, turned) = {
            let mut plugins = self.plugins.write();
            let Some(held) = plugins.iter_mut().find(|held| held.plugin.id() == id) else {
                return false;
            };
            if held.ticked == enabled {
                drop(plugins);
                self.chosen_as_it_is(id, enabled, app);
                return true;
            }
            held.ticked = enabled;
            held.group_on = self.group_enabled(held.plugin.group(), app);
            let on = enabled && held.group_on;
            let turned = (on != held.on).then_some(on);
            held.on = on;
            (Arc::clone(&held.plugin), turned)
        };
        if let Some(on) = turned {
            Self::turn(&plugin, on, app);
        }
        let key = Self::setting_key(id);
        // The user's choice, over what this start decided in memory.
        self.unkept.write().remove(&key);
        app.settings.set(&key, toml::Value::Boolean(enabled));
        self.bump();
        // A choice made: the question of how much of Skwir is moot.
        app.take_back_question(QUESTION_OWNER);
        self.settle_offer(app);
        true
    }

    /// A plugin told to be as it is already, by its default: a choice too,
    /// kept, and the plugin offered no more (ADR-153, 11). Under the
    /// lifecycle lock.
    fn chosen_as_it_is(&self, id: &str, enabled: bool, app: &App) {
        let key = Self::setting_key(id);
        if app.settings.stored::<bool>(&key) == Some(enabled) {
            return;
        }
        self.unkept.write().remove(&key);
        app.settings.set(&key, toml::Value::Boolean(enabled));
        self.settle_offer(app);
    }

    /// Switch a group at runtime (`plugin_groups.<id>.enabled`), and
    /// persist it: its plugins ticked turn on with it, all of them off.
    /// Refused for Essentials, which has no switch.
    pub fn set_group(&self, group: Group, enabled: bool, app: &App) -> bool {
        if !group.has_switch() {
            return false;
        }
        let _lifecycle = self.lifecycle.lock();
        let key = group.switch_key();
        self.unkept.write().remove(&key);
        app.settings.set(&key, toml::Value::Boolean(enabled));
        self.settle_locked(app);
        self.bump();
        app.take_back_question(QUESTION_OWNER);
        self.settle_offer(app);
        true
    }

    /// Bring every plugin in line with the settings, as a hand edit or
    /// another skwir may have changed a tick or a switch (`is_choice_key`).
    /// Worker-only, as turning plugins on and off is.
    pub fn settle(&self, app: &App) {
        let _lifecycle = self.lifecycle.lock();
        self.settle_locked(app);
    }

    fn settle_locked(&self, app: &App) {
        let turned: Vec<(Arc<dyn Plugin>, bool)> = {
            let mut plugins = self.plugins.write();
            plugins
                .iter_mut()
                .filter_map(|held| {
                    held.ticked = self.ticked(held.plugin.as_ref(), app);
                    held.group_on = self.group_enabled(held.plugin.group(), app);
                    let on = held.ticked && held.group_on;
                    (on != held.on).then(|| {
                        held.on = on;
                        (Arc::clone(&held.plugin), on)
                    })
                })
                .collect()
        };
        for (plugin, on) in &turned {
            Self::turn(plugin, *on, app);
        }
        // A switch moved shows on the page even where no plugin turned.
        self.bump();
    }

    /// Worker-only: serialize refreshes against enable/disable so a late
    /// settings callback cannot restore a disabled plugin's contributions.
    pub fn settings_changed(&self, keys: &[String], app: &App) {
        let _lifecycle = self.lifecycle.lock();
        for plugin in self.on() {
            let owned: Vec<_> = keys
                .iter()
                .filter(|key| {
                    crate::settings::owner_of(key) == plugin.id()
                        || plugin.follows_settings().contains(&key.as_str())
                })
                .cloned()
                .collect();
            if !owned.is_empty() {
                plugin.on_settings_changed(app, &owned);
            }
        }
    }

    /// Worker-only: tell each enabled plugin that a window came to the
    /// front (`Plugin::on_looked_at`), serialized against enable and
    /// disable as `settings_changed` is.
    pub fn looked_at(&self, app: &App) {
        let _lifecycle = self.lifecycle.lock();
        for plugin in self.on() {
            plugin.on_looked_at(app);
        }
    }

    /// The plugins on, in the order they were added.
    fn on(&self) -> Vec<Arc<dyn Plugin>> {
        self.plugins
            .read()
            .iter()
            .filter(|held| held.on)
            .map(|held| Arc::clone(&held.plugin))
            .collect()
    }

    /// Whether the plugin is on: its tick and its group's switch.
    pub fn is_enabled(&self, id: &str) -> bool {
        self.plugins
            .read()
            .iter()
            .any(|held| held.plugin.id() == id && held.on)
    }

    /// Whether the plugin's own tick is on, whatever its group's switch.
    pub fn is_ticked(&self, id: &str) -> bool {
        self.plugins
            .read()
            .iter()
            .any(|held| held.plugin.id() == id && held.ticked)
    }

    /// Every plugin, on or off, as the Plugins page lists it: its words
    /// describe it (`Words::describing`), said in the reader's language
    /// whether its catalogs are registered or not.
    pub fn list(&self) -> Vec<PluginInfo> {
        self.plugins
            .read()
            .iter()
            .map(|held| {
                let p = &held.plugin;
                PluginInfo {
                    id: p.id(),
                    title: p.title().describing(),
                    description: p.description().describing(),
                    group: p.group(),
                    enabled: held.on,
                    ticked: held.ticked,
                    group_enabled: held.group_on,
                    new: held.new,
                    enabled_by_default: p.enabled_by_default(),
                    capabilities: p.capabilities(),
                    origin: p.origin(),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Group, Installer, PluginInfo, RequirementStatus, lacks};
    use crate::words::Words;

    fn plugin(id: &'static str, group: Group, enabled: bool) -> PluginInfo {
        PluginInfo {
            id,
            title: Words::as_written(id),
            description: Words::as_written(""),
            group: Some(group),
            enabled,
            ticked: true,
            group_enabled: enabled,
            new: false,
            enabled_by_default: true,
            capabilities: crate::permissions::Capabilities::NONE,
            origin: None,
        }
    }

    fn status(
        plugin: &'static str,
        name: &str,
        purpose: &str,
        (helper, alternative, found): (bool, bool, bool),
    ) -> RequirementStatus {
        RequirementStatus {
            plugin,
            name: name.to_owned(),
            purpose: Words::as_written(purpose.to_owned()),
            required: false,
            alternative,
            helper,
            installer: None,
            found,
        }
    }

    /// What a group lacks (ADR-153, 8): its plugins' helpers not found,
    /// each once with what stops; a system's program, an alternative
    /// another engine stands in for, or one beside the plugin's own way,
    /// never; another group's, never; whether the group is on, no matter.
    #[test]
    fn a_group_lacks_its_missing_helpers_once() {
        const HELPER: (bool, bool, bool) = (true, false, false);
        let plugins = [
            plugin("documents", Group::Documents, false),
            plugin("markdown", Group::Documents, false),
            plugin("books", Group::Documents, false),
            plugin("player", Group::Media, true),
        ];
        let probed = [
            // Two plugins needing one helper, one purpose said twice.
            status("markdown", "skwir-math-worker", "Formulas typeset", HELPER),
            status("books", "skwir-math-worker", "Formulas in books", HELPER),
            status("books", "skwir-math-worker", "Formulas in books", HELPER),
            status(
                "markdown",
                "skwir-mermaid-worker",
                "Mermaid diagrams",
                HELPER,
            ),
            // Engines one of which is found.
            status(
                "documents",
                "skwir-pdf-worker",
                "PDF with PDFium",
                (true, true, true),
            ),
            status(
                "documents",
                "skwir-poppler-worker",
                "PDF with Poppler",
                (true, true, false),
            ),
            // One engine beside the plugin's own way.
            status(
                "books",
                "skwir-mupdf-worker",
                "Books as pages",
                (true, true, false),
            ),
            // A program of the system's.
            status(
                "documents",
                "libreoffice",
                "Office pages",
                (false, false, false),
            ),
            status("player", "skwir-media-worker", "Playback", HELPER),
        ];
        let documents = lacks(Group::Documents, &plugins, &probed);
        let said: Vec<(String, Vec<String>)> = documents
            .iter()
            .map(|lack| {
                (
                    lack.programs.join(" "),
                    lack.purposes.iter().map(Words::english).collect(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                (
                    "skwir-math-worker".to_owned(),
                    vec![
                        "Formulas typeset".to_owned(),
                        "Formulas in books".to_owned()
                    ]
                ),
                (
                    "skwir-mermaid-worker".to_owned(),
                    vec!["Mermaid diagrams".to_owned()]
                ),
            ]
        );
        assert_eq!(lacks(Group::Media, &plugins, &probed).len(), 1);
        assert!(lacks(Group::Tools, &plugins, &probed).is_empty());

        // No engine found: one lack, any of them doing, said as their
        // plugin.
        let none = [
            status(
                "documents",
                "skwir-pdf-worker",
                "PDF with PDFium",
                (true, true, false),
            ),
            status(
                "documents",
                "skwir-poppler-worker",
                "PDF with Poppler",
                (true, true, false),
            ),
        ];
        let lacking = lacks(Group::Documents, &plugins, &none);
        assert_eq!(lacking.len(), 1, "{lacking:?}");
        assert!(lacking[0].one_of());
        assert_eq!(
            lacking[0].programs,
            ["skwir-pdf-worker", "skwir-poppler-worker"]
        );
        assert_eq!(
            lacking[0]
                .purposes
                .iter()
                .map(Words::english)
                .collect::<Vec<_>>(),
            ["documents"]
        );
    }

    /// What installs a lack's helpers, where packages or flags name them
    /// (ADR-041 amended): each once, a package holding two engines named
    /// once; none where one of a lack's programs cannot be named, as the
    /// programs then are.
    #[test]
    fn a_lack_names_what_installs_it_once() {
        let package = |name: &str| Some(Installer::Package(name.to_owned()));
        let with = |mut status: RequirementStatus, installer: Option<Installer>| {
            status.installer = installer;
            status
        };
        let plugins = [
            plugin("documents", Group::Documents, false),
            plugin("markdown", Group::Documents, false),
        ];
        let engines = |third: Option<Installer>| {
            [
                with(
                    status(
                        "documents",
                        "skwir-pdf-worker",
                        "PDFium",
                        (true, true, false),
                    ),
                    package("skwir-documents"),
                ),
                with(
                    status(
                        "documents",
                        "skwir-djvu-worker",
                        "djvu",
                        (true, true, false),
                    ),
                    package("skwir-documents"),
                ),
                with(
                    status(
                        "documents",
                        "skwir-poppler-worker",
                        "Poppler",
                        (true, true, false),
                    ),
                    third,
                ),
                with(
                    status(
                        "markdown",
                        "skwir-math-worker",
                        "Formulas",
                        (true, false, false),
                    ),
                    Some(Installer::NixFlag("withMath".to_owned())),
                ),
            ]
        };
        let named = lacks(
            Group::Documents,
            &plugins,
            &engines(package("skwir-poppler")),
        );
        assert_eq!(
            named
                .iter()
                .map(|lack| lack.installers.clone())
                .collect::<Vec<_>>(),
            [
                vec![
                    Installer::Package("skwir-documents".to_owned()),
                    Installer::Package("skwir-poppler".to_owned())
                ],
                vec![Installer::NixFlag("withMath".to_owned())],
            ]
        );
        let unnamed = lacks(Group::Documents, &plugins, &engines(None));
        assert!(unnamed[0].installers.is_empty(), "{unnamed:?}");
        assert_eq!(unnamed[0].programs.len(), 3);
    }

    /// A group's id is what settings, commands and packages name it by,
    /// and names it back.
    #[test]
    fn a_group_is_named_by_its_id() {
        for group in Group::ALL {
            assert_eq!(Group::parse(group.id()), Some(group));
            let json = serde_json::to_value(group).unwrap();
            assert_eq!(json, serde_json::Value::String(group.id().to_owned()));
            assert_eq!(
                group.switch_key(),
                format!("plugin_groups.{}.enabled", group.id())
            );
        }
        assert_eq!(Group::parse("previews"), None);
        assert!(!Group::Essentials.has_switch());
        assert!(Group::ALL[1..].iter().all(|group| group.has_switch()));
    }
}
