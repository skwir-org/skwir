//! Icon theme lookup. Cached; never touches the network.
//!
//! A lookup that misses the cache reads the icon themes from disk
//! (`icon_theme`: each theme's index once, and its names through GTK's
//! cache or listed once): it blocks, so it belongs on a worker, never in a
//! render. The UI asks
//! [`try_cached`] while drawing and runs [`lookup`] (or [`for_mime`],
//! [`folder`], [`unknown`], each a few lookups) on a worker for what it
//! did not have; a later [`try_cached`] then answers.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::mime::Mime;

/// An SVG icon (or `.svgz`) drawn within `side` pixels on its longer side,
/// the size it is shown at, in RGBA: an icon theme's full-color SVG
/// declares a size of its own (Adwaita's 128 px), which has nothing to do
/// with the 16 px of a sidebar row. Inert, as a drawing previewed is.
/// Reads the file: call it from a worker.
pub fn rasterize(path: &std::path::Path, side: u32) -> anyhow::Result<crate::inspection::Decoded> {
    rasterize_styled(path, side, None)
}

/// An SVG icon drawn as `rasterize` draws it, with `style_sheet` laid under
/// its own (`inspection::drawing_styled`): the colors of KDE's color
/// scheme, which its icons leave to whoever draws them.
pub fn rasterize_styled(
    path: &std::path::Path,
    side: u32,
    style_sheet: Option<&str>,
) -> anyhow::Result<crate::inspection::Decoded> {
    let bytes = crate::inspection::read_drawing(
        path,
        crate::inspection::limits::Bounds::QUICK,
        &skwir_core::CancelToken::new(),
    )?;
    crate::inspection::drawing_styled(&bytes, side, style_sheet)
}

/// The theme the user chose in skwir (`ui.icon_theme`), by its folder's
/// name; `None` follows the desktop.
fn chosen() -> &'static Mutex<Option<String>> {
    static CHOSEN: Mutex<Option<String>> = Mutex::new(None);
    &CHOSEN
}

/// The theme in use, once resolved since the last choice: `None` until a
/// lookup needs it.
fn resolved() -> &'static Mutex<Option<String>> {
    static RESOLVED: Mutex<Option<String>> = Mutex::new(None);
    &RESOLVED
}

/// Advances with each choice: a lookup begun before it keeps its answer to
/// itself, never the cache.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// How many times the theme in use was chosen anew (`choose_theme`): what
/// was found by name before it may name another file now. No I/O.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::SeqCst)
}

/// Use `theme` (a folder's name, `breeze`), or the desktop's when `None`:
/// the icon theme setting. What was looked up is forgotten, so the next
/// lookups read the new theme. No I/O: callable while drawing.
pub fn choose_theme(theme: Option<&str>) {
    let theme = theme
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    if let Ok(mut chosen) = chosen().lock() {
        if *chosen == theme {
            return;
        }
        *chosen = theme;
    }
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut resolved) = resolved().lock() {
        *resolved = None;
    }
    if let Ok(mut cache) = cache().lock() {
        cache.clear();
    }
    imp::forget_themes();
}

/// The desktop's theme, read once (`imp::detect_theme`).
static DETECTED: OnceLock<String> = OnceLock::new();

/// The desktop's icon theme (a folder's name, `breeze`): what the icon
/// theme setting's Automatic comes to. Reads the icon folders the first
/// time: blocks.
pub fn desktop_theme() -> String {
    DETECTED.get_or_init(imp::detect_theme).clone()
}

/// The active icon theme name: the one chosen in skwir when it is
/// installed, else the desktop's. Reads the icon folders the first time:
/// blocks.
pub fn theme_name() -> String {
    if let Some(name) = resolved().lock().ok().and_then(|r| r.clone()) {
        return name;
    }
    let generation = GENERATION.load(Ordering::SeqCst);
    let chosen = chosen().lock().ok().and_then(|c| c.clone());
    let name = chosen
        .filter(|theme| imp::is_installed(theme))
        .unwrap_or_else(desktop_theme);
    // Kept unless a choice came meanwhile.
    if let Ok(mut resolved) = resolved().lock()
        && GENERATION.load(Ordering::SeqCst) == generation
    {
        *resolved = Some(name.clone());
    }
    name
}

/// An installed icon theme: its folder's name, which settings and lookups
/// use (`breeze`), and the name it gives itself (`Breeze`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub folder: String,
    pub name: String,
}

/// The icon themes installed, by name; not the cursor themes, nor hicolor,
/// the base every theme falls back to. Reads the icon folders: blocks.
pub fn installed_themes() -> Vec<Theme> {
    imp::installed_themes()
}

/// Whether the theme `folder` names is installed. Reads the icon folders:
/// blocks.
pub fn is_installed(folder: &str) -> bool {
    imp::is_installed(folder)
}

fn cache() -> &'static Mutex<HashMap<(String, u16), Option<PathBuf>>> {
    static CACHE: OnceLock<Mutex<HashMap<(String, u16), Option<PathBuf>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// What [`lookup`] found for `name` at `size`, if it has already run:
/// `None` when it has not, `Some(None)` when the themes have no such icon.
/// Never touches the filesystem, so it is safe in a render.
pub fn try_cached(name: &str, size: u16) -> Option<Option<PathBuf>> {
    cache().lock().ok()?.get(&(name.to_owned(), size)).cloned()
}

/// Find `name` at `size` px in the active theme (with fallbacks).
/// Returns a `.png` or `.svg` path. Reads the theme on a cache miss: blocks,
/// call it from a worker.
pub fn lookup(name: &str, size: u16) -> Option<PathBuf> {
    let key = (name.to_owned(), size);
    if let Some(hit) = cache().lock().ok()?.get(&key) {
        return hit.clone();
    }
    let generation = GENERATION.load(Ordering::SeqCst);
    let found = imp::lookup(name, size);
    if let Ok(mut c) = cache().lock()
        && GENERATION.load(Ordering::SeqCst) == generation
    {
        c.insert(key, found.clone());
    }
    found
}

/// Every icon name of the theme in use, its parents and hicolor, sorted:
/// what a picker of icons offers (a custom action's). Read once a theme,
/// then from memory while a picker holds them: none is kept for the
/// program's life (a large theme's tens of thousands are a megabyte).
/// Reads the themes on a cache miss: a worker's. Empty where the system
/// draws its own icons (macOS, Windows).
pub fn names() -> std::sync::Arc<[Box<str>]> {
    type Kept = Option<(u64, String, std::sync::Weak<[Box<str>]>)>;
    static NAMES: Mutex<Kept> = Mutex::new(None);
    let generation = GENERATION.load(Ordering::SeqCst);
    let theme = theme_name();
    if let Ok(kept) = NAMES.lock()
        && let Some((at, of, names)) = kept.as_ref()
        && *at == generation
        && *of == theme
        && let Some(names) = names.upgrade()
    {
        return names;
    }
    let names: std::sync::Arc<[Box<str>]> = imp::names().into();
    if let Ok(mut kept) = NAMES.lock() {
        *kept = Some((generation, theme, std::sync::Arc::downgrade(&names)));
    }
    names
}

/// Icon for a MIME type: specific, then generic, then a last resort.
/// Blocks like [`lookup`].
pub fn for_mime(mime: &Mime, size: u16) -> Option<PathBuf> {
    lookup(&mime.icon_name(), size)
        .or_else(|| lookup(&mime.generic_icon_name(), size))
        .or_else(|| {
            lookup(
                if mime.top_level() == "text" {
                    "text-x-generic"
                } else {
                    "application-x-generic"
                },
                size,
            )
        })
        .or_else(|| lookup("text-x-generic", size))
}

/// Icon for a file whose name says nothing (`mime::by_name` gave `None`):
/// what the desktop draws for its unknown type. Only a picture; what the
/// file holds is `mime::by_content`'s to say.
pub fn unknown(size: u16) -> Option<PathBuf> {
    for_mime(&Mime("application/octet-stream".into()), size)
}

pub fn folder(size: u16) -> Option<PathBuf> {
    lookup("folder", size).or_else(|| lookup("inode-directory", size))
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;

    use crate::desktop_settings::{self as desktop, Chosen};

    /// The theme `kdeglobals` names (each file's text, the user's first:
    /// `desktop::kdeglobals_cascade`), read as `KConfig` cascades them
    /// (`desktop::kconfig_value`: the global theme's defaults and an
    /// administrator's lock included); Plasma's own, Breeze, when they
    /// name none.
    pub(super) fn kde_theme(kdeglobals: &[impl AsRef<str>]) -> String {
        desktop::kconfig_value(kdeglobals, "Icons", "Theme").unwrap_or_else(|| "breeze".to_owned())
    }

    /// Where icon themes are installed, as the icon theme specification
    /// lists them: `~/.icons`, then `icons` in each data folder.
    fn theme_folders() -> Vec<PathBuf> {
        skwir_core::os_path::home()
            .map(|home| home.join(".icons"))
            .into_iter()
            .chain(
                crate::xdg::data_search()
                    .into_iter()
                    .map(|data| data.join("icons")),
            )
            .collect()
    }

    /// Whether the theme `name` is installed where themes are.
    pub fn is_installed(name: &str) -> bool {
        installed(&theme_folders(), name)
    }

    /// The icon themes installed where themes are.
    pub fn installed_themes() -> Vec<super::Theme> {
        themes_in(&theme_folders())
    }

    /// The icon themes in `folders`, the first of a name winning (the
    /// user's own before the system's), sorted by name without case. A
    /// theme is a folder with an `index.theme` whose `[Icon Theme]` lists
    /// `Directories`: a cursor theme lists none. Hicolor, the base every
    /// theme falls back to, and `default`, a cursor theme's alias, are left
    /// out.
    pub(super) fn themes_in(folders: &[PathBuf]) -> Vec<super::Theme> {
        let mut found: Vec<super::Theme> = Vec::new();
        for folder in folders {
            let Ok(entries) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if matches!(name.as_str(), "hicolor" | "default")
                    || found.iter().any(|theme| theme.folder == name)
                {
                    continue;
                }
                let Ok(text) = crate::file::read_regular_text(
                    &entry.path().join("index.theme"),
                    crate::file::DESKTOP_FILE,
                ) else {
                    continue;
                };
                let field = |wanted: &str| {
                    crate::keyfile::entries(&text)
                        .find(|(group, key, _)| *group == "Icon Theme" && *key == wanted)
                        .map(|(_, _, value)| value.trim().to_owned())
                };
                if field("Directories").is_none_or(|d| d.is_empty()) {
                    continue;
                }
                let shown = field("Name")
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| name.clone());
                found.push(super::Theme {
                    folder: name,
                    name: shown,
                });
            }
        }
        found.sort_by_cached_key(|theme| {
            skwir_core::collate::sort_key(std::ffi::OsStr::new(&theme.name))
        });
        found
    }

    /// Whether the theme `name` (its folder's name, as settings and
    /// lookups name it: `breeze`, never its display name `Breeze`) is
    /// installed in one of `folders`.
    pub(super) fn installed(folders: &[PathBuf], name: &str) -> bool {
        !name.is_empty()
            && !name.contains(['/', '\\'])
            && folders
                .iter()
                .any(|folder| folder.join(name).join("index.theme").is_file())
    }

    /// The theme the user chose in their desktop's own settings.
    fn desktop_setting() -> Option<String> {
        match desktop::chosen()? {
            Chosen::GSettings(schema) => desktop::gsettings(schema, "icon-theme"),
            Chosen::Kde => Some(kde_theme(&desktop::kdeglobals_cascade())),
            Chosen::Xfce => desktop::xfconf("/Net/IconThemeName"),
            Chosen::Lxqt => desktop::lxqt_conf()
                .as_deref()
                .and_then(|text| desktop::keyfile_value(text, "General", "icon_theme")),
        }
    }

    /// The theme the user chose: their desktop's own setting first, then
    /// GTK's (which other desktops and GTK applications outside one read),
    /// each only if installed; else the common themes, else hicolor.
    pub fn detect_theme() -> String {
        let folders = theme_folders();
        let configured = desktop_setting()
            .into_iter()
            .chain(desktop::gtk_settings("gtk-icon-theme-name"))
            .collect::<Vec<_>>();
        for candidate in configured
            .iter()
            .map(String::as_str)
            .chain(["Adwaita", "breeze", "Papirus"])
        {
            if installed(&folders, candidate) {
                return candidate.to_owned();
            }
        }
        "hicolor".to_owned()
    }

    type Indexed = std::sync::Mutex<Option<std::sync::Arc<crate::icon_theme::Index>>>;

    /// The themes as indexed: read again after a theme is chosen, so one
    /// installed since is found.
    static INDEX: Indexed = std::sync::Mutex::new(None);

    fn index() -> std::sync::Arc<crate::icon_theme::Index> {
        let mut index = INDEX
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(index) = index.as_ref() {
            return std::sync::Arc::clone(index);
        }
        let pixmaps = crate::xdg::data_search()
            .into_iter()
            .map(|data| data.join("pixmaps"))
            .chain([PathBuf::from("/usr/share/pixmaps")])
            .collect();
        let made = std::sync::Arc::new(crate::icon_theme::Index::new(theme_folders(), pixmaps));
        *index = Some(std::sync::Arc::clone(&made));
        made
    }

    pub fn forget_themes() {
        *INDEX
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// Every name of the theme in use, its parents and hicolor.
    pub fn names() -> Vec<Box<str>> {
        index().names(&super::theme_name())
    }

    /// `name` from the theme in use, its parents and hicolor, else from
    /// the themes most desktops have.
    pub fn lookup(name: &str, size: u16) -> Option<PathBuf> {
        let theme = super::theme_name();
        let mut themes: Vec<&str> = vec![&theme];
        for fallback in ["Adwaita", "breeze"] {
            if fallback != theme {
                themes.push(fallback);
            }
        }
        index().find(&themes, name, size)
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use std::path::PathBuf;

    pub fn detect_theme() -> String {
        String::new()
    }
    pub fn is_installed(_name: &str) -> bool {
        false
    }
    pub fn installed_themes() -> Vec<super::Theme> {
        Vec::new()
    }
    pub fn lookup(_name: &str, _size: u16) -> Option<PathBuf> {
        None
    }
    pub fn names() -> Vec<Box<str>> {
        Vec::new()
    }
    pub fn forget_themes() {}
}

#[cfg(test)]
mod rasterize_tests {
    use super::rasterize;

    /// A drawing as an icon theme's: `width` by `height` px, filled red.
    fn icon(width: u32, height: u32) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="#ff0000"/></svg>"##
        )
    }

    #[test]
    fn an_icon_is_drawn_at_the_size_it_is_shown_not_the_one_it_declares() {
        let dir = tempfile::tempdir().unwrap();
        let square = dir.path().join("user-trash.svg");
        std::fs::write(&square, icon(128, 128)).unwrap();
        let drawn = rasterize(&square, 32).unwrap();
        assert_eq!((drawn.width, drawn.height), (32, 32));
        assert_eq!(drawn.own, (128, 128));
        assert_eq!(drawn.rgba.len(), 32 * 32 * 4);
        let middle = ((16 * 32 + 16) * 4) as usize;
        assert_eq!(&drawn.rgba[middle..middle + 4], &[255, 0, 0, 255]);

        // A wide one keeps its shape within the side.
        let wide = dir.path().join("wide.svg");
        std::fs::write(&wide, icon(128, 64)).unwrap();
        let drawn = rasterize(&wide, 32).unwrap();
        assert_eq!((drawn.width, drawn.height), (32, 16));
    }

    #[test]
    fn a_compressed_icon_is_drawn_too() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("folder.svgz");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(icon(64, 64).as_bytes()).unwrap();
        std::fs::write(&path, gz.finish().unwrap()).unwrap();
        let drawn = rasterize(&path, 24).unwrap();
        assert_eq!((drawn.width, drawn.height), (24, 24));
    }
}

// The icon themes are the free desktops' (ADR-035).
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::path::Path;

    /// A theme of the test's own, as hicolor (which every lookup tries): a
    /// folder's icon and a file's of no type, so the lookups are tried
    /// wherever the tests run, a CI runner with no theme included. The
    /// data folders are this process's alone: nextest runs each test in
    /// one of its own.
    fn own_theme() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let hicolor = dir.path().join("icons/hicolor");
        for (folder, name) in [
            ("48x48/places", "folder.png"),
            ("32x32/mimetypes", "application-x-generic.png"),
        ] {
            std::fs::create_dir_all(hicolor.join(folder)).unwrap();
            std::fs::write(hicolor.join(folder).join(name), b"").unwrap();
        }
        std::fs::write(
            hicolor.join("index.theme"),
            "[Icon Theme]\nName=Hicolor\nDirectories=48x48/places,32x32/mimetypes\n\n\
             [48x48/places]\nSize=48\nType=Fixed\n\n[32x32/mimetypes]\nSize=32\nType=Fixed\n",
        )
        .unwrap();
        // SAFETY: nextest runs each test in a process of its own, and no
        // thread reads the environment meanwhile.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("XDG_DATA_DIRS", dir.path());
        }
        imp::forget_themes();
        dir
    }

    #[test]
    fn folder_resolves_and_is_cached() {
        let _theme = own_theme();
        let p = folder(48).expect("a folder's icon in the theme");
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        assert!(
            ext == "png" || ext == "svg",
            "unexpected icon format: {}",
            p.display()
        );
        assert_eq!(lookup("folder", 48), Some(p.clone()));
        assert_eq!(try_cached("folder", 48), Some(Some(p)));
        assert_eq!(try_cached("folder", 47), None, "never looked up");
        assert!(
            cache()
                .lock()
                .unwrap()
                .contains_key(&("folder".to_owned(), 48))
        );
    }

    /// Plasma's theme is what `kdeglobals` names as `KConfig` cascades
    /// them: the user's, else the global theme's defaults or the
    /// system's, an administrator's lock over the user's; else Breeze.
    #[test]
    fn plasma_s_theme_is_breeze_unless_kdeglobals_names_another() {
        use imp::kde_theme;
        let user = "[General]\nColorScheme=BreezeDark\n\n[Icons]\nTheme=Papirus\n";
        let none: [&str; 0] = [];
        assert_eq!(kde_theme(&[user]), "Papirus");
        assert_eq!(
            kde_theme(&["[General]\nColorScheme=BreezeDark\n"]),
            "breeze"
        );
        assert_eq!(kde_theme(&none), "breeze");
        let defaults = "[Icons]\nTheme=breeze-dark\n";
        assert_eq!(
            kde_theme(&["[General]\nColorScheme=BreezeDark\n", defaults]),
            "breeze-dark",
            "the global theme's, in kdedefaults"
        );
        assert_eq!(
            kde_theme(&[user, defaults]),
            "Papirus",
            "the user's over it"
        );
        assert_eq!(
            kde_theme(&[user, defaults, "[Icons][$i]\nTheme=Adwaita\n"]),
            "Adwaita",
            "an administrator's lock over both"
        );
    }

    #[test]
    fn the_installed_themes_are_the_icon_themes_each_once_by_name() {
        let user = tempfile::tempdir().unwrap();
        let system = tempfile::tempdir().unwrap();
        let theme = |root: &Path, folder: &str, text: &str| {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("index.theme"), text).unwrap();
        };
        theme(
            user.path(),
            "papirus",
            "[Icon Theme]\nName=Papirus\nDirectories=16x16/apps\n",
        );
        theme(
            user.path(),
            "breeze",
            "[Icon Theme]\nName=Breeze\nDirectories=places/16\n",
        );
        // A cursor theme names no directories.
        theme(
            user.path(),
            "Bibata",
            "[Icon Theme]\nName=Bibata\nInherits=Adwaita\n",
        );
        theme(
            system.path(),
            "breeze",
            "[Icon Theme]\nName=Breeze (system)\nDirectories=x\n",
        );
        theme(
            system.path(),
            "Adwaita",
            "[Icon Theme]\nName=Adwaita\nDirectories=16x16/places\n",
        );
        theme(
            system.path(),
            "hicolor",
            "[Icon Theme]\nName=Hicolor\nDirectories=16x16/apps\n",
        );
        theme(
            system.path(),
            "default",
            "[Icon Theme]\nName=Default\nDirectories=x\n",
        );
        std::fs::create_dir_all(system.path().join("no-index")).unwrap();
        let found = imp::themes_in(&[user.path().to_owned(), system.path().to_owned()]);
        let found: Vec<(&str, &str)> = found
            .iter()
            .map(|t| (t.folder.as_str(), t.name.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("Adwaita", "Adwaita"),
                ("breeze", "Breeze"),
                ("papirus", "Papirus")
            ]
        );
    }

    #[test]
    fn a_theme_chosen_in_skwir_is_used_while_it_is_installed() {
        let detected = theme_name();
        // A theme of the test's own, where themes are looked for (the
        // isolated data folder nextest gives each test).
        let data = crate::xdg::data_home().unwrap();
        let folder = format!("skwir-test-theme-{}", std::process::id());
        let theme = data.join("icons").join(&folder);
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(
            theme.join("index.theme"),
            "[Icon Theme]\nName=Test\nDirectories=16x16/places\n",
        )
        .unwrap();
        choose_theme(Some(&folder));
        assert_eq!(theme_name(), folder);
        assert!(installed_themes().iter().any(|t| t.folder == folder));
        // One no longer installed follows the desktop.
        choose_theme(Some("skwir-test-absent-theme"));
        assert_eq!(theme_name(), detected);
        choose_theme(None);
        assert_eq!(theme_name(), detected);
        std::fs::remove_dir_all(&theme).unwrap();
    }

    #[test]
    fn a_theme_is_installed_by_its_folders_name_not_its_display_name() {
        let dir = tempfile::tempdir().unwrap();
        let breeze = dir.path().join("icons/breeze");
        std::fs::create_dir_all(&breeze).unwrap();
        std::fs::write(breeze.join("index.theme"), "[Icon Theme]\nName=Breeze\n").unwrap();
        let folders = [dir.path().join("elsewhere"), dir.path().join("icons")];
        assert!(imp::installed(&folders, "breeze"));
        assert!(!imp::installed(&folders, "Breeze"));
        assert!(!imp::installed(&folders, "Papirus"));
        assert!(!imp::installed(&folders, ""));
        assert!(!imp::installed(&folders, "../icons/breeze"));
    }

    #[test]
    fn mime_icon_falls_back() {
        let _theme = own_theme();
        let m = Mime("application/x-skwir-nonexistent".into());
        // Either the generic or last-resort icon must exist.
        assert!(for_mime(&m, 32).is_some());
    }
}
