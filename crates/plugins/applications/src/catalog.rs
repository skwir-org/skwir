//! The applications installed here, as the place lists them: each with its
//! name, its icon, what it is, and how it is uninstalled. Linux's are the
//! desktop entries of the data folders, read as the desktop reads them; a
//! Mac's the bundles of its applications folders; Windows' the shortcuts
//! of its Start menu, everyone's and the user's. What was installed from
//! here into the user's folders is known by its record (`record`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use skwir_core::entry::EntryId;
use skwir_platform::apps::{Application, Catalog};

#[cfg(target_os = "linux")]
use crate::record::{self, Entry, Whose};

/// How an application is uninstalled from here.
#[derive(Clone, Debug, PartialEq)]
pub enum Removal {
    /// The files recorded for it, put in the trash.
    #[cfg(target_os = "linux")]
    Recorded(Whose, Box<Entry>),
    /// By Flatpak, which has it for the user alone, under this name.
    #[cfg(target_os = "linux")]
    Flatpak(String),
    /// By the system's package manager, asked whose it is once it is to be
    /// removed.
    #[cfg(target_os = "linux")]
    Package,
    /// Its bundle, put in the trash: a Mac's.
    #[cfg(not(target_os = "linux"))]
    Bundle,
    /// Not from here: the system's own, of a manager not known here, or
    /// put there by hand; on Windows, in its settings.
    None,
}

/// An application, as listed.
#[derive(Clone, Debug)]
pub struct Installed {
    pub id: EntryId,
    pub app: Application,
    /// The icon to draw: a name the theme has, a picture's path; `None`
    /// where the system draws the file itself.
    pub icon: Option<String>,
    pub modified: Option<SystemTime>,
    pub removal: Removal,
    /// A shortcut or a program the system opens itself, not an entry's
    /// command line.
    pub opens: Option<PathBuf>,
}

impl Installed {
    /// What it looks like in the listing: a change in it is a change to
    /// show.
    fn shown(&self) -> (&str, Option<&str>, Option<&str>, Option<SystemTime>) {
        (
            &self.app.name,
            self.app.generic_name.as_deref(),
            self.icon.as_deref(),
            self.modified,
        )
    }

    pub fn looks_like(&self, other: &Self) -> bool {
        self.shown() == other.shown()
    }

    /// The folder its file is in, and its file.
    pub fn file(&self) -> &Path {
        &self.app.source
    }
}

/// The applications installed, by where each stands in the listing.
#[derive(Debug, Default)]
pub struct Applications {
    pub all: Vec<Installed>,
    by_id: HashMap<EntryId, usize>,
}

impl Applications {
    fn new(all: Vec<Installed>) -> Self {
        let by_id = all
            .iter()
            .enumerate()
            .map(|(at, app)| (app.id, at))
            .collect();
        Applications { all, by_id }
    }

    pub fn get(&self, id: EntryId) -> Option<&Installed> {
        self.by_id.get(&id).map(|at| &self.all[*at])
    }

    /// The one named `id` as an application is (`org.gnome.Loupe`, with or
    /// without `.desktop`).
    pub fn named(&self, id: &str) -> Option<&Installed> {
        self.all.iter().find(|installed| {
            let own = installed.app.id.as_str();
            own == id || own.strip_suffix(".desktop") == Some(id)
        })
    }

    /// Read them. I/O: a worker's.
    pub fn read() -> Self {
        #[cfg(target_os = "linux")]
        let recorded = record::all();
        #[cfg(target_os = "linux")]
        let packages = crate::system::removes();
        let mut seen = HashSet::new();
        let all = system()
            .into_iter()
            .filter_map(|(app, opens)| {
                let id = place(&app.id);
                seen.insert(id).then(|| {
                    #[cfg(target_os = "linux")]
                    let removal = removal(&app, &recorded, packages);
                    #[cfg(not(target_os = "linux"))]
                    let removal = removal(&app);
                    let icon = icon(&app, &removal);
                    let modified = std::fs::metadata(&app.source)
                        .and_then(|meta| meta.modified())
                        .ok();
                    Installed {
                        id,
                        app,
                        icon,
                        modified,
                        removal,
                        opens,
                    }
                })
            })
            .collect();
        Applications::new(all)
    }
}

/// The names the applications listed from the desktop entries at `paths`
/// go by. I/O: a worker's.
#[cfg(target_os = "linux")]
pub fn names_of(paths: &[&Path]) -> Vec<String> {
    system()
        .into_iter()
        .filter(|(app, _)| paths.contains(&app.source.as_path()))
        .map(|(app, _)| app.name)
        .collect()
}

/// The entry an application of the identifier `id` is listed as, the same
/// each time: a 64-bit FNV-1a hash of it.
fn place(id: &str) -> EntryId {
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    EntryId::place(hash)
}

/// What the system says is installed, with what opens each where its own
/// entry does not say.
#[cfg(not(windows))]
fn system() -> Vec<(Application, Option<PathBuf>)> {
    Catalog::load()
        .all()
        .iter()
        .filter(|app| app.shown)
        .map(|app| (app.clone(), None))
        .collect()
}

/// An application known only by a file the system opens.
#[cfg(windows)]
fn opened(id: String, name: String, source: PathBuf) -> Application {
    Application {
        id,
        name,
        generic_name: None,
        icon: None,
        exec: String::new(),
        terminal: false,
        working_dir: None,
        mime_types: Vec::new(),
        shown: true,
        source,
        package: false,
        addresses: false,
    }
}

/// Windows' Start menu, as its shortcuts: everyone's, then the user's.
/// Store applications have none, and are not listed yet
/// (`docs/PORTING.md`).
#[cfg(windows)]
fn system() -> Vec<(Application, Option<PathBuf>)> {
    fn shortcuts(folder: &Path, deep: usize, out: &mut Vec<PathBuf>) {
        let Ok(read) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let kind = entry.file_type();
            if kind.as_ref().is_ok_and(std::fs::FileType::is_dir) && deep > 0 {
                shortcuts(&path, deep - 1, out);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
            {
                out.push(path);
            }
        }
    }
    // The catalog is not read: Windows names applications as it is asked.
    let _: fn() -> Catalog = Catalog::load;
    let mut paths = Vec::new();
    for folder in folders() {
        shortcuts(&folder, 4, &mut paths);
    }
    paths
        .into_iter()
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_owned();
            // An installer's own way out is no application.
            if name.to_lowercase().contains("uninstall") {
                return None;
            }
            // The user's own shortcut and everyone's of one name are one.
            Some((opened(name.to_lowercase(), name, path.clone()), Some(path)))
        })
        .collect()
}

/// The folders whose changes change what is installed, those in them too.
pub fn folders() -> Vec<PathBuf> {
    #[cfg(target_os = "linux")]
    let mut out: Vec<PathBuf> = skwir_core::xdg::data_home()
        .into_iter()
        .chain(skwir_core::xdg::data_dirs())
        .map(|data| data.join("applications"))
        .collect();
    #[cfg(target_os = "macos")]
    let mut out: Vec<PathBuf> = {
        let mut out = vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/Applications/Utilities"),
        ];
        out.extend(skwir_core::os_path::home().map(|home| home.join("Applications")));
        out
    };
    #[cfg(windows)]
    let mut out: Vec<PathBuf> = ["ProgramData", "APPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|data| {
            PathBuf::from(data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
        })
        .collect();
    let mut seen = HashSet::new();
    out.retain(|folder| seen.insert(folder.clone()));
    out
}

/// How `app` is uninstalled, by where its entry is: nothing is asked of a
/// package manager, which there is one of where `packages` says so.
#[cfg(target_os = "linux")]
fn removal(
    app: &Application,
    recorded: &[(Whose, record::Home, Vec<Entry>)],
    packages: bool,
) -> Removal {
    let own = recorded.iter().find_map(|(whose, _, apps)| {
        let entry = apps
            .iter()
            .find(|entry| entry.is_files() && entry.desktop_file.as_deref() == Some(&app.source))?;
        Some(Removal::Recorded(*whose, Box::new(entry.clone())))
    });
    if let Some(own) = own.filter(|_| !is_own(app)) {
        return own;
    }
    let exports = skwir_core::xdg::data_home()
        .map(|data| data.join("flatpak").join("exports").join("share"))
        .map(|share| share.join("applications"));
    if is_own(app) {
        return Removal::None;
    }
    if exports.is_none() || app.source.parent() != exports.as_deref() {
        return if packages && is_a_package_s(&app.source) {
            Removal::Package
        } else {
            Removal::None
        };
    }
    // Flatpak writes whose each is: an application may have several
    // entries, named after it. An old one is named as it is.
    let id = app.id.strip_suffix(".desktop").unwrap_or(&app.id);
    let id = flatpak_of(&app.source).unwrap_or_else(|| id.to_owned());
    if crate::flatpak::is_id(&id) {
        Removal::Flatpak(id)
    } else {
        Removal::None
    }
}

/// Whether the entry at `source` is where a package puts one: its links
/// followed, among the system's own files and none of an administrator's.
#[cfg(target_os = "linux")]
fn is_a_package_s(source: &Path) -> bool {
    let real = skwir_core::os_path::canonical(source).unwrap_or_else(|_| source.to_owned());
    ["/usr", "/opt"].iter().any(|root| real.starts_with(root)) && !real.starts_with("/usr/local")
}

/// How `app` is uninstalled, by where it is: a Mac's bundle goes to the
/// trash, but for the system's own, on a volume that is never written.
#[cfg(not(target_os = "linux"))]
fn removal(app: &Application) -> Removal {
    let users = skwir_core::os_path::home().map(|home| home.join("Applications"));
    let mine = app.source.starts_with("/Applications")
        || users.is_some_and(|users| app.source.starts_with(users));
    if app.package && mine && !is_own(app) {
        Removal::Bundle
    } else {
        Removal::None
    }
}

/// Whether `app` is Skwir, which never uninstalls itself.
fn is_own(app: &Application) -> bool {
    app.id.starts_with(skwir_core::APP_ID)
}

/// The application the entry at `path`, which Flatpak exported, is of.
#[cfg(target_os = "linux")]
fn flatpak_of(path: &Path) -> Option<String> {
    /// The longest entry read: every language's lines of one.
    const LONGEST: u64 = 1024 * 1024;
    let text = skwir_core::fs::file::read_regular_text(path, LONGEST).ok()?;
    skwir_platform::keyfile::entries(&text)
        .find(|(group, key, _)| *group == "Desktop Entry" && *key == "X-Flatpak")
        .map(|(.., id)| id.trim().to_owned())
}

/// The icon `app` is drawn with: the one its entry names where there is
/// one, else a program's. What was just installed is found by its file, the
/// theme's own list being read before it was there.
#[cfg(target_os = "linux")]
fn icon(app: &Application, removal: &Removal) -> Option<String> {
    /// The size looked for: a grid's.
    const SIZE: u16 = 96;
    let program = || Some("application-x-executable".to_owned());
    if let Removal::Recorded(_, entry) = removal {
        let picture = entry.paths.iter().find(|path| {
            path.components().any(|part| part.as_os_str() == "icons") && path.is_file()
        });
        if let Some(picture) = picture.and_then(|path| path.to_str()) {
            return Some(picture.to_owned());
        }
    }
    let Some(icon) = app.icon.as_deref() else {
        return program();
    };
    if Path::new(icon).is_absolute() {
        return if Path::new(icon).is_file() {
            Some(icon.to_owned())
        } else {
            program()
        };
    }
    // Some entries name a theme's icon with its extension.
    let name = [".png", ".svg", ".xpm"]
        .iter()
        .find_map(|ext| icon.strip_suffix(ext))
        .unwrap_or(icon);
    if skwir_platform::icons::lookup(name, SIZE).is_some() {
        return Some(name.to_owned());
    }
    // Outside any theme, where applications of old put theirs.
    let pictures = skwir_core::xdg::data_home()
        .into_iter()
        .chain(skwir_core::xdg::data_dirs())
        .flat_map(|data| {
            let hicolor = data.join("icons").join("hicolor");
            let sized = ["256x256", "128x128", "64x64", "48x48"]
                .map(|size| hicolor.join(size).join("apps").join(format!("{name}.png")));
            let drawn = hicolor.join("scalable/apps").join(format!("{name}.svg"));
            let old = ["png", "svg"].map(|ext| data.join("pixmaps").join(format!("{name}.{ext}")));
            std::iter::once(drawn).chain(sized).chain(old)
        });
    let mut pictures = pictures;
    pictures
        .find(|path| path.is_file())
        .and_then(|path| path.to_str().map(str::to_owned))
        .or_else(program)
}

/// A Mac and Windows draw an application's file themselves.
#[cfg(not(target_os = "linux"))]
fn icon(_: &Application, _: &Removal) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: &str, source: &str, package: bool) -> Application {
        Application {
            id: id.into(),
            name: "x".into(),
            generic_name: None,
            icon: None,
            exec: String::new(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source: source.into(),
            package,
            addresses: false,
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn a_bundle_goes_to_the_trash_and_skwir_never_does() {
        let bundle = |id: &str| removal(&at(id, "/Applications/x.app", cfg!(target_os = "macos")));
        let trashed = if cfg!(target_os = "macos") {
            Removal::Bundle
        } else {
            Removal::None
        };
        assert_eq!(bundle("org.example.kite"), trashed);
        assert_eq!(bundle(skwir_core::APP_ID), Removal::None);
        let system = at("com.apple.x", "/System/Applications/x.app", true);
        assert_eq!(removal(&system), Removal::None);
    }

    /// Flatpak's for the user, and a package's where a manager is here.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_flatpak_of_the_user_s_and_a_package_are_uninstalled() {
        let of = |folder: &str, id: &str| {
            let app = at(
                &format!("{id}.desktop"),
                &format!("{folder}/applications/{id}.desktop"),
                false,
            );
            removal(&app, &[], true)
        };
        let data = skwir_core::xdg::data_home().unwrap();
        let mine = data.join("flatpak/exports/share").display().to_string();
        assert_eq!(
            of(&mine, "org.example.Garden"),
            Removal::Flatpak("org.example.Garden".into())
        );
        assert_eq!(of(&mine, skwir_core::APP_ID), Removal::None);
        assert_eq!(of(&mine, "--system"), Removal::None);
        for system in ["/usr/local/share", "/var/lib/flatpak/exports/share"] {
            assert_eq!(of(system, "org.example.Garden"), Removal::None, "{system}");
        }
        assert_eq!(of("/usr/share", "org.example.Garden"), Removal::Package);
        assert_eq!(of("/usr/share", skwir_core::APP_ID), Removal::None);
        let app = at("x.desktop", "/usr/share/applications/x.desktop", false);
        assert_eq!(removal(&app, &[], false), Removal::None, "no manager");
    }
}
