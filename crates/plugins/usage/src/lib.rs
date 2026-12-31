//! Cached disk usage, owned by a lazy worker. Commands never perform filesystem I/O.
//! Directory breakdowns are cached separately from the treemap presentation;
//! per-directory watches invalidate changed branches and their ancestors.
//! Statuses live only as long as their request: navigation, pane close and
//! `usage.release` drop them.

mod marks;
mod worker;

pub use marks::{Kinds, Reclaim};

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use skwir_core::app::{App, PaneArg};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::location::Location;
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::ViewSpec;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;

const ID: &str = "usage";

/// One directory breakdown. Children are shallow; their own breakdowns are cached separately.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Node {
    pub id: Option<skwir_core::EntryId>,
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    /// Totals are lower bounds while scanning or when entries could not be read.
    #[serde(default)]
    pub incomplete: bool,
    pub size: u64,
    /// Allocated bytes reported by stat (not exclusive physical ownership of shared extents).
    pub alloc: u64,
    pub files: u64,
    pub dirs: u64,
    /// The newest change in it, itself included (a folder changes as
    /// its entries come and go), in seconds since 1970; 0 when unknown.
    #[serde(default)]
    pub modified: i64,
    /// A file's kind, as its name says (`marks::Types`).
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub kind: Option<skwir_platform::mime::Kind>,
    /// What an entry that is no folder is itself, as its stat says (a
    /// file, a link, a pipe): what the view lends the pane it as
    /// (ADR-116), so a pipe is never taken for a file to read. `None` for
    /// a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_kind: Option<skwir_core::entry::EntryKind>,
    /// A folder's allocated bytes by the kinds of the files in it.
    #[serde(default)]
    #[schemars(with = "std::collections::BTreeMap<String, u64>")]
    pub kinds: Kinds,
    /// Whether the room it takes can be had back as a whole: a cache, a trash.
    #[serde(default)]
    pub reclaim: Option<Reclaim>,
    /// Allocated bytes in it that caches and trashes hold.
    #[serde(default)]
    pub reclaimable: u64,
    pub children: Vec<Node>,
    pub other_alloc: u64,
    pub other_size: u64,
    pub other_count: u64,
    #[serde(default)]
    pub other_incomplete: u64,
    /// The files under the other items, and their newest change.
    #[serde(default)]
    pub other_files: u64,
    #[serde(default)]
    pub other_modified: i64,
    /// A file's number of links (`st_nlink`): one with several is counted
    /// once where they meet, and its other names are said. 0 for a folder.
    #[serde(default)]
    pub nlink: u64,
    /// Of a folder: what the files in it with names outside it take on
    /// disk, which deleting it would not free (ADR-049).
    #[serde(default)]
    pub shared: u64,
    /// Of a folder: the files with several links found under it whose
    /// other links may be outside it, so that a folder above holding
    /// more of them counts each once (`worker::add_contents`). Not sent.
    #[serde(skip)]
    pub links: Arc<Links>,
}

/// Files with several links, by identity, each with how many of its links
/// were found and what it weighs. A file whose links were all found is
/// dropped: no folder above can find it again.
#[derive(Clone, Debug, Default)]
pub struct Links(pub(crate) HashMap<skwir_core::FileId, Linked>);

impl Links {
    /// What the files held take on disk: their names found are not all
    /// their names, so deleting what holds them frees none of it.
    pub(crate) fn shared(&self) -> u64 {
        self.0.values().map(|l| l.alloc).sum()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Linked {
    pub(crate) found: u64,
    pub(crate) nlink: u64,
    pub(crate) size: u64,
    pub(crate) alloc: u64,
    pub(crate) kind: Option<skwir_platform::mime::Kind>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Status {
    pub root: Option<PathBuf>,
    pub scanning: bool,
    /// Delayed progress indication; quick cache lookups and scans stay quiet.
    pub updating: bool,
    pub files: u64,
    pub dirs: u64,
    pub alloc: u64,
    pub size: u64,
    pub elapsed_ms: u64,
    pub tree: Option<Node>,
    /// Why the measure is missing or partial, as data (`Words::to_data`):
    /// the window says it where it draws it, in its language as it stands;
    /// an agent reads its English.
    #[serde(default, with = "skwir_core::words::data::optional")]
    #[schemars(with = "Option<Words>")]
    pub error: Option<Words>,
    /// True when recursive monitoring is unavailable; periodic revalidation is used.
    pub stale: bool,
    /// Directories actually read for this request (zero on a cache hit).
    pub scanned_dirs: u64,
    pub generation: u64,
    /// A finished scan supplied the displayed tree. This is separate from
    /// `Node::incomplete`: an unreadable subtree can leave a finished result partial.
    #[serde(skip)]
    snapshot: SnapshotKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SnapshotKind {
    #[default]
    Progressive,
    Finished,
}

struct Request {
    pane: PaneId,
    path: PathBuf,
    force: bool,
    generation: u64,
    cancel: CancelToken,
}

enum Message {
    Scan(Request),
    Release(PaneId),
    /// The pane's tab is hidden: what it measured is kept a while.
    Hidden(PaneId),
    /// Shown again, measuring the same folder: nothing is measured anew.
    Shown(PaneId),
    Changed,
    /// A window came to the front: what is asked only while someone
    /// looks (the journals of the indexes breakdowns came from) is asked
    /// now, not at the worker's next wake.
    LookedAt,
}

struct Shared {
    statuses: Mutex<HashMap<PaneId, Status>>,
    revision: Arc<AtomicU64>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// What asks the names indexes for a folder's totals (ADR-150, D3).
    app: std::sync::Weak<App>,
}
impl Shared {
    fn changed(&self) {
        self.revision.fetch_add(1, Ordering::Release);
        (self.wake)();
    }
}

struct Runtime {
    tx: crossbeam_channel::Sender<Message>,
    shared: Arc<Shared>,
    cancel: CancelToken,
    requests: HashMap<PaneId, CancelToken>,
    generation: u64,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[derive(Default)]
pub struct UsagePlugin {
    runtime: Arc<Mutex<Option<Runtime>>>,
    revision: Arc<AtomicU64>,
}

impl UsagePlugin {
    /// Say, for `pane` showing the remote folder `path`, that it is
    /// measured once asked.
    fn wait_to_be_asked(&self, app: &App, pane: PaneId, path: PathBuf) -> anyhow::Result<()> {
        let mut runtime = self.runtime.lock();
        Self::ensure_runtime(app, &mut runtime, &self.revision)?;
        let r = runtime.as_mut().expect("runtime started");
        if let Some(previous) = r.requests.remove(&pane) {
            previous.cancel();
        }
        r.shared
            .statuses
            .lock()
            .insert(pane, Status::not_measured(path));
        r.shared.changed();
        Ok(())
    }

    /// The worker that measures, started on the first request.
    fn ensure_runtime(
        app: &App,
        runtime: &mut Option<Runtime>,
        revision: &Arc<AtomicU64>,
    ) -> anyhow::Result<()> {
        if runtime.is_none() {
            let (tx, rx) = crossbeam_channel::unbounded();
            let shared = Arc::new(Shared {
                statuses: Mutex::new(HashMap::new()),
                revision: Arc::clone(revision),
                wake: app.waker_handle(),
                app: app.weak(),
            });
            let cancel = app.lifetime().child();
            let worker_shared = Arc::clone(&shared);
            let worker_cancel = cancel.clone();
            let worker_tx = tx.clone();
            std::thread::Builder::new()
                .name("skwir-usage".into())
                .spawn(move || {
                    worker::run(&rx, worker_tx, worker_shared, &worker_cancel);
                })?;
            *runtime = Some(Runtime {
                tx,
                shared,
                cancel,
                requests: HashMap::new(),
                generation: 0,
            });
        }
        Ok(())
    }
}

/// Whether `path` is on a remote, which is measured only once asked.
fn on_a_network(path: &std::path::Path) -> bool {
    #[cfg(all(test, target_os = "linux"))]
    if (tests::PRETENDED_REMOTE.lock().as_ref()).is_some_and(|point| path.starts_with(point)) {
        return true;
    }
    skwir_core::fs::reach::of(path).is_some()
}

impl Status {
    /// A remote folder not measured until asked.
    fn not_measured(root: PathBuf) -> Status {
        Status {
            root: Some(root),
            error: Some(words!(
                usage_network_folder = "A network folder: Refresh (F5) measures it, reading every folder of it across the network",
                note = "Said in the Usage view of a folder on a server, measured only when asked."
            )),
            ..Status::default()
        }
    }
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ScanArgs {
    /// The folder; the pane's own when omitted.
    pub path: Option<PathArg>,
    pub pane: Option<PaneId>,
    /// Ignore cached sizes in this subtree (manual Refresh).
    #[serde(default)]
    pub force: bool,
}

impl UsagePlugin {
    fn start(&self, app: &App, pane: PaneId, path: PathBuf, force: bool) -> anyhow::Result<()> {
        // Shown again on the folder it still measures, or measured (its tab
        // hidden, then shown): kept as it stands, its scan going on. Asked
        // first: a network folder measured once asked is not to be asked
        // again.
        if !force
            && let Some(r) = self.runtime.lock().as_ref()
            && r.requests
                .get(&pane)
                .is_some_and(|token| !token.is_cancelled())
            && r.shared
                .statuses
                .lock()
                .get(&pane)
                .is_some_and(|s| s.root.as_ref() == Some(&path))
        {
            r.tx.send(Message::Shown(pane))?;
            return Ok(());
        }
        // A remote folder is measured when asked (Refresh), never as it is
        // shown: every folder of it would be read across the network
        // (ADR-077).
        if !force && on_a_network(&path) {
            return self.wait_to_be_asked(app, pane, path);
        }
        // Through its tab's sleep, which ends `location_lifetime`: what it
        // measured stays while the pane shows that folder (ADR-166, 4,
        // amended).
        let (shown_lifetime, open_panes) = {
            let ws = app.workspace.read();
            let lifetime = ws
                .pane(pane)
                .ok_or_else(|| anyhow::anyhow!(words!(usage_no_pane = "no such pane")))?
                .shown_lifetime();
            let open: HashSet<PaneId> = ws.panes().iter().map(|p| p.id).collect();
            (lifetime, open)
        };
        let mut runtime = self.runtime.lock();
        Self::ensure_runtime(app, &mut runtime, &self.revision)?;
        let r = runtime.as_mut().expect("runtime started");
        let cancel = r.cancel.linked(&shown_lifetime);
        r.requests.retain(|_, token| !token.is_cancelled());
        if let Some(previous) = r.requests.insert(pane, cancel.clone()) {
            previous.cancel();
        }
        r.generation += 1;
        let generation = r.generation;
        {
            let mut statuses = r.shared.statuses.lock();
            // A pane closed after `usage.cancel` left its status behind.
            statuses.retain(|p, _| open_panes.contains(p));
            let s = statuses.entry(pane).or_default();
            if s.root.as_ref() != Some(&path) {
                *s = Status::default();
            }
            s.root = Some(path.clone());
            s.scanning = true;
            s.updating = false;
            s.generation = generation;
        }
        r.tx.send(Message::Scan(Request {
            pane,
            path,
            force,
            generation,
            cancel,
        }))?;
        let shared = Arc::clone(&r.shared);
        drop(runtime);
        shared.changed();
        Ok(())
    }
}

impl Plugin for UsagePlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(usage_plugin_title = "Disk usage")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            usage_plugin_description = "Browse folder sizes in a treemap with live updates"
        )
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Finding)
    }
    fn register(&self, app: &App) {
        app.registry.views.add(
            ID,
            ViewSpec::named(
                ID,
                words!(
                    usage_view = "Usage",
                    note = "The view that shows what each folder takes on disk, among the views (List, Grid…)."
                ),
                "usage",
                Arc::clone(&self.revision),
            )
            .lens(),
        );
        let this = Arc::new(Self {
            runtime: Arc::clone(&self.runtime),
            revision: Arc::clone(&self.revision),
        });
        let t = Arc::clone(&this);
        app.commands.register::<ScanArgs, _>(
            ID, Topic::View,
            "usage.scan",
            words!(usage_scan = "Scan disk usage"),
            words!(
                usage_scan_description = "Show cached directory sizes, computing missing or changed branches in the background",
                note = "Read by agents and in F1's list of actions."
            ),
            move |a, app| {
                let pane = app.pane_or_active(a.pane);
                let path = match a.path {
                    Some(path) => Location::parse_os(path.as_os_str()).path(),
                    None => app.pane_dir(pane).ok(),
                }
                .ok_or_else(|| {
                    anyhow::anyhow!(words!(
                        usage_needs_folder = "disk usage needs a filesystem directory"
                    ))
                })?;
                t.start(app, pane, path, a.force)?;
                Ok(Outcome::Done)
            },
        )
        // Usage's own, a lens a window answering another program's dialog
        // does not offer (ADR-144, 1).
        .not_in_dialogs()
        .shows();
        let t = Arc::clone(&this);
        app.commands
            .register::<PaneArg, _>(
                ID,
                Topic::View,
                "usage.status",
                words!(usage_status = "Disk usage status"),
                words!(usage_status_description = "The selected pane's latest size breakdown"),
                move |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    let status = t
                        .runtime
                        .lock()
                        .as_ref()
                        .filter(|r| !r.requests.get(&pane).is_some_and(CancelToken::is_cancelled))
                        .and_then(|r| r.shared.statuses.lock().get(&pane).cloned())
                        .unwrap_or_default();
                    Ok(Outcome::Value(serde_json::to_value(status)?))
                },
            )
            .data();
        for (name, title, release) in [
            (
                "usage.cancel",
                words!(usage_cancel = "Cancel disk usage scan"),
                false,
            ),
            (
                "usage.release",
                words!(usage_release = "Release disk usage view"),
                true,
            ),
        ] {
            let t = Arc::clone(&this);
            app.commands
                .register::<PaneArg, _>(ID, Topic::View, name, title.clone(), title, move |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    let shared = {
                        let mut runtime = t.runtime.lock();
                        if let Some(r) = runtime.as_mut() {
                            if let Some(cancel) = r.requests.remove(&pane) {
                                cancel.cancel();
                            }
                            if release {
                                r.shared.statuses.lock().remove(&pane);
                            } else if let Some(s) = r.shared.statuses.lock().get_mut(&pane) {
                                s.scanning = false;
                                s.updating = false;
                                s.error = Some(words!(
                                    usage_cancelled = "Scan cancelled",
                                    note = "Said in the Usage view once its measuring was stopped."
                                ));
                            }
                            let _ = r.tx.send(Message::Release(pane));
                            Some(Arc::clone(&r.shared))
                        } else {
                            None
                        }
                    };
                    if let Some(shared) = shared {
                        shared.changed();
                    }
                    Ok(Outcome::Done)
                })
                .not_in_dialogs()
                .shows();
        }
        // A tab hidden keeps what its pane measured, its scan going on, for
        // as long as a search left is kept (ADR-166, 4, amended): shown
        // again on that folder, `usage.scan` finds it as it stands.
        let t = Arc::clone(&this);
        app.commands
            .register::<PaneArg, _>(
                ID,
                Topic::View,
                "usage.hide",
                words!(usage_hide = "Keep disk usage while hidden"),
                words!(
                    usage_hide_description =
                        "Keep what the pane measured while its tab is hidden, for ten minutes",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    if let Some(r) = t.runtime.lock().as_ref() {
                        let _ = r.tx.send(Message::Hidden(pane));
                    }
                    Ok(Outcome::Done)
                },
            )
            .not_in_dialogs()
            .shows();
        app.registry.keymap.add(
            ID,
            skwir_core::registry::KeyBinding {
                // Beside the built-in views' Ctrl+1, 2 and 3. Not Ctrl+Shift+U:
                // GTK and IBus take it for typing a character by its code.
                keys: "ctrl-4".into(),
                command: Invocation::with_args("ui.view", &serde_json::json!({"id": ID})),
                when: None,
            },
        );
        app.registry.keymap.add(
            ID,
            skwir_core::registry::KeyBinding {
                keys: "ctrl-r".into(),
                command: Invocation::new("ui.usage_refresh"),
                when: Some("pane usage".into()),
            },
        );
        // Refresh's other key, as everywhere else; the pane's binding is
        // deeper than the window's, so this one wins in the Usage view.
        app.registry.keymap.add(
            ID,
            skwir_core::registry::KeyBinding {
                keys: "f5".into(),
                command: Invocation::new("ui.usage_refresh"),
                when: Some("pane usage".into()),
            },
        );
        app.registry.menus.add(
            ID,
            skwir_core::registry::MenuItem {
                menu: "context".into(),
                title: words!(
                    usage_menu = "Usage view",
                    note = "A context menu's item: shows the folder in the Usage view."
                ),
                command: Invocation::with_args("ui.view", &serde_json::json!({"id": ID})),
                when: Some("empty folder".into()),
                order: 430,
                icon: Some("usage".into()),
                submenu: None,
                checked: None,
                choice: None,
                color: None,
                same: None,
            },
        );
    }
    fn on_looked_at(&self, _app: &App) {
        if let Some(r) = self.runtime.lock().as_ref() {
            let _ = r.tx.send(Message::LookedAt);
        }
    }
    fn on_disable(&self, app: &App) {
        self.runtime.lock().take();
        self.revision.fetch_add(1, Ordering::Release);
        app.wake();
    }
}

// Usage reads Unix's metadata alone so far (ADR-035).
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// A folder said to be on a remote, for a test's process.
    #[cfg(target_os = "linux")]
    pub(super) static PRETENDED_REMOTE: Mutex<Option<PathBuf>> = Mutex::new(None);

    fn status(app: &App, pane: PaneId) -> Status {
        let Outcome::Value(value) = app
            .dispatch(&Invocation::with_args(
                "usage.status",
                &serde_json::json!({"pane":pane}),
            ))
            .unwrap()
        else {
            panic!()
        };
        serde_json::from_value(value).unwrap()
    }
    fn wait(app: &App, pane: PaneId, accept: impl Fn(&Status) -> bool) -> Status {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let s = status(app, pane);
            if !s.scanning && accept(&s) {
                return s;
            }
            assert!(Instant::now() < deadline, "usage did not converge: {s:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn scan(app: &App, pane: PaneId, path: &Path, force: bool) -> Status {
        app.dispatch(&Invocation::with_args(
            "usage.scan",
            &serde_json::json!({"pane":pane,"path":path,"force":force}),
        ))
        .unwrap();
        wait(app, pane, |s| s.root.as_deref() == Some(path))
    }
    fn setup() -> (tempfile::TempDir, Arc<App>, Arc<UsagePlugin>, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Example's été");
        std::fs::create_dir(&root).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("config"))).unwrap();
        let plugin = Arc::new(UsagePlugin::default());
        app.plugins.add(plugin.clone(), &app);
        (tmp, app, plugin, root)
    }
    #[test]
    fn navigation_back_and_pane_close_cancel_only_their_location_requests() {
        let (_tmp, app, plugin, root) = setup();
        let next = root.join("Next folder");
        std::fs::create_dir(&next).unwrap();
        let pane = app.workspace.read().active_id();
        let other = app.workspace.write().add_pane();
        let scan_token = |pane| {
            app.dispatch(&Invocation::with_args(
                "usage.scan",
                &serde_json::json!({"path":root,"pane":pane}),
            ))
            .unwrap();
            plugin.runtime.lock().as_ref().unwrap().requests[&pane].clone()
        };
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        let first = scan_token(pane);
        let sibling = scan_token(other);
        app.dispatch(&Invocation::with_args(
            "navigate",
            &serde_json::json!({"location":next,"pane":pane}),
        ))
        .unwrap();
        assert!(first.is_cancelled());
        assert!(!sibling.is_cancelled());
        assert!(!status(&app, pane).scanning);
        let second = scan_token(pane);
        app.dispatch(&Invocation::with_args(
            "back",
            &serde_json::json!({"pane":pane}),
        ))
        .unwrap();
        assert!(second.is_cancelled());
        let third = scan_token(pane);
        assert!(app.workspace.write().close_pane(pane));
        assert!(third.is_cancelled());
        assert!(!sibling.is_cancelled());
    }

    /// What a pane measured goes on through its tab's sleep, and shown
    /// again on that folder it is kept as it stands, measured anew by
    /// nothing (ADR-166, 4, amended; #62).
    #[test]
    fn a_sleeping_tab_keeps_what_it_measured() {
        let (_tmp, app, plugin, root) = setup();
        std::fs::create_dir(root.join("dossier ü")).unwrap();
        std::fs::write(root.join("dossier ü/note 'a'"), b"hello").unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        let first = scan(&app, pane, &root, false);
        let token = plugin.runtime.lock().as_ref().unwrap().requests[&pane].clone();
        let generation = first.generation;
        app.dispatch(&Invocation::new("tab.new")).unwrap();
        assert!(app.workspace.read().pane(pane).unwrap().is_dormant());
        app.dispatch(&Invocation::with_args(
            "usage.hide",
            &serde_json::json!({ "pane": pane }),
        ))
        .unwrap();
        assert!(!token.is_cancelled(), "its tab's sleep ends no measuring");
        app.dispatch(&Invocation::with_args(
            "tab.select",
            &serde_json::json!({ "index": 0 }),
        ))
        .unwrap();
        let again = scan(&app, pane, &root, false);
        assert_eq!(again.generation, generation, "nothing measured anew");
        assert_eq!(again.size, 5);
        assert!(!token.is_cancelled());
    }

    /// A network folder's measure, made once asked, is a sleeping tab's
    /// too: shown again, it is there, not to be asked for anew.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_sleeping_tab_keeps_a_network_folder_s_measure() {
        let (_tmp, app, plugin, root) = setup();
        std::fs::write(root.join("note 'a' ü"), b"hello").unwrap();
        *PRETENDED_REMOTE.lock() = Some(root.clone());
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert!(
            scan(&app, pane, &root, false).error.is_some(),
            "never unasked on a network"
        );
        let asked = scan(&app, pane, &root, true);
        assert_eq!(asked.size, 5);
        let token = plugin.runtime.lock().as_ref().unwrap().requests[&pane].clone();
        app.dispatch(&Invocation::new("tab.new")).unwrap();
        app.dispatch(&Invocation::with_args(
            "usage.hide",
            &serde_json::json!({ "pane": pane }),
        ))
        .unwrap();
        app.dispatch(&Invocation::with_args(
            "tab.select",
            &serde_json::json!({ "index": 0 }),
        ))
        .unwrap();
        let again = scan(&app, pane, &root, false);
        assert!(again.error.is_none(), "kept as measured");
        assert_eq!((again.size, again.generation), (5, asked.generation));
        assert!(!token.is_cancelled());
    }

    /// Eject lets go of what a sleeping tab measures on the volume
    /// (`App::release`, ADR-166, 11), and of nothing elsewhere.
    #[test]
    fn a_volume_let_go_of_ends_what_a_sleeping_tab_measures_there() {
        let (tmp, app, plugin, root) = setup();
        std::fs::write(root.join("note"), b"hello").unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        scan(&app, pane, &root, false);
        let token = plugin.runtime.lock().as_ref().unwrap().requests[&pane].clone();
        app.dispatch(&Invocation::new("tab.new")).unwrap();
        assert!(app.workspace.read().pane(pane).unwrap().is_dormant());
        let home = Location::from_path(tmp.path());
        app.release(&tmp.path().join("elsewhere"), &home).unwrap();
        assert!(!token.is_cancelled());
        app.release(&root, &home).unwrap();
        assert!(token.is_cancelled());
    }

    #[test]
    fn navigation_reuses_deep_breakdowns_and_isolates_panes() {
        let (_tmp, app, _, root) = setup();
        let deep = root.join("one/two/three/four/five/six");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("file"), b"hello").unwrap();
        for i in 0..90 {
            std::fs::write(root.join(format!("empty-{i}")), []).unwrap();
        }
        let a = app.workspace.read().active_id();
        let b = app.workspace.write().add_pane();
        let first = scan(&app, a, &root, false);
        assert_eq!(first.size, 5);
        assert_eq!(first.tree.as_ref().unwrap().children.len(), 64);
        assert_eq!(first.tree.as_ref().unwrap().other_count, 27);
        assert!(first.scanned_dirs >= 7);
        let child = scan(&app, a, &deep, false);
        assert_eq!(child.size, 5);
        assert_eq!(child.scanned_dirs, 0);
        let sibling = scan(&app, b, &root, false);
        assert_eq!(sibling.scanned_dirs, 0);
        assert_eq!(status(&app, a).root, Some(deep));
        assert_eq!(scan(&app, a, &root, false).scanned_dirs, 0);
        assert!(scan(&app, a, &root, true).scanned_dirs >= 7);
    }
    #[test]
    fn the_breakdown_carries_what_its_folders_hold() {
        let (_tmp, app, _, root) = setup();
        let inner = root.join("big/inner");
        std::fs::create_dir_all(&inner).unwrap();
        // Not zeros: a filesystem may compress those away.
        let bytes: Vec<u8> = (0..256 * 1024u32).map(|i| (i * 7919 % 251) as u8).collect();
        std::fs::write(inner.join("data"), &bytes).unwrap();
        std::fs::write(root.join("big/note"), &bytes[..64 * 1024]).unwrap();
        let pane = app.workspace.read().active_id();
        let s = scan(&app, pane, &root, false);
        let tree = s.tree.unwrap();
        let big = tree.children.iter().find(|c| c.name == "big").unwrap();
        let names: Vec<&str> = big.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["inner", "note"]);
        let inner = &big.children[0];
        assert_eq!(inner.children.len(), 1);
        assert_eq!(inner.children[0].name, "data");
        assert_eq!(inner.children[0].size, 256 * 1024);
    }

    #[test]
    fn recursive_changes_refresh_ancestors_without_rescanning_unchanged_siblings() {
        let (_tmp, app, _, root) = setup();
        std::fs::create_dir_all(root.join("left/deep")).unwrap();
        std::fs::create_dir_all(root.join("right/deep")).unwrap();
        std::fs::write(root.join("left/deep/file"), b"old").unwrap();
        std::fs::write(root.join("right/deep/file"), b"unchanged").unwrap();
        let pane = app.workspace.read().active_id();
        assert_eq!(scan(&app, pane, &root, false).size, 12);
        std::fs::write(root.join("left/deep/file"), b"new content").unwrap();
        let updated = wait(&app, pane, |s| s.size == 20);
        assert!(!updated.stale);
        assert!(updated.scanned_dirs <= 3);
        assert_eq!(
            scan(&app, pane, &root.join("right/deep"), false).scanned_dirs,
            0
        );
        scan(&app, pane, &root, false);
        std::fs::create_dir_all(root.join("new/nested")).unwrap();
        std::fs::write(root.join("new/nested/file"), b"addition").unwrap();
        wait(&app, pane, |s| s.size == 28);
        std::fs::rename(root.join("new"), root.join("renamed")).unwrap();
        wait(&app, pane, |s| {
            s.tree
                .as_ref()
                .is_some_and(|n| n.children.iter().any(|c| c.name == "renamed"))
        });
        std::fs::remove_dir_all(root.join("renamed")).unwrap();
        wait(&app, pane, |s| s.size == 20);
    }
    #[test]
    fn expanding_watch_coverage_keeps_child_updates_and_recovers_from_root_removal() {
        let (_tmp, app, _, root) = setup();
        let child = root.join("child");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(child.join("file"), b"old").unwrap();
        let pane = app.workspace.read().active_id();
        assert_eq!(scan(&app, pane, &child, false).size, 3);
        assert_eq!(scan(&app, pane, &root, false).scanned_dirs, 1);
        std::fs::write(child.join("file"), b"updated").unwrap();
        wait(&app, pane, |s| s.size == 7);
        std::fs::remove_dir_all(&root).unwrap();
        wait(&app, pane, |s| s.error.is_some() && s.tree.is_none());
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("replacement"), b"replacement").unwrap();
        wait(&app, pane, |s| s.size == 11);
    }

    #[test]
    fn directory_aliases_revalidate_when_their_target_changes() {
        let (tmp, app, _, root) = setup();
        std::fs::write(root.join("file"), b"original").unwrap();
        let replacement = tmp.path().join("replacement");
        std::fs::create_dir(&replacement).unwrap();
        std::fs::write(replacement.join("file"), b"new").unwrap();
        let alias = tmp.path().join("alias");
        std::os::unix::fs::symlink(&root, &alias).unwrap();
        let pane = app.workspace.read().active_id();
        let healthy = app.workspace.write().add_pane();
        let original = scan(&app, healthy, &root, false);
        assert!(!original.stale);
        let first = scan(&app, pane, &alias, false);
        assert_eq!(first.size, 8);
        assert!(!first.stale, "an alias is watched through its parent");
        assert!(first.error.is_none());
        std::fs::remove_file(&alias).unwrap();
        std::os::unix::fs::symlink(&replacement, &alias).unwrap();
        wait(&app, pane, |s| s.size == 3);
        assert_eq!(
            serde_json::to_value(status(&app, healthy)).unwrap(),
            serde_json::to_value(original).unwrap(),
            "an alias's fallback must not rescan or degrade another pane"
        );
    }

    #[test]
    fn symlinks_do_not_recurse_and_missing_directories_report_errors() {
        let (_tmp, app, _, root) = setup();
        std::os::unix::fs::symlink(&root, root.join("cycle")).unwrap();
        std::fs::write(root.join("file"), b"hello").unwrap();
        let pane = app.workspace.read().active_id();
        let s = scan(&app, pane, &root, false);
        assert_eq!(s.dirs, 0);
        assert_eq!(s.files, 2);
        let missing = scan(&app, pane, &root.join("missing"), false);
        assert!(missing.error.is_some());
        assert!(missing.tree.is_none());
    }

    /// Why a measure is missing is words as data (PA-2): an agent reads
    /// its English, the window says it in its language where it draws it,
    /// never words already said in the language the window spoke then.
    #[test]
    fn the_status_answers_its_words_as_data() {
        let (_tmp, app, _, root) = setup();
        let pane = app.workspace.read().active_id();
        scan(&app, pane, &root.join("missing"), false);
        let Outcome::Value(answer) = app
            .dispatch(&Invocation::with_args(
                "usage.status",
                &serde_json::json!({ "pane": pane }),
            ))
            .unwrap()
        else {
            panic!("usage.status answers a value");
        };
        assert!(answer["error"].is_object(), "{answer}");
        assert_eq!(answer["error"]["english"], "Unable to read this directory");
        let error = status(&app, pane).error.unwrap();
        assert_eq!(error.english(), "Unable to read this directory");
        assert_ne!(
            error.say_in(&[words::PSEUDO.to_owned()]),
            error.english(),
            "the window says it as the message it is"
        );
    }
    #[test]
    fn cancelled_requests_and_plugin_lifetime_cannot_publish_stale_results() {
        let (_tmp, app, plugin, root) = setup();
        for i in 0..100 {
            std::fs::create_dir(root.join(format!("dir-{i}"))).unwrap();
        }
        std::fs::write(root.join("dir-0/file"), b"x").unwrap();
        let pane = app.workspace.read().active_id();
        app.dispatch(&Invocation::with_args(
            "usage.scan",
            &serde_json::json!({"path":root}),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("usage.cancel")).unwrap();
        assert!(!status(&app, pane).scanning);
        assert_eq!(scan(&app, pane, &root.join("dir-0"), false).size, 1);
        let weak = Arc::downgrade(&plugin.runtime.lock().as_ref().unwrap().shared);
        app.dispatch(&Invocation::with_args(
            "usage.scan",
            &serde_json::json!({"path":root,"force":true}),
        ))
        .unwrap();
        app.plugins.set_enabled(ID, false, &app);
        assert!(plugin.runtime.lock().is_none());
        assert!(app.registry.views.all().is_empty());
        let deadline = Instant::now() + Duration::from_secs(10);
        while weak.upgrade().is_some() {
            assert!(
                Instant::now() < deadline,
                "worker did not release its state"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        app.plugins.set_enabled(ID, true, &app);
        assert!(status(&app, pane).tree.is_none());
        assert_eq!(scan(&app, pane, &root.join("dir-0"), false).size, 1);
        app.dispatch(&Invocation::new("usage.release")).unwrap();
        assert!(status(&app, pane).root.is_none());
    }
}
