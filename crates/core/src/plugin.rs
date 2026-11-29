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
    fn on_settings_changed(&self, _app: &App, _keys: &[String]) {}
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
                plugins_group_tags_notes_line =
                    "Tag, rate and comment files, as photo applications and TagSpaces do"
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

/// An external tool a plugin relies on, with a probe for its presence.
#[derive(Clone)]
pub struct Requirement {
    /// Program or library name as the user would install it ("ffmpeg").
    pub name: String,
    /// What stops working without it, said where the settings show it.
    pub purpose: Words,
    /// `true` when the plugin is useless without it, `false` for a fallback.
    pub required: bool,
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
}

/// Whether an executable called `program` is on `PATH`.
pub fn on_path(program: &str) -> bool {
    crate::os_path::find_program(program).is_some()
}

/// The outcome of probing one [`Requirement`].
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
    pub found: bool,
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
    app.commands.register::<SetEnabledArgs, _>(
        "core", Topic::Skwir,
        "plugins.set_enabled",
        crate::words!(plugins_set_enabled = "Enable or disable a plugin"),
        crate::words!(
            plugins_set_enabled_description = "Toggle a plugin at runtime and remember the choice; with the window open, completion is signalled by a wake and `plugins.list`",
            note = "Read by agents and in F1's list of actions; `plugins.list` is an action's name."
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
    app.commands
        .register::<crate::command::NoArgs, _>(
            "core",
            Topic::Skwir,
            "plugins.list",
            crate::words!(plugins_list = "List plugins"),
            crate::words!(
                plugins_list_description =
                    "Every plugin with its title, description and enabled state"
            ),
            |_, app| {
                Ok(crate::command::Outcome::Value(serde_json::to_value(
                    app.plugins.list(),
                )?))
            },
        )
        .data();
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

/// Summary of a plugin for settings UIs.
#[derive(Clone, Debug, serde::Serialize)]
pub struct PluginInfo {
    pub id: &'static str,
    /// Its title and what it does: words describing it, said in the
    /// reader's language while it is off too (`Words::describing`).
    pub title: crate::words::Words,
    pub description: crate::words::Words,
    /// Its group (`None` for a plugin from outside skwir).
    pub group: Option<Group>,
    pub enabled: bool,
    /// Whether skwir comes with it on (`Plugin::enabled_by_default`).
    pub enabled_by_default: bool,
    /// What it may do (`Plugin::capabilities`).
    pub capabilities: crate::permissions::Capabilities,
    /// Where it comes from, for one from outside skwir.
    pub origin: Option<String>,
}

/// Holds the plugins and their enabled state.
#[derive(Default)]
pub struct PluginHost {
    plugins: RwLock<Vec<(Arc<dyn Plugin>, bool)>>,
    /// Serializes lifecycle callbacks without holding registry/state locks.
    /// Callbacks must not recursively enable/disable plugins.
    lifecycle: parking_lot::Mutex<()>,
    /// Advances on every enable/disable/add.
    revision: std::sync::atomic::AtomicU64,
}

impl PluginHost {
    fn setting_key(id: &str) -> String {
        format!("plugins.{id}.enabled")
    }

    /// Add a plugin. It is enabled as `plugins.<id>.enabled` says in the
    /// settings (or, with none, as it said under a former id), else as the
    /// plugin says (`Plugin::enabled_by_default`).
    pub fn add(&self, plugin: Arc<dyn Plugin>, app: &App) {
        let _lifecycle = self.lifecycle.lock();
        for former in plugin.former_ids() {
            app.settings
                .rename(&Self::setting_key(former), &Self::setting_key(plugin.id()));
        }
        let enabled = app
            .settings
            .get::<bool>(&Self::setting_key(plugin.id()))
            .unwrap_or_else(|| plugin.enabled_by_default());
        app.registry.set_owner_enabled(plugin.id(), enabled);
        if enabled {
            crate::words::register_shipped(plugin.id(), plugin.crate_ident());
            plugin.register(app);
        }
        self.plugins.write().push((plugin, enabled));
        self.bump();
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
            .map(|(plugin, _)| Arc::clone(plugin))
            .collect();
        plugins
            .iter()
            .flat_map(|plugin| {
                let id = plugin.id();
                plugin.requirements().into_iter().map(move |r| {
                    let found = (r.probe)();
                    RequirementStatus {
                        plugin: id,
                        name: r.name,
                        // Shown on its row, on or off: it describes it.
                        purpose: r.purpose.describing(),
                        required: r.required,
                        found,
                    }
                })
            })
            .collect()
    }

    /// Toggle at runtime. Persists the choice in settings.
    pub fn set_enabled(&self, id: &str, enabled: bool, app: &App) -> bool {
        let _lifecycle = self.lifecycle.lock();
        let plugin = {
            let mut plugins = self.plugins.write();
            let Some(slot) = plugins.iter_mut().find(|(p, _)| p.id() == id) else {
                return false;
            };
            if slot.1 == enabled {
                return true;
            }
            slot.1 = enabled;
            Arc::clone(&slot.0)
        };
        // The gate closes before the withdrawal, so a worker of the plugin
        // that publishes in between cannot bring its items back.
        app.registry.set_owner_enabled(id, enabled);
        let readers = app.registry.filter_readers.owners();
        if enabled {
            crate::words::register_shipped(id, plugin.crate_ident());
            plugin.register(app);
        } else {
            app.unregister_owner(id);
            plugin.on_disable(app);
        }
        // What a pane's filter keeps is the reader's there is now.
        if app.registry.filter_readers.owners() != readers {
            app.read_filters_again();
        }
        app.settings
            .set(&Self::setting_key(id), toml::Value::Boolean(enabled));
        self.bump();
        true
    }

    /// Worker-only: serialize refreshes against enable/disable so a late
    /// settings callback cannot restore a disabled plugin's contributions.
    pub fn settings_changed(&self, keys: &[String], app: &App) {
        let _lifecycle = self.lifecycle.lock();
        let plugins: Vec<_> = self
            .plugins
            .read()
            .iter()
            .filter(|(_, enabled)| *enabled)
            .map(|(plugin, _)| Arc::clone(plugin))
            .collect();
        for plugin in plugins {
            let owned: Vec<_> = keys
                .iter()
                .filter(|key| crate::settings::owner_of(key) == plugin.id())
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
        let plugins: Vec<_> = self
            .plugins
            .read()
            .iter()
            .filter(|(_, enabled)| *enabled)
            .map(|(plugin, _)| Arc::clone(plugin))
            .collect();
        for plugin in plugins {
            plugin.on_looked_at(app);
        }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.plugins.read().iter().any(|(p, e)| p.id() == id && *e)
    }

    /// Every plugin, on or off, as the Plugins page lists it: its words
    /// describe it (`Words::describing`), said in the reader's language
    /// whether its catalogs are registered or not.
    pub fn list(&self) -> Vec<PluginInfo> {
        self.plugins
            .read()
            .iter()
            .map(|(p, e)| PluginInfo {
                id: p.id(),
                title: p.title().describing(),
                description: p.description().describing(),
                group: p.group(),
                enabled: *e,
                enabled_by_default: p.enabled_by_default(),
                capabilities: p.capabilities(),
                origin: p.origin(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Group;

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
