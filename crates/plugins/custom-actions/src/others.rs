//! The actions other file managers keep, read where the user keeps them
//! (ADR-152, 7): Dolphin's service menus, Nemo's actions, Thunar's custom
//! actions, Nautilus's scripts, and the FileManager-Actions files
//! PCManFM-Qt reads (and Caja, where it keeps them as files), each read
//! into the same [`Action`], named in the reader's language where the
//! file says it in theirs.
//! The system's own are left alone: they mostly repeat what Skwir does
//! (Ark's compress, Konsole's terminal) and are often plugins compiled for
//! their file manager. What one asks that Skwir cannot honour (a shell's
//! syntax, a code of its own, a condition) leaves it out, saying why.

use crate::action::{Action, Applies, Count, Group, Runs};
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_platform::apps::Translator;
use skwir_platform::exec::{Entry, Line};
use skwir_platform::keyfile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The most a file of actions may weigh: they are a few lines.
const FILE_LIMIT: u64 = 1 << 20;

/// A file manager whose actions are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Manager {
    Dolphin,
    Nemo,
    Thunar,
    Nautilus,
    /// The FileManager-Actions format: PCManFM-Qt's, Caja's.
    FileManagerActions,
}

impl Manager {
    pub const ALL: [Manager; 5] = [
        Manager::Dolphin,
        Manager::Nemo,
        Manager::Thunar,
        Manager::Nautilus,
        Manager::FileManagerActions,
    ];

    /// As stored and as the ids of its actions begin.
    pub fn id(self) -> &'static str {
        match self {
            Manager::Dolphin => "dolphin",
            Manager::Nemo => "nemo",
            Manager::Thunar => "thunar",
            Manager::Nautilus => "nautilus",
            Manager::FileManagerActions => "file-manager-actions",
        }
    }

    /// Its name, a program's: no one's to translate.
    pub fn name(self) -> Words {
        Words::as_written(match self {
            Manager::Dolphin => "Dolphin",
            Manager::Nemo => "Nemo",
            Manager::Thunar => "Thunar",
            Manager::Nautilus => "Nautilus",
            Manager::FileManagerActions => "PCManFM-Qt, Caja",
        })
    }

    pub fn of_id(id: &str) -> Option<Manager> {
        Manager::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Whether its file manager gives what is chosen to a line that names
    /// none: Dolphin's runner (KIO) adds `%f` to it, as the desktop runs an
    /// application's entry; Nemo, Thunar, PCManFM-Qt and Caja run it as
    /// written, giving a file only where the line names one (Nautilus's
    /// scripts are given theirs by the line made here, which names them).
    fn appends(self) -> bool {
        self == Manager::Dolphin
    }
}

/// An action another file manager keeps: what it is in Skwir, or why it
/// is left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub manager: Manager,
    /// What forms and keys name it by, left out or not: its file
    /// manager's, and its own there, never its name in the reader's
    /// language.
    pub id: String,
    pub label: String,
    /// Its line as written there.
    pub written: String,
    pub action: Result<Action, Words>,
}

/// Where the user's own are.
#[derive(Clone, Debug)]
pub struct Dirs {
    pub data: PathBuf,
    pub config: PathBuf,
}

impl Dirs {
    /// The user's: Linux's alone, whose file managers these are (N8 of
    /// `docs/PORTING.md`).
    #[cfg(target_os = "linux")]
    pub fn user() -> Option<Dirs> {
        Some(Dirs {
            data: skwir_core::xdg::data_home()?,
            config: skwir_core::xdg::config_home()?,
        })
    }

    /// See the Linux one: elsewhere, none.
    #[cfg(not(target_os = "linux"))]
    pub fn user() -> Option<Dirs> {
        None
    }
}

/// Every action the user's file managers keep, in each one's order.
/// Reads files: on a worker.
pub fn read(dirs: &Dirs) -> Vec<Found> {
    // The user's languages, read once for every name of every file.
    let translator = Translator::for_reader();
    let tr = &translator;
    let mut found = Vec::new();
    // A service menu of one name in both of KDE's folders is the newer
    // folder's alone, whatever either holds: KDE reads that one.
    let mut menus = std::collections::HashSet::new();
    for dir in [
        dirs.data.join("kio/servicemenus"),
        dirs.data.join("kservices5/ServiceMenus"),
    ] {
        for path in files_in(&dir, "desktop") {
            if menus.insert(path.file_name().map(std::ffi::OsStr::to_os_string)) {
                found.extend(dolphin(&path, tr));
            }
        }
    }
    for path in files_in(&dirs.data.join("nemo/actions"), "nemo_action") {
        found.extend(nemo(&path, tr));
    }
    found.extend(thunar(&dirs.config.join("Thunar/uca.xml"), tr));
    found.extend(nautilus(&dirs.data.join("nautilus/scripts")));
    found.extend(file_manager_actions(
        &dirs.data.join("file-manager/actions"),
        tr,
    ));
    // One action an id (two of Thunar's of one unique id): the first.
    let mut ids = std::collections::HashSet::new();
    found.retain(|f| f.action.is_err() || ids.insert(f.id.clone()));
    found
}

/// The files of `dir` ending in `.extension`, by name.
fn files_in(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .collect();
    files.sort();
    files
}

fn text_of(path: &Path) -> Option<String> {
    skwir_core::fs::file::read_regular_text(path, FILE_LIMIT).ok()
}

/// A key file's groups, each its keys and values, unescaped.
fn groups(text: &str) -> HashMap<String, HashMap<String, String>> {
    let mut groups: HashMap<String, HashMap<String, String>> = HashMap::new();
    for (group, key, value) in keyfile::entries(text) {
        groups
            .entry(group.to_owned())
            .or_default()
            .insert(key.to_owned(), keyfile::unescape(value));
    }
    groups
}

/// The value of `key` in `group` in the reader's language: of its
/// translations (`Name[fr]`, `Name[zh_TW]`), the one for the first of the
/// user's languages that has one (`Translator::translated`, as an
/// application's name is chosen), else as written. A name from another
/// program's file, shown as written there.
fn localized(group: &HashMap<String, String>, key: &str, tr: &Translator) -> Option<String> {
    let translations: Vec<(&str, &str)> = group
        .iter()
        .filter_map(|(k, v)| {
            let language = k.strip_prefix(key)?.strip_prefix('[')?.strip_suffix(']')?;
            Some((language, v.as_str()))
        })
        .collect();
    tr.translated(&translations)
        .map(str::to_owned)
        .or_else(|| group.get(key).cloned())
}

/// The action a line from another file manager runs, as that file manager
/// runs it, once it holds nothing Skwir would not run as written there (a
/// shell's syntax, a code of its own: `Line::imported`'s refusals, a typed
/// line's but for a backslash, which the desktop reads before anything):
/// Dolphin's as the desktop reads an entry's (`Line::desktop`: the files
/// appended where it names none), the others' as read, given no file it
/// does not name (`Manager::appends`).
#[allow(clippy::too_many_arguments)] // what an action is, from what its file says
fn made(
    manager: Manager,
    id: String,
    label: &str,
    exec: &str,
    source: &Path,
    shown: (Applies, Count, Vec<String>),
    runs: Runs,
    submenu: Option<String>,
    icon: Option<String>,
) -> Found {
    let (applies, count, types) = shown;
    let found_id = id.clone();
    // Its file manager's icon, a name of the desktop's theme; a path or
    // anything else is left (a theme looks a path up as that file).
    let icon =
        icon.and_then(|name| skwir_core::registry::Icon::read(&format!("theme:{}", name.trim())));
    let action = Line::imported(exec)
        .map_err(Words::of_error)
        .and_then(|line| {
            // An action left from a file manager or a tool since removed
            // (Thunar's example runs Xfce's exo-open): offered, it would
            // only fail. Read again when the window comes to the front,
            // so installing the program brings it back.
            match line.program() {
                Some(program) if skwir_core::os_path::find_program(&program).is_none() => {
                    return Err(words!(
                        custom_actions_found_missing = "it runs { $program }, which is not installed",
                        program = Name(program.to_string_lossy().into_owned()),
                        note = "Why an action another file manager keeps is left out: the program its command starts is not found. program: its name, as written there."
                    ));
                }
                _ => {}
            }
            // Within double quotes a shell still reads `$` and `` ` ``, and
            // Dolphin's runner hands such a line to one; no shell reads it
            // here, which would give `$HOME` as written.
            if let Some(character) = read_in_quotes(exec) {
                return Err(words!(
                    custom_actions_found_expands = "its command has { $character } within double quotes, where a shell reads it and Skwir does not",
                    character = Name(character.to_string()),
                    note = "Why an action another file manager keeps is left out: its command holds $ or ` inside double quotes, which that file manager's shell would expand. character: the sign, as written."
                ));
            }
            if let Some(word) = types.iter().find(|t| !skwir_platform::mime::names_types(t)) {
                return Err(words!(
                    custom_actions_found_type = "it is for { $word }, which Skwir does not read as a type",
                    word = Name(word.clone()),
                    note = "Why an action another file manager keeps is left out: a type it is for, as written there."
                ));
            }
            let line = if manager.appends() {
                Line::desktop(
                    exec,
                    Entry {
                        name: label,
                        icon: None,
                        source,
                        addresses: true,
                    },
                )
            } else {
                line
            };
            // Run once an item in a terminal, it opens a terminal an item:
            // shown for one item alone, and left out where it is for
            // several, as one of the user's is refused
            // (`custom_actions_terminal_once`).
            let count = match count {
                _ if runs != Runs::Terminal || applies == Applies::Here || !once_each(&line) => {
                    count
                }
                Count::Any | Count::One => Count::One,
                Count::Several => {
                    return Err(words!(
                        custom_actions_found_terminal_each = "it opens a terminal for each chosen item, and is shown for several",
                        note = "Why an action another file manager keeps is left out: it runs in a terminal once for each chosen item (its command names them one by one, %f), and is shown only where two or more are chosen, which would open as many terminals."
                    ));
                }
            };
            Ok(Action {
                id,
                label: label.to_owned(),
                written: exec.to_owned(),
                line,
                applies,
                count,
                types,
                runs,
                // As a terminal application's does (`Terminal=true`).
                keeps_terminal: false,
                group: Group::Open,
                // A name of its file manager's, never the id of one of the
                // menu's (`@Tools` is kept as `@@Tools`).
                submenu: submenu.map(|name| skwir_core::settings::submenu_typed(&name)),
                icon,
                submenu_icon: None,
                enabled: true,
                from: Some(manager),
            })
        });
    Found {
        manager,
        id: found_id,
        label: label.to_owned(),
        written: exec.to_owned(),
        action,
    }
}

/// Whether `line` runs once for each item it is given (`%f`, or a line the
/// desktop appends them to one by one), not once for them all.
fn once_each(line: &Line) -> bool {
    line.runs(&[PathBuf::from("1"), PathBuf::from("2")]).len() > 1
}

/// The first `$` or `` ` `` `line` holds within double quotes, unescaped:
/// what a shell expands there, which an `Exec` line takes as written.
fn read_in_quotes(line: &str) -> Option<char> {
    let (mut quote, mut chars) = (None, line.chars());
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"') | None, '\\') => {
                chars.next();
            }
            (Some('"'), c @ ('$' | '`')) => return Some(c),
            (None, '"' | '\'') => quote = Some(c),
            _ => {}
        }
    }
    None
}

/// An action left out, saying why: `id` the one it would have.
fn left_out(manager: Manager, id: String, label: &str, written: &str, why: Words) -> Found {
    Found {
        manager,
        id,
        label: label.to_owned(),
        written: written.to_owned(),
        action: Err(why),
    }
}

/// What a list of MIME types (Dolphin's, Nemo's) shows an action for:
/// `all/all` everything, `all/allfiles` and `application/octet-stream`
/// every file, `inode/directory` folders, others those types.
fn by_types(mimes: &[String]) -> (Applies, Vec<String>) {
    let all = mimes.iter().any(|m| m == "all/all");
    let files = mimes
        .iter()
        .any(|m| m == "all/allfiles" || m == "application/octet-stream");
    let folders = mimes.iter().any(|m| m == "inode/directory");
    let types: Vec<String> = mimes
        .iter()
        .filter(|m| {
            !matches!(
                m.as_str(),
                "all/all" | "all/allfiles" | "application/octet-stream" | "inode/directory"
            )
        })
        .cloned()
        .collect();
    match (all, files, folders, types.is_empty()) {
        (true, ..) | (false, true, true, _) => (Applies::Both, Vec::new()),
        (false, true, false, _) => (Applies::Files, Vec::new()),
        (false, false, true, true) => (Applies::Folders, Vec::new()),
        (false, false, true, false) => {
            let mut types = types;
            types.push("folder".into());
            (Applies::Both, types)
        }
        (false, false, false, _) => (Applies::Files, types),
    }
}

/// A Dolphin service menu: a desktop file of actions.
fn dolphin(path: &Path, tr: &Translator) -> Vec<Found> {
    let manager = Manager::Dolphin;
    let Some(text) = text_of(path) else {
        return Vec::new();
    };
    let groups = groups(&text);
    let Some(entry) = groups.get("Desktop Entry") else {
        return Vec::new();
    };
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let actions: Vec<String> = entry
        .get("Actions")
        .map(|v| keyfile::list(v))
        .unwrap_or_default();
    let label_of = |name: &str| {
        groups
            .get(&format!("Desktop Action {name}"))
            .and_then(|a| localized(a, "Name", tr))
            .unwrap_or_else(|| name.to_owned())
    };
    // What would leave every action of the file out.
    let why = if !executable(path) {
        Some(words!(
            custom_actions_found_not_executable =
                "Dolphin runs a service menu of yours only once it is marked executable",
            note = "Why the actions of a Dolphin service menu (a file) are left out: the file is not executable. Dolphin is a program's name."
        ))
    } else if [
        "X-KDE-ShowIfRunning",
        "X-KDE-ShowIfDBusCall",
        "ExcludeServiceTypes",
    ]
    .iter()
    .any(|key| entry.contains_key(*key))
    {
        Some(condition())
    } else if entry
        .get("X-KDE-Protocols")
        .or_else(|| entry.get("X-KDE-Protocol"))
        .is_some_and(|p| !keyfile::list(p).iter().any(|p| p == "file"))
    {
        Some(words!(
            custom_actions_found_not_files = "it is for places other than files on this computer",
            note = "Why an action another file manager keeps is left out: it is only for remote protocols (ftp, smb…)."
        ))
    } else {
        None
    };
    let count = match (
        entry.get("X-KDE-RequiredNumberOfUrls").map(String::as_str),
        entry
            .get("X-KDE-MinNumberOfUrls")
            .and_then(|n| n.trim().parse::<u32>().ok()),
        entry
            .get("X-KDE-MaxNumberOfUrls")
            .and_then(|n| n.trim().parse::<u32>().ok()),
    ) {
        (Some(n), ..) if n.trim() == "1" => Ok(Count::One),
        (None, _, Some(1)) => Ok(Count::One),
        (None, Some(min), None) if min >= 2 => Ok(Count::Several),
        (None, Some(min), _) if min <= 1 => Ok(Count::Any),
        (None, None, None) => Ok(Count::Any),
        _ => Err(()),
    };
    let mimes = entry
        .get("MimeType")
        .map(|v| keyfile::list(v))
        .unwrap_or_default();
    let submenu = localized(entry, "X-KDE-Submenu", tr).filter(|s| !s.trim().is_empty());
    actions
        .iter()
        .map(|name| {
            let (id, label) = (format!("dolphin:{stem}#{name}"), label_of(name));
            let exec = groups
                .get(&format!("Desktop Action {name}"))
                .and_then(|a| a.get("Exec"))
                .cloned()
                .unwrap_or_default();
            if let Some(why) = &why {
                return left_out(manager, id, &label, &exec, why.clone());
            }
            let Ok(count) = count else {
                return left_out(manager, id, &label, &exec, count_unknown());
            };
            let (applies, types) = by_types(&mimes);
            made(
                manager,
                id,
                &label,
                &exec,
                path,
                (applies, count, types),
                Runs::Background,
                submenu.clone(),
                groups
                    .get(&format!("Desktop Action {name}"))
                    .and_then(|a| a.get("Icon"))
                    .cloned(),
            )
        })
        .collect()
}

fn condition() -> Words {
    words!(
        custom_actions_found_condition = "it is shown on a condition Skwir does not know",
        note = "Why an action another file manager keeps is left out: it asks for a program running, a D-Bus answer, or something else Skwir cannot tell."
    )
}

/// Why an action is left out whose command holds a code of its file
/// manager's own: of its format's, for the FileManager-Actions files,
/// which two file managers read.
fn own_code(code: String, manager: Manager) -> Words {
    match manager {
        Manager::FileManagerActions => words!(
            custom_actions_found_code_format =
                "its command uses { $code }, which is the FileManager-Actions format's own",
            code = Name(code),
            note = "Why an action of PCManFM-Qt's or Caja's is left out: its command holds a code (%d, %b…) its format, FileManager-Actions, has and the desktop's has not. code: as written; FileManager-Actions is the format's name."
        ),
        Manager::Dolphin | Manager::Nemo | Manager::Thunar | Manager::Nautilus => words!(
            custom_actions_found_code = "its command uses { $code }, which is { $manager }'s own",
            code = Name(code),
            manager = manager.name(),
            note = "Why an action another file manager keeps is left out: its command holds a code of that file manager (%P, %N…). code: as written; manager: the file manager's name."
        ),
    }
}

fn count_unknown() -> Words {
    words!(
        custom_actions_found_count = "it is for a number of items Skwir does not ask for",
        note = "Why an action another file manager keeps is left out: it asks for, say, exactly three items."
    )
}

#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_: &Path) -> bool {
    true
}

/// A Nemo action: a key file of one action.
fn nemo(path: &Path, tr: &Translator) -> Option<Found> {
    let manager = Manager::Nemo;
    let groups = groups(&text_of(path)?);
    let action = groups.get("Nemo Action")?;
    if action
        .get("Active")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
    {
        return None;
    }
    let label = localized(action, "Name", tr).unwrap_or_default();
    let mut exec = action.get("Exec").cloned().unwrap_or_default();
    // `<script %F>`: a script beside the action.
    if let Some(inner) = exec.strip_prefix('<').and_then(|e| e.strip_suffix('>')) {
        let folder = path.parent().unwrap_or(Path::new("/"));
        exec = format!(
            "\"{}\"/{}",
            quoted(&folder.to_string_lossy()),
            inner.trim_start()
        );
    }
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let id = format!("nemo:{stem}");
    // Nemo's codes beside the files' (%P its folder, %f a name) say other
    // things than the desktop's.
    if let Some(code) = codes(&exec)
        .into_iter()
        .find(|c| !matches!(c.as_str(), "%F" | "%U" | "%%"))
    {
        return Some(left_out(
            manager,
            id,
            &label,
            &exec,
            own_code(code, manager),
        ));
    }
    if action
        .get("Conditions")
        .is_some_and(|c| !keyfile::list(c).is_empty())
    {
        return Some(left_out(manager, id, &label, &exec, condition()));
    }
    let count = match action
        .get("Selection")
        .map(|s| s.trim().to_ascii_lowercase())
    {
        None => Ok(Count::Any),
        Some(s) => match s.as_str() {
            "s" | "1" => Ok(Count::One),
            "m" => Ok(Count::Several),
            // None: the folder's background, whose action takes no count.
            "any" | "notnone" | "none" | "" => Ok(Count::Any),
            _ => Err(()),
        },
    };
    let Ok(count) = count else {
        return Some(left_out(manager, id, &label, &exec, count_unknown()));
    };
    let here = action
        .get("Selection")
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("none"));
    let extensions: Vec<String> = action
        .get("Extensions")
        .map(|v| keyfile::list(v))
        .unwrap_or_default();
    let mimes: Vec<String> = action
        .get("Mimetypes")
        .map(|v| keyfile::list(v))
        .unwrap_or_default();
    let (applies, types) = if here {
        (Applies::Here, Vec::new())
    } else if extensions.iter().any(|e| e.eq_ignore_ascii_case("dir")) {
        (Applies::Folders, Vec::new())
    } else if extensions.iter().any(|e| e.eq_ignore_ascii_case("nodirs")) {
        (Applies::Files, Vec::new())
    } else if extensions.iter().any(|e| e.eq_ignore_ascii_case("any"))
        || (extensions.is_empty() && mimes.is_empty())
    {
        (Applies::Both, Vec::new())
    } else if !mimes.is_empty() {
        by_types(&mimes)
    } else {
        (
            Applies::Files,
            extensions
                .iter()
                .map(|e| format!(".{}", e.trim_start_matches('.')))
                .collect(),
        )
    };
    let runs = if action.get("Terminal").is_some_and(|v| keyfile::is_true(v)) {
        Runs::Terminal
    } else {
        Runs::Background
    };
    Some(made(
        manager,
        id,
        &label,
        &exec,
        path,
        (applies, count, types),
        runs,
        None,
        action.get("Icon-Name").cloned(),
    ))
}

/// `text` quoted for inside an `Exec`'s double quotes.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The `%` codes of a line, as written (`%F`, `%P`), `%%` among them.
fn codes(line: &str) -> Vec<String> {
    let mut codes = Vec::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some(next) => codes.push(format!("%{next}")),
                None => codes.push("%".into()),
            }
        }
    }
    codes
}

/// Thunar's custom actions: one XML file of them.
fn thunar(path: &Path, tr: &Translator) -> Vec<Found> {
    let manager = Manager::Thunar;
    let Some(text) = text_of(path) else {
        return Vec::new();
    };
    let Ok(document) = roxmltree::Document::parse(&text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for action in document
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("action"))
    {
        let child = |tag: &str| {
            action
                .children()
                .find(|n| n.has_tag_name(tag))
                .map(|n| n.text().unwrap_or_default().trim().to_owned())
        };
        let has = |tag: &str| action.children().any(|n| n.has_tag_name(tag));
        // Its name in the reader's language (`xml:lang`), else the one
        // without; its id, where it gives none, the latter's, the same in
        // every language.
        let names: Vec<(Option<&str>, String)> = action
            .children()
            .filter(|n| n.has_tag_name("name"))
            .map(|n| {
                (
                    n.attribute(("http://www.w3.org/XML/1998/namespace", "lang")),
                    n.text().unwrap_or_default().trim().to_owned(),
                )
            })
            .collect();
        let plain = names
            .iter()
            .find(|(language, _)| language.is_none())
            .map(|(_, name)| name.clone())
            .unwrap_or_default();
        let translations: Vec<(&str, &str)> = names
            .iter()
            .filter_map(|(language, name)| Some(((*language)?, name.as_str())))
            .collect();
        let label = tr
            .translated(&translations)
            .map_or_else(|| plain.clone(), str::to_owned);
        let exec = child("command").unwrap_or_default();
        let id = format!("thunar:{}", child("unique-id").unwrap_or(plain));
        if let Some(code) = codes(&exec)
            .into_iter()
            .find(|c| !matches!(c.as_str(), "%f" | "%F" | "%u" | "%U" | "%%"))
        {
            found.push(left_out(
                manager,
                id,
                &label,
                &exec,
                own_code(code, manager),
            ));
            continue;
        }
        let count = match child("range").as_deref().map(str::trim) {
            None | Some("" | "*" | "1-*" | "0-*") => Ok(Count::Any),
            Some("1" | "1-1") => Ok(Count::One),
            Some("2-*") => Ok(Count::Several),
            Some(_) => Err(()),
        };
        let Ok(count) = count else {
            found.push(left_out(manager, id, &label, &exec, count_unknown()));
            continue;
        };
        // Thunar gives `%f` (and `%u`) the first chosen item alone and
        // starts the command once, where the desktop's grammar runs it once
        // for each: shown for one item, it runs as it does there.
        let first_only = codes(&exec).iter().any(|c| c == "%f" || c == "%u");
        let count = match (count, first_only) {
            (Count::Any, true) => Count::One,
            (Count::Several, true) => {
                found.push(left_out(
                    manager,
                    id,
                    &label,
                    &exec,
                    words!(
                        custom_actions_found_first_only = "it is shown for several items and given the first of them alone",
                        note = "Why an action Thunar keeps is left out: it is for two items or more, and its command (%f) is given only the first chosen one."
                    ),
                ));
                continue;
            }
            (count, _) => count,
        };
        let folders = has("directories");
        let kinds: Vec<String> = [
            ("audio-files", "audio"),
            ("image-files", "image"),
            ("text-files", "text"),
            ("video-files", "video"),
        ]
        .into_iter()
        .filter(|(tag, _)| has(tag))
        .map(|(_, kind)| kind.to_owned())
        .collect();
        let other = has("other-files");
        let patterns: Vec<String> = child("patterns")
            .map(|p| {
                p.split(';')
                    .map(|p| p.trim().to_owned())
                    .filter(|p| !p.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let any_name = patterns.is_empty() || patterns.iter().any(|p| p == "*");
        let extensions: Option<Vec<String>> = if any_name {
            Some(Vec::new())
        } else {
            patterns
                .iter()
                .map(|p| {
                    p.strip_prefix("*.")
                        .filter(|e| !e.contains(['*', '?', '[']))
                        .map(|e| format!(".{e}"))
                })
                .collect()
        };
        let Some(extensions) = extensions else {
            found.push(left_out(
                manager,
                id,
                &label,
                &exec,
                words!(
                    custom_actions_found_pattern = "it is for names Skwir does not read as types",
                    note = "Why an action another file manager keeps is left out: the names it is for are patterns other than an extension (*.jpg)."
                ),
            ));
            continue;
        };
        let files = other || !kinds.is_empty();
        let mut types = if !extensions.is_empty() {
            extensions
        } else if other {
            Vec::new()
        } else {
            kinds
        };
        let applies = match (folders, files) {
            (true, true) => {
                if !types.is_empty() {
                    types.push("folder".into());
                }
                Applies::Both
            }
            (true, false) => Applies::Folders,
            (false, _) => Applies::Files,
        };
        found.push(made(
            manager,
            id,
            &label,
            &exec,
            path,
            (applies, count, types),
            Runs::Background,
            child("submenu").filter(|s| !s.is_empty()),
            child("icon").filter(|s| !s.is_empty()),
        ));
    }
    found
}

/// The FileManager-Actions files of `dir` (PCManFM-Qt's, Caja's where it
/// keeps them as files): a desktop file each, an action (`Type=Action`)
/// run by its one profile (`[X-Action-Profile …]`, conditions the
/// action's and the profile's), or a menu (`Type=Menu`) naming what it
/// holds (`ItemsList`), in which an action stands (the innermost: no
/// submenu holds one in Skwir). Shown for what is chosen
/// (`TargetContext`, by default), on the folder's background
/// (`TargetLocation`), or both. What it asks that Skwir cannot honour
/// leaves it out, saying why.
fn file_manager_actions(dir: &Path, tr: &Translator) -> Vec<Found> {
    let manager = Manager::FileManagerActions;
    let files: Vec<(String, PathBuf, HashMap<String, HashMap<String, String>>)> =
        files_in(dir, "desktop")
            .into_iter()
            .filter_map(|path| {
                let stem = path.file_stem()?.to_string_lossy().into_owned();
                let groups = groups(&text_of(&path)?);
                Some((stem, path, groups))
            })
            .collect();
    let off = |entry: &HashMap<String, String>| {
        entry
            .get("Enabled")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
            || entry.get("Hidden").is_some_and(|v| keyfile::is_true(v))
    };
    let kind_of = |entry: &HashMap<String, String>| {
        entry.get("Type").map_or("Action", |t| t.trim()).to_owned()
    };
    // The submenu each action stands in: the menu naming it, the last
    // read of those that do (an inner one, written after the outer).
    let mut menu_of: HashMap<String, String> = HashMap::new();
    for (_, _, groups) in &files {
        let Some(entry) = groups.get("Desktop Entry") else {
            continue;
        };
        if kind_of(entry) != "Menu" || off(entry) {
            continue;
        }
        let Some(name) = localized(entry, "Name", tr).filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        for item in entry
            .get("ItemsList")
            .map(|v| keyfile::list(v))
            .unwrap_or_default()
        {
            menu_of.insert(item, name.clone());
        }
    }
    let desktops = skwir_platform::apps::current_desktops();
    let mut found = Vec::new();
    for (stem, path, groups) in &files {
        let Some(entry) = groups.get("Desktop Entry") else {
            continue;
        };
        if kind_of(entry) != "Action" || off(entry) {
            continue;
        }
        // An action needs a name to be shown.
        let Some(label) = localized(entry, "Name", tr).filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        let id = format!("file-manager-actions:{stem}");
        let profiles = entry
            .get("Profiles")
            .map(|v| keyfile::list(v))
            .unwrap_or_default();
        let profile = match profiles.as_slice() {
            [one] => groups.get(&format!("X-Action-Profile {one}")),
            _ => None,
        };
        let Some(profile) = profile else {
            let exec = profiles
                .first()
                .and_then(|p| groups.get(&format!("X-Action-Profile {p}")))
                .and_then(|g| g.get("Exec"))
                .cloned()
                .unwrap_or_default();
            found.push(left_out(
                manager,
                id,
                &label,
                &exec,
                words!(
                    custom_actions_found_profiles = "it has several profiles, chosen by conditions Skwir does not read, or none",
                    note = "Why an action of PCManFM-Qt's or Caja's format is left out: it holds several ways to run it (profiles), the first whose conditions hold being run, or none at all."
                ),
            ));
            continue;
        };
        let exec = profile.get("Exec").cloned().unwrap_or_default();
        // A condition is the profile's, else the action's.
        let key = |k: &str| profile.get(k).or_else(|| entry.get(k)).map(|v| v.trim());
        let list = |k: &str| key(k).map(keyfile::list).unwrap_or_default();
        let other_desktop = {
            let only = list("OnlyShowIn");
            (!only.is_empty() && !only.iter().any(|d| desktops.contains(d)))
                || list("NotShowIn").iter().any(|d| desktops.contains(d))
        };
        let schemes = list("Schemes");
        let remote = !schemes.is_empty() && !schemes.iter().any(|s| s == "file" || s == "*");
        let why = if let Some(code) = codes(&exec)
            .into_iter()
            .find(|c| !matches!(c.as_str(), "%f" | "%F" | "%u" | "%U" | "%%"))
        {
            Some(own_code(code, manager))
        } else if ["ShowIfRegistered", "ShowIfTrue", "ShowIfRunning"]
            .iter()
            .any(|k| key(k).is_some_and(|v| !v.is_empty()))
            || !list("Capabilities").is_empty()
            || !list("Folders")
                .iter()
                .all(|f| f == "/" || f == "*" || f == "/*")
        {
            Some(condition())
        } else if other_desktop {
            Some(words!(
                custom_actions_found_desktop = "it is shown on other desktops than yours",
                note = "Why an action another file manager keeps is left out: it names the desktops it is shown on (OnlyShowIn, NotShowIn), and the user's is not among them."
            ))
        } else if let Some(program) = key("TryExec")
            .filter(|p| !p.is_empty())
            .filter(|p| skwir_core::os_path::find_program(p).is_none())
        {
            Some(words!(
                custom_actions_found_missing = "it runs { $program }, which is not installed",
                program = Name(program.to_owned()),
                note = "Why an action another file manager keeps is left out: the program its command starts is not found. program: its name, as written there."
            ))
        } else if remote {
            Some(words!(
                custom_actions_found_not_files =
                    "it is for places other than files on this computer",
                note = "Why an action another file manager keeps is left out: it is only for remote protocols (ftp, smb…)."
            ))
        } else if key("Path").is_some_and(|p| !p.is_empty() && p != "%d") {
            Some(words!(
                custom_actions_found_folder =
                    "it runs in a folder of its own, not in the chosen items' folder",
                note = "Why an action of PCManFM-Qt's or Caja's format is left out: it names the folder its command runs in (Path), where Skwir runs it in the folder of what is chosen."
            ))
        } else {
            None
        };
        if let Some(why) = why {
            found.push(left_out(manager, id, &label, &exec, why));
            continue;
        }
        let count = match key("SelectionCount").map(|s| s.replace(' ', "")).as_deref() {
            None | Some("" | ">0" | ">=1") => Ok(Count::Any),
            Some("=1" | "==1" | "<2") => Ok(Count::One),
            Some(">1" | ">=2") => Ok(Count::Several),
            Some(_) => Err(()),
        };
        let Ok(count) = count else {
            found.push(left_out(manager, id, &label, &exec, count_unknown()));
            continue;
        };
        // Its types: any by default (`*/*`), Skwir's words for them as
        // Dolphin's are read; names only by their extensions.
        let mimes: Vec<String> = list("MimeTypes")
            .into_iter()
            .map(|m| match m.as_str() {
                "*" | "*/*" => "all/all".to_owned(),
                _ => m,
            })
            .collect();
        if let Some(word) = mimes.iter().find(|m| m.starts_with('!')) {
            found.push(left_out(
                manager,
                id,
                &label,
                &exec,
                words!(
                    custom_actions_found_type = "it is for { $word }, which Skwir does not read as a type",
                    word = Name(word.clone()),
                    note = "Why an action another file manager keeps is left out: a type it is for, as written there."
                ),
            ));
            continue;
        }
        let names = list("Basenames");
        let extensions: Option<Vec<String>> = if names.is_empty() || names.iter().any(|n| n == "*")
        {
            Some(Vec::new())
        } else {
            names
                .iter()
                .map(|n| {
                    n.strip_prefix("*.")
                        .filter(|e| !e.is_empty() && !e.contains(['*', '?', '[']))
                        .map(|e| format!(".{e}"))
                })
                .collect()
        };
        let any_type = mimes.is_empty() || mimes.iter().any(|m| m == "all/all");
        let (applies, types) = match extensions {
            Some(extensions) if extensions.is_empty() => {
                by_types(if mimes.is_empty() { &[] } else { &mimes })
            }
            Some(extensions) if any_type => (Applies::Files, extensions),
            // Names and types both, each to hold: Skwir asks one or the
            // other.
            Some(_) => {
                found.push(left_out(
                    manager,
                    id,
                    &label,
                    &exec,
                    words!(
                        custom_actions_found_names_and_types = "it is for names and types together, where Skwir asks one or the other",
                        note = "Why an action of the FileManager-Actions format (PCManFM-Qt's, Caja's) is left out: it is shown only for files whose name ends as it says (*.txt) and whose type is one it names, both at once."
                    ),
                ));
                continue;
            }
            None => {
                found.push(left_out(
                    manager,
                    id,
                    &label,
                    &exec,
                    words!(
                        custom_actions_found_pattern = "it is for names Skwir does not read as types",
                        note = "Why an action another file manager keeps is left out: the names it is for are patterns other than an extension (*.jpg)."
                    ),
                ));
                continue;
            }
        };
        // No type said: everything, as `*/*`.
        let (applies, types) = if mimes.is_empty() && types.is_empty() && applies == Applies::Files
        {
            (Applies::Both, types)
        } else {
            (applies, types)
        };
        let (runs, keeps) = match key("ExecutionMode").unwrap_or("Normal") {
            "Terminal" => (Runs::Terminal, false),
            // Its output shown: a terminal kept open on it.
            "DisplayOutput" => (Runs::Terminal, true),
            _ => (Runs::Background, false),
        };
        let icon = key("Icon").filter(|i| !i.is_empty()).map(str::to_owned);
        let submenu = menu_of.get(stem).cloned();
        let shown_for = key("TargetContext").is_none_or(keyfile::is_true);
        let shown_here = key("TargetLocation").is_some_and(keyfile::is_true);
        let mut made_for = |id: String, shown: (Applies, Count, Vec<String>)| {
            let mut one = made(
                manager,
                id,
                &label,
                &exec,
                path,
                shown,
                runs,
                submenu.clone(),
                icon.clone(),
            );
            if let Ok(action) = &mut one.action {
                action.keeps_terminal = keeps;
            }
            found.push(one);
        };
        if shown_for {
            made_for(id.clone(), (applies, count, types));
        }
        if shown_here {
            made_for(
                format!("{id}#here"),
                (Applies::Here, Count::Any, Vec::new()),
            );
        }
    }
    found
}

/// Nautilus's scripts: the programs of a folder, those of a folder in it
/// in a submenu of its name. Each is given the chosen paths.
fn nautilus(dir: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    let add = |path: &Path, submenu: Option<String>, found: &mut Vec<Found>| {
        if !path.is_file() || !executable(path) {
            return;
        }
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let relative = path
            .strip_prefix(dir)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        let exec = format!("\"{}\" %F", quoted(&path.to_string_lossy()));
        found.push(made(
            Manager::Nautilus,
            format!("nautilus:{relative}"),
            &label,
            &exec,
            path,
            (Applies::Both, Count::Any, Vec::new()),
            Runs::Background,
            submenu,
            None,
        ));
    };
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            let mut inner: Vec<PathBuf> = std::fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .collect();
            inner.sort();
            for script in inner {
                add(&script, name.clone(), &mut found);
            }
        } else {
            add(&path, None, &mut found);
        }
    }
    found
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn write(path: &Path, text: &str, executable: bool) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        let mode = if executable { 0o755 } else { 0o644 };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// An action another file manager keeps is named in the reader's
    /// language where its file says it in theirs (`Name[fr]`, Thunar's
    /// `xml:lang`), as written there elsewhere; a Thunar action with no id
    /// of its own keeps the one its untranslated name gives.
    #[test]
    fn other_managers_actions_are_named_in_the_reader_s_language() {
        skwir_core::locale::set_system(vec!["fr-FR".to_owned()]);
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            data: tmp.path().join("data"),
            config: tmp.path().join("config"),
        };
        write(
            &dirs.data.join("kio/servicemenus/m.desktop"),
            "[Desktop Entry]\nType=Service\nMimeType=all/all;\nActions=a;\nX-KDE-Submenu=Tools\nX-KDE-Submenu[fr]=Outils\n[Desktop Action a]\nName=Shrink\nName[fr]=Réduire\nName[de]=Verkleinern\nExec=true %F\n",
            true,
        );
        write(
            &dirs.data.join("nemo/actions/n.nemo_action"),
            "[Nemo Action]\nName=Count\nName[fr_FR]=Compter\nExec=true %F\nSelection=any\nExtensions=any;\n",
            false,
        );
        write(
            &dirs.config.join("Thunar/uca.xml"),
            "<?xml version=\"1.0\"?>\n<actions><action><name>Edit</name><name xml:lang=\"fr\">Modifier</name><command>true %F</command><patterns>*</patterns><other-files/></action></actions>\n",
            false,
        );
        write(
            &dirs.data.join("file-manager/actions/p.desktop"),
            "[Desktop Entry]\nType=Action\nName=Print\nName[fr]=Imprimer\nProfiles=p;\n[X-Action-Profile p]\nExec=true %F\n",
            false,
        );
        write(
            &dirs.data.join("file-manager/actions/q.desktop"),
            "[Desktop Entry]\nType=Action\nName=Rename\nName[fr]=Renommer\nProfiles=p;\n[X-Action-Profile p]\nExec=true %b\n",
            false,
        );
        // Left out, it keeps the id it would have, whatever the language.
        let left: Vec<(String, String)> = read(&dirs)
            .into_iter()
            .filter(|f| f.action.is_err())
            .map(|f| (f.label.clone(), f.id.clone()))
            .collect();
        assert_eq!(
            left,
            [("Renommer".to_owned(), "file-manager-actions:q".to_owned())]
        );
        let found = found(&dirs);
        let labels: Vec<&str> = found.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            ["Réduire", "Compter", "Modifier", "Imprimer", "Renommer"]
        );
        let get = |label: &str| {
            found
                .iter()
                .find(|(l, _)| l == label)
                .unwrap()
                .1
                .clone()
                .unwrap()
        };
        assert_eq!(get("Réduire").submenu.as_deref(), Some("Outils"));
        assert_eq!(
            get("Modifier").id,
            "thunar:Edit",
            "the same in every language"
        );
    }

    /// PCManFM-Qt's and Caja's actions (FileManager-Actions): one
    /// profile each, read with its conditions; in the menu naming it; on
    /// the folder's background where it says so; what Skwir cannot honour
    /// left out, saying why, one turned off not at all.
    #[test]
    fn pcmanfm_qt_s_and_caja_s_actions_are_read() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            data: tmp.path().join("data"),
            config: tmp.path().join("config"),
        };
        let actions = dirs.data.join("file-manager/actions");
        let action = |name: &str, entry: &str, profile: &str| {
            write(
                &actions.join(format!("{name}.desktop")),
                &format!(
                    "[Desktop Entry]\nType=Action\n{entry}\nProfiles=main;\n[X-Action-Profile main]\n{profile}\n"
                ),
                false,
            );
        };
        action(
            "resize",
            "Name=Resize\nIcon=image-x-generic",
            "Exec=true %F\nMimeTypes=image/*;\nSelectionCount=>1",
        );
        action(
            "here",
            "Name=Here\nTargetContext=false\nTargetLocation=true",
            "Exec=true %f",
        );
        action(
            "texts",
            "Name=Texts",
            "Exec=true %f\nBasenames=*.txt;*.md;\nSelectionCount==1\nExecutionMode=DisplayOutput",
        );
        action("base", "Name=Base", "Exec=true %b");
        action(
            "running",
            "Name=Running",
            "Exec=true %F\nShowIfRunning=gimp",
        );
        action("off", "Name=Off\nEnabled=false", "Exec=true %F");
        // Each condition Skwir cannot tell, and what else it leaves out.
        for (name, profile) in [
            ("Desktop", "OnlyShowIn=SkwirNoSuchDesktop;"),
            ("Missing", "TryExec=skwir-no-such-program"),
            ("Remote", "Schemes=sftp;smb;"),
            ("Elsewhere", "Path=/srv/work"),
            ("Capable", "Capabilities=Writable;"),
            ("Under", "Folders=/srv/work;"),
            ("True", "ShowIfTrue=true"),
            ("Registered", "ShowIfRegistered=org.example.Tool"),
            ("Mixed", "Basenames=*.txt;\nMimeTypes=text/plain;"),
            ("Each", "ExecutionMode=Terminal\nSelectionCount=>1"),
        ] {
            action(
                &name.to_lowercase(),
                &format!("Name={name}"),
                &format!("Exec=true %f\n{profile}"),
            );
        }
        action("one", "Name=One", "Exec=true %f\nExecutionMode=Terminal");
        action("both", "Name=Both\nTargetLocation=true", "Exec=true %F");
        action(
            "negated",
            "Name=Negated",
            "Exec=true %F\nMimeTypes=!image/png;",
        );
        write(
            &actions.join("two.desktop"),
            "[Desktop Entry]\nType=Action\nName=Two\nProfiles=a;b;\n[X-Action-Profile a]\nExec=true %F\n[X-Action-Profile b]\nExec=true %F\n",
            false,
        );
        write(
            &actions.join("pictures.desktop"),
            "[Desktop Entry]\nType=Menu\nName=Pictures\nItemsList=resize;\n",
            false,
        );
        let found = found(&dirs);
        let get = |label: &str| {
            found
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, a)| a.clone())
        };
        let resize = get("Resize").unwrap().unwrap();
        assert_eq!(resize.id, "file-manager-actions:resize");
        assert_eq!(
            (resize.applies, resize.count, resize.types.clone()),
            (Applies::Files, Count::Several, vec!["image/*".to_owned()])
        );
        assert_eq!(resize.submenu.as_deref(), Some("Pictures"));
        assert_eq!(
            resize.icon,
            Some(skwir_core::registry::Icon::Theme("image-x-generic".into()))
        );
        let here = get("Here").unwrap().unwrap();
        assert_eq!(
            (here.applies, here.id.as_str()),
            (Applies::Here, "file-manager-actions:here#here")
        );
        let texts = get("Texts").unwrap().unwrap();
        assert_eq!(
            (
                texts.count,
                texts.types.clone(),
                texts.runs,
                texts.keeps_terminal
            ),
            (
                Count::One,
                vec![".txt".to_owned(), ".md".to_owned()],
                Runs::Terminal,
                true
            )
        );
        let base = get("Base").unwrap().unwrap_err();
        assert!(
            base.contains("%b") && base.contains("FileManager-Actions format"),
            "{base}"
        );
        for (name, why) in [
            ("Desktop", "other desktops"),
            ("Missing", "“skwir-no-such-program”, which is not installed"),
            ("Remote", "places other than files"),
            ("Elsewhere", "a folder of its own"),
            ("Capable", "condition"),
            ("Under", "condition"),
            ("True", "condition"),
            ("Registered", "condition"),
            ("Mixed", "names and types together"),
            ("Each", "a terminal for each chosen item"),
        ] {
            let left = get(name).unwrap().unwrap_err();
            assert!(left.contains(why), "{name}: {left}");
        }
        // A terminal an item, for one item alone.
        let one = get("One").unwrap().unwrap();
        assert_eq!((one.runs, one.count), (Runs::Terminal, Count::One));
        // For what is chosen, by default, and on the folder's background.
        let both: Vec<(String, Applies)> = found
            .iter()
            .filter(|(label, _)| label == "Both")
            .map(|(_, action)| {
                let action = action.as_ref().unwrap();
                (action.id.clone(), action.applies)
            })
            .collect();
        assert_eq!(
            both,
            [
                ("file-manager-actions:both".to_owned(), Applies::Both),
                ("file-manager-actions:both#here".to_owned(), Applies::Here)
            ]
        );
        assert!(get("Running").unwrap().unwrap_err().contains("condition"));
        assert!(get("Negated").unwrap().unwrap_err().contains("!image/png"));
        assert!(get("Two").unwrap().unwrap_err().contains("profiles"));
        assert!(get("Off").is_none(), "one turned off is not listed");
    }

    fn found(dirs: &Dirs) -> Vec<(String, Result<Action, String>)> {
        read(dirs)
            .into_iter()
            .map(|f| (f.label.clone(), f.action.map_err(|why| why.english())))
            .collect()
    }

    fn runs(action: &Action, files: &[&str]) -> Vec<Vec<String>> {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        action
            .line
            .runs(&files)
            .into_iter()
            .map(|argv| argv.into_iter().map(|a| a.into_string().unwrap()).collect())
            .collect()
    }

    /// A line another file manager wrote with a backslash before a
    /// character that needs none (`tr\ue`) is read as the desktop reads
    /// it, never left out for what someone typing a line here is asked.
    #[test]
    fn a_found_line_s_backslash_is_read_as_the_desktop_reads_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            data: tmp.path().join("data"),
            config: tmp.path().join("config"),
        };
        write(
            &dirs.data.join("nemo/actions/escaped.nemo_action"),
            "[Nemo Action]\nName=Escaped\nExec=tr\\ue %F\nSelection=any\nExtensions=any;\n",
            false,
        );
        let found = found(&dirs);
        let (label, action) = &found[0];
        assert_eq!(label, "Escaped");
        let action = action.as_ref().unwrap();
        assert_eq!(runs(action, &["/p/a b.txt"]), [["true", "/p/a b.txt"]]);
    }

    /// A line that names no file is given none where its file manager
    /// gives none (Nemo, Thunar, PCManFM-Qt and Caja run it as written),
    /// the folder's background's included, and what is chosen where its
    /// runner adds it (Dolphin's KIO, as the desktop runs an entry).
    #[test]
    fn a_found_line_naming_no_file_is_given_what_its_file_manager_gives() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            data: tmp.path().join("data"),
            config: tmp.path().join("config"),
        };
        write(
            &dirs.data.join("kio/servicemenus/plain.desktop"),
            "[Desktop Entry]\nType=Service\nMimeType=all/all;\nActions=a;\n[Desktop Action a]\nName=Dolphin\nExec=true --plain\n",
            true,
        );
        write(
            &dirs.data.join("nemo/actions/plain.nemo_action"),
            "[Nemo Action]\nName=Nemo\nExec=true --plain\nSelection=any\nExtensions=any;\n",
            false,
        );
        write(
            &dirs.config.join("Thunar/uca.xml"),
            "<?xml version=\"1.0\"?>\n<actions><action><name>Thunar</name><unique-id>p</unique-id><command>true --plain</command><patterns>*</patterns><other-files/></action></actions>\n",
            false,
        );
        write(
            &dirs.data.join("file-manager/actions/plain.desktop"),
            "[Desktop Entry]\nType=Action\nName=Plain\nTargetLocation=true\nProfiles=p;\n[X-Action-Profile p]\nExec=true --plain\nPath=%d\n",
            false,
        );
        let found = found(&dirs);
        // Each of its actions: whether on the folder's background, and its
        // runs on one item.
        let given = |label: &str| -> Vec<(bool, Vec<Vec<String>>)> {
            found
                .iter()
                .filter(|(l, _)| l == label)
                .map(|(_, action)| {
                    let action = action.as_ref().unwrap();
                    (action.applies == Applies::Here, runs(action, &["/p/a b"]))
                })
                .collect()
        };
        let plain = || vec![vec!["true".to_owned(), "--plain".to_owned()]];
        let mut appended = plain();
        appended[0].push("/p/a b".to_owned());
        assert_eq!(given("Dolphin"), [(false, appended)]);
        assert_eq!(given("Nemo"), [(false, plain())]);
        assert_eq!(given("Thunar"), [(false, plain())]);
        assert_eq!(
            given("Plain"),
            [(false, plain()), (true, plain())],
            "for what is chosen and on the folder's background alike"
        );
    }

    #[test]
    fn every_file_manager_s_actions_are_read_into_one_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            data: tmp.path().join("data"),
            config: tmp.path().join("config"),
        };
        let menus = dirs.data.join("kio/servicemenus");
        write(
            &menus.join("convert.desktop"),
            "[Desktop Entry]\nType=Service\nMimeType=image/png;image/jpeg;\nActions=small;print;backup;\nX-KDE-Submenu=Convert\n\n[Desktop Action small]\nName=Make smaller\nIcon=transform-scale\nExec=true %F -resize 50%% small.png\n\n[Desktop Action print]\nName=Print\nExec=lpr %F | cat\n\n[Desktop Action backup]\nName=Back up\nExec=true %F \"$HOME/Backups\" '$1' \"\\\\$ kept\"\n",
            true,
        );
        // One of the same name in KDE's older folder, holding an action
        // more: the newer folder's file alone is read.
        write(
            &dirs.data.join("kservices5/ServiceMenus/convert.desktop"),
            "[Desktop Entry]\nType=Service\nMimeType=image/png;\nActions=small;older;\n\n[Desktop Action small]\nName=Make smaller\nExec=true %F\n\n[Desktop Action older]\nName=Older only\nExec=true %F\n",
            true,
        );
        write(
            &menus.join("plain.desktop"),
            "[Desktop Entry]\nMimeType=all/all;\nActions=a;\n[Desktop Action a]\nName=Unmarked\nExec=true %U\n",
            false,
        );
        write(
            &menus.join("running.desktop"),
            "[Desktop Entry]\nMimeType=inode/directory;\nX-KDE-ShowIfRunning=org.kde.konsole\nActions=a;\n[Desktop Action a]\nName=When running\nExec=true %F\n",
            true,
        );
        let actions = dirs.data.join("nemo/actions");
        write(
            &actions.join("count.nemo_action"),
            "[Nemo Action]\nName=Count lines\nIcon-Name=accessories-text-editor\nExec=wc -l %F\nSelection=m\nExtensions=txt;md;\n",
            false,
        );
        write(
            &actions.join("parent.nemo_action"),
            "[Nemo Action]\nName=In parent\nExec=tool %P\nSelection=any\nExtensions=any;\n",
            false,
        );
        write(
            &actions.join("script.nemo_action"),
            "[Nemo Action]\nName=Beside\nExec=<here.sh %F>\nSelection=s\nExtensions=dir;\n",
            false,
        );
        write(&actions.join("here.sh"), "#!/bin/sh\n", true);
        write(
            &actions.join("off.nemo_action"),
            "[Nemo Action]\nActive=false\nName=Off\nExec=tool %F\n",
            false,
        );
        write(
            &dirs.config.join("Thunar/uca.xml"),
            "<?xml version=\"1.0\"?>\n<actions>\n<action><icon>/usr/share/icons/gimp.png</icon><name>Edit in GIMP</name><unique-id>1-1</unique-id><command>true %F</command><patterns>*</patterns><image-files/><directories/></action>\n<action><name>Here</name><unique-id>2-2</unique-id><command>true %d</command><patterns>*</patterns><other-files/></action>\n<action><name>Texts</name><unique-id>3-3</unique-id><command>wc %f</command><patterns>*.txt;*.md</patterns><text-files/><range>1-1</range></action>\n<action><name>Open Terminal Here</name><unique-id>4-4</unique-id><command>skwir-no-such-exo-open --working-directory %f --launch TerminalEmulator</command><patterns>*</patterns><directories/></action>\n<action><name>First</name><unique-id>5-5</unique-id><command>true %f</command><patterns>*</patterns><other-files/></action>\n<action><name>Pair</name><unique-id>6-6</unique-id><command>true %u</command><patterns>*</patterns><other-files/><range>2-*</range></action>\n</actions>\n",
            false,
        );
        let scripts = dirs.data.join("nautilus/scripts");
        write(&scripts.join("Shout"), "#!/bin/sh\n", true);
        write(&scripts.join("Tools/Weigh"), "#!/bin/sh\n", true);
        write(&scripts.join("@Tools/Tally"), "#!/bin/sh\n", true);
        write(&scripts.join("notes.txt"), "not a script", false);

        let found = found(&dirs);
        let labels: Vec<&str> = found.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Make smaller",
                "Print",
                "Back up",
                "Unmarked",
                "When running",
                "Count lines",
                "In parent",
                "Beside",
                "Edit in GIMP",
                "Here",
                "Texts",
                "Open Terminal Here",
                "First",
                "Pair",
                "Tally",
                "Shout",
                "Weigh"
            ],
            "Nemo's action turned off is not listed; a file no script is none"
        );
        let get = |label: &str| found.iter().find(|(l, _)| l == label).unwrap().1.clone();
        let gone = get("Open Terminal Here").unwrap_err();
        assert!(
            gone.contains("skwir-no-such-exo-open") && gone.ends_with("which is not installed"),
            "a program not installed is not offered: {gone}"
        );

        let small = get("Make smaller").unwrap();
        assert_eq!(small.id, "dolphin:convert#small");
        // Its file manager's icon, a name of the desktop's theme.
        assert_eq!(
            small.icon,
            Some(skwir_core::registry::Icon::Theme("transform-scale".into()))
        );
        assert_eq!(
            (small.applies, small.types.clone()),
            (
                Applies::Files,
                vec!["image/png".into(), "image/jpeg".into()]
            )
        );
        assert_eq!(small.submenu.as_deref(), Some("Convert"));
        assert_eq!(
            runs(&small, &["/p/a b.png", "/p/c.png"]),
            [[
                "true",
                "/p/a b.png",
                "/p/c.png",
                "-resize",
                "50%",
                "small.png"
            ]]
        );
        assert!(
            get("Print")
                .unwrap_err()
                .contains("means something to a shell")
        );
        let backup = get("Back up").unwrap_err();
        assert!(
            backup.contains("“$” within double quotes"),
            "a shell would expand it there: {backup}"
        );
        assert_eq!(read_in_quotes("true '$1' \"\\$ kept\" \\$"), None);
        assert_eq!(read_in_quotes("true \"`date`\""), Some('`'));
        assert!(get("Unmarked").unwrap_err().contains("marked executable"));
        assert!(get("When running").unwrap_err().contains("condition"));

        let count = get("Count lines").unwrap();
        assert_eq!(
            count.icon,
            Some(skwir_core::registry::Icon::Theme(
                "accessories-text-editor".into()
            ))
        );
        assert_eq!(
            (count.applies, count.count, count.types.clone()),
            (
                Applies::Files,
                Count::Several,
                vec![".txt".into(), ".md".into()]
            )
        );
        assert!(get("In parent").unwrap_err().contains("%P"));
        let beside = get("Beside").unwrap();
        assert_eq!(
            (beside.applies, beside.count),
            (Applies::Folders, Count::One)
        );
        assert_eq!(
            runs(&beside, &["/p/d"])[0][0],
            actions.join("here.sh").to_string_lossy(),
            "a script beside the action"
        );

        let gimp = get("Edit in GIMP").unwrap();
        assert_eq!(gimp.id, "thunar:1-1");
        assert_eq!(gimp.icon, None, "a path is no theme's name");
        assert_eq!(
            (gimp.applies, gimp.types.clone()),
            (Applies::Both, vec!["image".into(), "folder".into()])
        );
        assert!(get("Here").unwrap_err().contains("%d"));
        let texts = get("Texts").unwrap();
        assert_eq!(
            (texts.applies, texts.count, texts.types.clone()),
            (
                Applies::Files,
                Count::One,
                vec![".txt".into(), ".md".into()]
            )
        );

        // Thunar's %f is the first chosen item alone, its command run once.
        let first = get("First").unwrap();
        assert_eq!((first.applies, first.count), (Applies::Files, Count::One));
        assert!(
            get("Pair").unwrap_err().contains("first of them alone"),
            "for several, given one: left out"
        );

        // A folder's name of `@`, kept as a name of the user's, no id of
        // one of the menu's submenus.
        let tally = get("Tally").unwrap();
        assert_eq!(tally.submenu.as_deref(), Some("@@Tools"));
        assert_eq!(
            skwir_core::settings::submenu_named("@@Tools"),
            Some("@Tools")
        );

        let weigh = get("Weigh").unwrap();
        assert_eq!(weigh.submenu.as_deref(), Some("Tools"));
        assert_eq!(weigh.id, "nautilus:Tools/Weigh");
        assert_eq!(
            runs(&weigh, &["/p/x"]),
            [[
                scripts.join("Tools/Weigh").to_string_lossy().into_owned(),
                "/p/x".to_owned()
            ]]
        );
    }
}
