//! Plugins from outside skwir (ADR-045, ADR-046): a folder holding a
//! `plugin.toml` (`skwir_plugin_api::Manifest`) and what runs it, a
//! program that speaks the protocol on its standard input and output
//! (Level 2, [`process`]), or a WebAssembly module of the plugin world
//! (Level 1), which skwir's helper `skwir-module-worker` runs and serves
//! as such a program: Wasmtime never enters skwir's own process. Each becomes a [`External`], a plugin like the
//! others: listed on the Plugins page with what it may do and where it
//! comes from, off until the user turns it on, its contributions withdrawn
//! when turned off.
//!
//! The host keeps it to what it declares (ADR-044): a program runs
//! isolated (`skwir_platform::sandbox::plugin`), without the network
//! unless it declares it; a module reaches nothing but skwir's two
//! imports, its helper isolated too where the system can. Either reads only the files of the call it answers, by handle
//! ([`call::Call`]), and only with the `read` capability; a private file
//! is never handed to it; a plan it answers needs `write`, and is proposed
//! for review.
//!
//! On protocol 2 (ADR-139, 14) it is told the languages the window speaks,
//! and what it says to a person may be a message of its own catalogs
//! ([`catalogs`]), registered while it is on and said in each reader's
//! language: the window's, English for agents.

mod call;
mod catalogs;
mod commands;
mod external;
mod pages;
mod process;
mod providers;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use external::External;
/// Whether an id can be a plugin's from outside (lowercase letters, digits
/// and dashes, none of skwir's own namespaces): what `discover` asks of a
/// manifest, beside the ids `taken`.
pub use skwir_plugin_api::manifest::check_id;

/// The helper that runs a plugin's WebAssembly module (ADR-046).
pub const MODULE_WORKER: skwir_platform::process::Worker = skwir_platform::process::Worker {
    variable: "SKWIR_MODULE_WORKER",
    executable: "skwir-module-worker",
};

/// The variable naming more folders of plugins, as `PATH` does: for
/// building and trying one.
pub const PATH_VARIABLE: &str = "SKWIR_PLUGIN_PATH";

/// Where installed plugins are looked for, each a folder of plugin
/// folders: `plugins` in what Skwir keeps installed (`folders::installed`:
/// `~/.local/share/skwir` on Linux, the system's own folder elsewhere),
/// on Linux `skwir/plugins` in the system's data folders too, then those
/// [`PATH_VARIABLE`] names.
pub fn folders() -> Vec<PathBuf> {
    #[cfg(target_os = "linux")]
    let data: Vec<PathBuf> = skwir_core::xdg::data_search()
        .into_iter()
        .map(|dir| dir.join("skwir").join("plugins"))
        .collect();
    #[cfg(not(target_os = "linux"))]
    let data: Vec<PathBuf> = skwir_core::folders::installed()
        .map(|dir| dir.join("plugins"))
        .into_iter()
        .collect();
    let named = std::env::var_os(PATH_VARIABLE)
        .map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .unwrap_or_default();
    data.into_iter()
        .chain(named.into_iter().filter(|path| path.is_absolute()))
        .collect()
}

/// The plugins of `folders`: each folder in them that holds a
/// `plugin.toml`, in name order. One whose manifest does not hold
/// together, whose id is one of skwir's own namespaces ([`check_id`]), or
/// whose id is `taken` (a plugin built into skwir, or one found before),
/// is left out, and the log says why. Reads the folders: at startup,
/// before the window.
pub fn discover(folders: &[PathBuf], taken: &[&str]) -> Vec<Arc<External>> {
    let mut ids: HashSet<String> = taken.iter().map(|id| (*id).to_owned()).collect();
    let mut found = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut plugins: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.join("plugin.toml").is_file())
            .collect();
        plugins.sort();
        for path in plugins {
            match External::load(&path) {
                Ok(plugin) if ids.insert(plugin.manifest().id.clone()) => {
                    // What describes it on the Plugins page is said in the
                    // reader's language while it is off too.
                    plugin.runner.catalogs.describe();
                    found.push(Arc::new(plugin));
                }
                Ok(plugin) => tracing::warn!(
                    id = %plugin.manifest().id,
                    "a plugin from outside skwir is left out: another has its id"
                ),
                Err(error) => tracing::warn!("a plugin from outside skwir is left out: {error:#}"),
            }
        }
    }
    found
}

/// The type a plugin is told a file at `path` has: what it opens has (a
/// link's target, `fs::content_path`), by its name and, where that is
/// ambiguous, its bytes; none for a special file or a link to nothing.
/// Never the type its own name says. On a worker: it stats the file.
pub(crate) fn type_of(path: &std::path::Path) -> Option<String> {
    let content = skwir_core::fs::content_path(path)?;
    skwir_platform::mime::identify(content.file_name()?, &content).map(|mime| mime.0)
}

/// The languages a plugin on protocol 2 is told (`InitializeParams`, a
/// module's `languages` import): those the window speaks, most wanted
/// first, English last. A pseudo-language's words are English's, so none is
/// told.
pub(crate) fn languages() -> Vec<String> {
    skwir_core::locale::languages()
        .into_iter()
        .filter(|language| !skwir_core::locale::is_pseudo(language))
        .collect()
}

/// `text`, kept for as long as skwir runs: a plugin's id and names, which
/// the registries take as `&'static str`. Each text is kept once.
pub(crate) fn intern(text: &str) -> &'static str {
    static KEPT: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut kept = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = kept.get_or_insert_with(HashSet::new);
    if let Some(text) = kept.get(text) {
        return text;
    }
    let text: &'static str = Box::leak(text.to_owned().into_boxed_str());
    kept.insert(text);
    text
}
