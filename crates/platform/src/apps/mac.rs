//! A Mac's applications (issue #39): the bundles of its applications
//! folders, as Finder's Applications lists them, and which open a type and
//! which is its default as Launch Services answers (`NSWorkspace`, macOS 12
//! and later), asked on a worker once a type a catalog
//! ([`Catalog::from_system`]). Compiled here; the full checks' macOS job
//! asks a runner's system (`a_macs_applications_open_its_types`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSError, NSFileManager, NSString, NSURL};

use super::{Application, Catalog, Handler, Handlers, Stamp};
use crate::mime::Mime;

/// How long the system may take to record a default before Skwir says it
/// did not answer.
const RECORDED_WITHIN: Duration = Duration::from_secs(30);

/// Where a Mac keeps applications, and whether the folders in each that
/// are no application are looked into (a vendor's, `Adobe Photoshop`):
/// the user's and the shared ones, their Utilities, the system's own last
/// (Archive Utility opens an archive).
fn folders() -> Vec<(PathBuf, bool)> {
    let mut folders = vec![(PathBuf::from("/Applications"), true)];
    if let Some(home) = skwir_core::os_path::home() {
        folders.push((home.join("Applications"), true));
    }
    folders.extend(
        [
            "/Applications/Utilities",
            "/System/Applications",
            "/System/Applications/Utilities",
            "/System/Library/CoreServices/Applications",
        ]
        .into_iter()
        .map(|folder| (PathBuf::from(folder), false)),
    );
    folders
}

/// Whether `path` is an application's bundle: a folder named `*.app`, a
/// link to one included (Safari's, in a cryptex).
fn is_bundle(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
        && path.is_dir()
}

/// The bundles in `folder`, by name, and those in the folders in it that
/// are no application where `deeper`.
fn bundles(folder: &Path, deeper: bool, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if is_bundle(&path) {
            out.push(path);
        } else if deeper && path.is_dir() {
            bundles(&path, false, out);
        }
    }
}

/// The catalog of the applications in the folders, whose types Launch
/// Services answers. Reads every bundle's `Info.plist`: call from a
/// worker.
pub(super) fn load() -> Catalog {
    let mut paths = Vec::new();
    for (folder, deeper) in folders() {
        bundles(&folder, deeper, &mut paths);
    }
    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
    // Every call on a worker drains what the system autoreleased there.
    let apps = autoreleasepool(|_| paths.iter().filter_map(|path| application(path)).collect());
    Catalog::from_system(apps, ask)
}

/// The application whose bundle is at `path`: its identifier (else its
/// path), and its name as Finder shows it, in the user's language.
fn application(path: &Path) -> Option<Application> {
    let text = NSString::from_str(path.to_str()?);
    let bundle = NSBundle::bundleWithURL(&NSURL::fileURLWithPath_isDirectory(&text, true))?;
    let id = bundle
        .bundleIdentifier()
        .map_or_else(|| path.display().to_string(), |id| id.to_string());
    let shown = NSFileManager::defaultManager()
        .displayNameAtPath(&text)
        .to_string();
    let name = shown.strip_suffix(".app").unwrap_or(&shown).to_owned();
    Some(Application {
        id,
        name,
        generic_name: None,
        // Drawn as the system draws the bundle (`icons::IconCache::named`).
        icon: Some(path.display().to_string()),
        exec: String::new(),
        terminal: false,
        working_dir: None,
        mime_types: Vec::new(),
        shown: true,
        source: path.to_path_buf(),
        package: true,
        addresses: false,
    })
}

/// What Launch Services answers for `mime`: the applications that open a
/// file of it, by what it conforms to too, and its default. None for a
/// type the system does not know.
fn ask(mime: &str) -> Handlers {
    autoreleasepool(|_| {
        let Some(declared) = crate::mime::uttype::declared(&Mime(mime.to_owned())) else {
            return Handlers::default();
        };
        let workspace = NSWorkspace::sharedWorkspace();
        Handlers {
            apps: workspace
                .URLsForApplicationsToOpenContentType(&declared)
                .iter()
                .filter_map(|url| handler(&url))
                .collect(),
            default: workspace
                .URLForApplicationToOpenContentType(&declared)
                .and_then(|url| handler(&url)),
        }
    })
}

/// The application at `url`, by its path and its identifier.
fn handler(url: &NSURL) -> Option<Handler> {
    let path = PathBuf::from(url.path()?.to_string());
    let id = NSBundle::bundleWithURL(url)
        .and_then(|bundle| bundle.bundleIdentifier())
        .map(|id| id.to_string());
    Some(Handler {
        path,
        id,
        app: None,
    })
}

/// What the catalog is read from, as it stands: the applications folders
/// and the vendors' folders in them (an install or a removal changes
/// them), and the file where Launch Services keeps the user's defaults.
/// Stats: call from a worker.
pub(super) fn stamp() -> Stamp {
    let mut watched = Vec::new();
    for (folder, deeper) in folders() {
        if deeper && let Ok(read) = std::fs::read_dir(&folder) {
            let mut inside: Vec<PathBuf> = read
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| !is_bundle(path) && path.is_dir())
                .collect();
            inside.sort();
            watched.extend(inside);
        }
        watched.push(folder);
    }
    if let Some(home) = skwir_core::os_path::home() {
        watched.push(home.join(
            "Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist",
        ));
    }
    Stamp(
        watched
            .iter()
            .map(|path| {
                (
                    std::fs::canonicalize(path).ok(),
                    std::fs::metadata(path).and_then(|m| m.modified()).ok(),
                )
            })
            .collect(),
        skwir_core::locale::revision(),
    )
}

/// Make the application at `app` the default for `mime`, as Finder's
/// Change All does, and wait for Launch Services to say it is recorded.
/// Call from a worker.
pub(super) fn set_default(mime: &str, app: &Path) -> anyhow::Result<()> {
    let refused = || {
        anyhow::Error::from(skwir_core::words!(
            apps_default_refused = "the system did not make { $app } the default",
            app = skwir_core::words::Name::of(app),
            note = "Why a default application was not chosen on a Mac: the system (Launch Services) refused it, or knows no such type. app: the application's name."
        ))
    };
    let (said, heard) = std::sync::mpsc::channel::<bool>();
    autoreleasepool(|_| {
        let declared = crate::mime::uttype::declared(&Mime(mime.to_owned())).ok_or_else(refused)?;
        let path = app.to_str().ok_or_else(refused)?;
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(path), true);
        let recorded = RcBlock::new(move |error: *mut NSError| {
            let _ = said.send(error.is_null());
        });
        NSWorkspace::sharedWorkspace()
            .setDefaultApplicationAtURL_toOpenContentType_completionHandler(
                &url,
                &declared,
                Some(&recorded),
            );
        Ok::<(), anyhow::Error>(())
    })?;
    match heard.recv_timeout(RECORDED_WITHIN) {
        Ok(true) => Ok(()),
        Ok(false) => Err(refused()),
        Err(_) => Err(skwir_core::words!(
            apps_default_unanswered = "the system did not say whether { $app } is the default",
            app = skwir_core::words::Name::of(app),
            note = "Why a default application may not be chosen on a Mac: the system (Launch Services) did not answer in time. app: the application's name."
        )
        .into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a Mac answers (the full checks' macOS job, on GitHub's
    /// runner): `TextEdit` opens plain text and Preview a PNG, listed with
    /// their names; plain text has a default.
    #[test]
    fn a_macs_applications_open_its_types() {
        let catalog = load();
        let opens = |mime: &str| -> Vec<String> {
            catalog
                .for_type(mime)
                .iter()
                .map(|app| app.id.clone())
                .collect()
        };
        assert!(
            opens("text/plain")
                .iter()
                .any(|id| id == "com.apple.TextEdit"),
            "{:?}",
            opens("text/plain")
        );
        assert!(
            opens("image/png")
                .iter()
                .any(|id| id == "com.apple.Preview"),
            "{:?}",
            opens("image/png")
        );
        assert!(catalog.default_for("text/plain").is_some());
        let text_edit = catalog.get("com.apple.TextEdit").unwrap();
        assert_eq!(text_edit.name, "TextEdit");
        assert!(text_edit.package);
    }
}
