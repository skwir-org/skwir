//! Which terminal the user chose, on a free desktop (#60). Asked in turn:
//! `$TERMINAL`; the default-terminal lists (`xdg-terminals.list`, the
//! desktop's own first, as `xdg-terminal-exec` reads them); the desktop's
//! own setting (Cinnamon's and MATE's `GSettings`, GNOME's older one,
//! Plasma's `kdeglobals`, Xfce's preferred applications);
//! `x-terminal-emulator` (Debian's alternatives); then a list of terminals
//! Skwir knows. Each answer is a terminal that is installed, with the
//! words that make it run a command where its source says them. Read on a
//! worker: it reads files and asks `gsettings`.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::keyfile;

/// A terminal chosen, and how it runs a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Terminal {
    /// Its program and the words its source gives it (an entry's `Exec`,
    /// a setting's command line).
    pub(crate) argv: Vec<OsString>,
    /// What goes before a command it runs, where its source says it
    /// (`exec-arg`, `X-TerminalArgExec`, Xfce's `%s`): `-x`, `--`.
    pub(crate) runs_with: Option<Vec<OsString>>,
}

impl Terminal {
    fn named(program: impl Into<OsString>) -> Self {
        Terminal {
            argv: vec![program.into()],
            runs_with: None,
        }
    }

    /// Its program alone, what its source said beside it left out: for a
    /// terminal whose way to run a command Skwir knows.
    pub(crate) fn program(program: &OsStr) -> Self {
        Self::named(program)
    }

    /// Its program's file name, for the terminals whose way to wait for a
    /// command Skwir knows.
    pub(crate) fn name(&self) -> String {
        self.argv
            .first()
            .and_then(|p| Path::new(p).file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// The terminals Skwir knows, asked last, newest kinds first, then the
/// desktops' own, `xterm` last.
const KNOWN: [&str; 15] = [
    "kitty",
    "ghostty",
    "alacritty",
    "foot",
    "wezterm",
    "ptyxis",
    "kgx",
    "gnome-terminal",
    "konsole",
    "xfce4-terminal",
    "mate-terminal",
    "tilix",
    "qterminal",
    "lxterminal",
    "xterm",
];

/// Where the answers are read: the session's, or a test's.
pub(crate) struct Sources<'a> {
    pub(crate) terminal_variable: Option<OsString>,
    /// `$XDG_CURRENT_DESKTOP`, split.
    pub(crate) desktops: Vec<String>,
    /// The user's configuration folder, then the system's.
    pub(crate) config: Vec<PathBuf>,
    /// The user's data folder, then the system's.
    pub(crate) data: Vec<PathBuf>,
    /// A `GSettings` string.
    pub(crate) gsettings: &'a dyn Fn(&str, &str) -> Option<String>,
    /// Plasma's `kdeglobals` setting of `[General]`.
    pub(crate) kdeglobals: &'a dyn Fn(&str) -> Option<String>,
    /// Whether a program is installed.
    pub(crate) installed: &'a dyn Fn(&OsString) -> bool,
}

impl Sources<'_> {
    /// The session's.
    pub(crate) fn session<R>(then: impl FnOnce(&Sources<'_>) -> R) -> R {
        let config: Vec<PathBuf> = crate::xdg::config_home()
            .into_iter()
            .chain(crate::xdg::config_dirs())
            .collect();
        let data: Vec<PathBuf> = crate::xdg::data_home()
            .into_iter()
            .chain(crate::xdg::data_dirs())
            .collect();
        let gsettings = |schema: &str, key: &str| crate::desktop_settings::gsettings(schema, key);
        let kdeglobals = |key: &str| {
            crate::desktop_settings::kconfig_value(
                &crate::desktop_settings::kdeglobals_cascade(),
                "General",
                key,
            )
        };
        let installed = |program: &OsString| skwir_core::os_path::find_program(program).is_some();
        then(&Sources {
            terminal_variable: std::env::var_os("TERMINAL").filter(|t| !t.is_empty()),
            desktops: crate::apps::current_desktops(),
            config,
            data,
            gsettings: &gsettings,
            kdeglobals: &kdeglobals,
            installed: &installed,
        })
    }
}

/// The terminal the user chose, else one installed.
pub(crate) fn chosen(sources: &Sources<'_>) -> Option<Terminal> {
    if let Some(variable) = &sources.terminal_variable {
        return Some(Terminal::named(variable.clone()));
    }
    let installed = |t: &Terminal| t.argv.first().is_some_and(|p| (sources.installed)(p));
    listed(sources)
        .or_else(|| desktop_setting(sources).filter(installed))
        .or_else(|| {
            let debian = OsString::from("x-terminal-emulator");
            // Debian's policy: it runs what follows `-e`.
            (sources.installed)(&debian).then(|| Terminal {
                argv: vec![debian],
                runs_with: Some(vec!["-e".into()]),
            })
        })
        .or_else(|| {
            KNOWN
                .iter()
                .map(|name| OsString::from(*name))
                .find(|name| (sources.installed)(name))
                .map(Terminal::named)
        })
}

/// The first terminal of the default-terminal lists whose entry is
/// installed: `<desktop>-xdg-terminals.list` for each desktop the session
/// names, then `xdg-terminals.list`, in each configuration folder, then
/// in each data folder's `xdg-terminal-exec`. A line is a desktop entry's
/// id, perhaps with an action after `:` (its entry's command is run).
fn listed(sources: &Sources<'_>) -> Option<Terminal> {
    let names: Vec<String> = sources
        .desktops
        .iter()
        .map(|d| format!("{}-xdg-terminals.list", d.to_ascii_lowercase()))
        .chain(std::iter::once("xdg-terminals.list".to_owned()))
        .collect();
    let folders = sources
        .config
        .iter()
        .cloned()
        .chain(sources.data.iter().map(|d| d.join("xdg-terminal-exec")));
    let applications: Vec<PathBuf> = sources
        .data
        .iter()
        .map(|d| d.join("applications"))
        .collect();
    for folder in folders {
        for name in &names {
            let Ok(text) =
                crate::file::read_regular_text(&folder.join(name), crate::file::DESKTOP_FILE)
            else {
                continue;
            };
            for line in text.lines().map(str::trim) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let id = line.split_once(':').map_or(line, |(id, _)| id).trim();
                if let Some(terminal) = entry(&applications, id)
                    && terminal
                        .argv
                        .first()
                        .is_some_and(|p| (sources.installed)(p))
                {
                    return Some(terminal);
                }
            }
        }
    }
    None
}

/// The terminal a desktop entry `id` runs, found in `applications` as the
/// specification finds an id (`a-b.desktop` may be `a/b.desktop`): its
/// command without field codes, and what runs a command
/// (`X-TerminalArgExec`, `-e` where it says none).
fn entry(applications: &[PathBuf], id: &str) -> Option<Terminal> {
    if !id.ends_with(".desktop") || id.contains('/') {
        return None;
    }
    let text = applications.iter().find_map(|dir| {
        id_paths(dir, id)
            .into_iter()
            .find_map(|path| crate::file::read_regular_text(&path, crate::file::DESKTOP_FILE).ok())
    })?;
    terminal_of_entry(&text)
}

/// Where an entry of `id` may be below `dir`: `a-b-c.desktop` as it is,
/// or with a dash read as a folder (`a/b-c.desktop`, `a/b/c.desktop`).
fn id_paths(dir: &Path, id: &str) -> Vec<PathBuf> {
    let mut paths = vec![dir.join(id)];
    let mut queue = vec![(dir.to_path_buf(), id.to_owned())];
    while let Some((at, rest)) = queue.pop() {
        for (i, _) in rest.match_indices('-') {
            let (folder, name) = (&rest[..i], &rest[i + 1..]);
            let below = at.join(folder);
            paths.push(below.join(name));
            if paths.len() < 32 {
                queue.push((below, name.to_owned()));
            }
        }
    }
    paths
}

/// The terminal an entry's text says, if it is an application shown.
fn terminal_of_entry(text: &str) -> Option<Terminal> {
    let mut exec = None;
    let mut runs_with = None;
    let mut application = false;
    for (group, key, value) in keyfile::entries(text) {
        if group != "Desktop Entry" {
            continue;
        }
        match key {
            "Type" => application = value.trim() == "Application",
            "Hidden" if keyfile::is_true(value) => return None,
            "Exec" if exec.is_none() => exec = Some(keyfile::unescape(value)),
            "X-TerminalArgExec" => {
                runs_with = Some(keyfile::unescape(value));
            }
            _ => {}
        }
    }
    if !application {
        return None;
    }
    let argv: Vec<OsString> = keyfile::exec_words(&exec?)
        .into_iter()
        // Field codes, which a terminal opened in a folder is given none of.
        .filter(|(word, quoted)| *quoted || !word.starts_with('%'))
        .map(|(word, _)| word.into())
        .collect();
    if argv.is_empty() {
        return None;
    }
    let runs_with = runs_with.map_or_else(|| vec![OsString::from("-e")], |words| words_of(&words));
    Some(Terminal {
        argv,
        runs_with: Some(runs_with),
    })
}

/// A command line's words.
fn words_of(line: &str) -> Vec<OsString> {
    keyfile::exec_words(line)
        .into_iter()
        .map(|(word, _)| word.into())
        .collect()
}

/// The terminal the desktop's own setting names, as its file manager
/// reads it.
fn desktop_setting(sources: &Sources<'_>) -> Option<Terminal> {
    sources
        .desktops
        .iter()
        .find_map(|desktop| match desktop.to_ascii_lowercase().as_str() {
            "x-cinnamon" | "cinnamon" => gsettings_terminal(
                sources,
                "org.cinnamon.desktop.default-applications.terminal",
            ),
            "mate" => gsettings_terminal(sources, "org.mate.applications-terminal"),
            "gnome" | "gnome-classic" | "gnome-flashback" | "unity" | "budgie"
            | "budgie-desktop" | "pantheon" => {
                gsettings_terminal(sources, "org.gnome.desktop.default-applications.terminal")
            }
            "kde" => (sources.kdeglobals)("TerminalApplication")
                .map(|line| words_of(&line))
                .filter(|argv| !argv.is_empty())
                .map(|argv| Terminal {
                    argv,
                    runs_with: None,
                }),
            "xfce" => xfce(sources),
            _ => None,
        })
}

/// `exec` and `exec-arg` of a `GSettings` schema.
fn gsettings_terminal(sources: &Sources<'_>, schema: &str) -> Option<Terminal> {
    let argv = words_of(&(sources.gsettings)(schema, "exec")?);
    if argv.is_empty() {
        return None;
    }
    let runs_with = (sources.gsettings)(schema, "exec-arg")
        .map(|arg| words_of(&arg))
        .filter(|words| !words.is_empty());
    Some(Terminal { argv, runs_with })
}

/// Xfce's preferred terminal: `helpers.rc`'s `TerminalEmulator`, a helper
/// whose `X-XFCE-Commands` is its program and whose
/// `X-XFCE-CommandsWithParameter` says what goes before a command (`%s`).
fn xfce(sources: &Sources<'_>) -> Option<Terminal> {
    let chosen = sources.config.iter().find_map(|dir| {
        let text = crate::file::read_regular_text(
            &dir.join("xfce4/helpers.rc"),
            crate::file::DESKTOP_FILE,
        )
        .ok()?;
        keyfile::entries(&text)
            .find(|(_, key, _)| *key == "TerminalEmulator")
            .map(|(_, _, value)| value.trim().to_owned())
            .filter(|v| !v.is_empty())
    })?;
    if chosen.contains('/') {
        return None;
    }
    let helper = format!("xfce4/helpers/{chosen}.desktop");
    let text = sources.config.iter().chain(&sources.data).find_map(|dir| {
        crate::file::read_regular_text(&dir.join(&helper), crate::file::DESKTOP_FILE).ok()
    })?;
    let (mut commands, mut with_parameter, mut binaries) = (None, None, Vec::new());
    for (group, key, value) in keyfile::entries(&text) {
        if group != "Desktop Entry" {
            continue;
        }
        match key {
            "X-XFCE-Commands" => commands = keyfile::list(value).into_iter().next(),
            "X-XFCE-CommandsWithParameter" => {
                with_parameter = keyfile::list(value).into_iter().next();
            }
            "X-XFCE-Binaries" => binaries = keyfile::list(value),
            _ => {}
        }
    }
    // `%B` is the first of its programs installed, as Xfce reads it: its
    // own helpers all say `%B;` and `%B -x %s;`.
    let binary = binaries
        .into_iter()
        .map(OsString::from)
        .find(|program| (sources.installed)(program));
    let program = |words: Vec<OsString>| -> Option<Vec<OsString>> {
        words
            .into_iter()
            .map(|word| {
                if word == "%B" {
                    binary.clone()
                } else {
                    Some(word)
                }
            })
            .collect()
    };
    let argv = program(words_of(&commands?))?;
    if argv.is_empty() {
        return None;
    }
    let runs_with = with_parameter.and_then(|line| {
        let words = program(words_of(&line))?;
        let at = words
            .iter()
            .position(|w| w.to_string_lossy().contains("%s"))?;
        // Between the program and the command: `xfce4-terminal -x "%s"`.
        Some(words.get(1..at)?.to_vec()).filter(|w| !w.is_empty())
    });
    Some(Terminal { argv, runs_with })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        dir: tempfile::TempDir,
        installed: Vec<&'static str>,
        gsettings: Vec<(&'static str, &'static str, &'static str)>,
        kde: Option<&'static str>,
        desktops: Vec<String>,
        variable: Option<&'static str>,
    }

    impl Fake {
        fn new(desktops: &str) -> Self {
            Fake {
                dir: tempfile::tempdir().unwrap(),
                installed: Vec::new(),
                gsettings: Vec::new(),
                kde: None,
                desktops: desktops
                    .split(':')
                    .filter(|d| !d.is_empty())
                    .map(str::to_owned)
                    .collect(),
                variable: None,
            }
        }

        fn config(&self) -> PathBuf {
            self.dir.path().join("config ü")
        }

        fn data(&self) -> PathBuf {
            self.dir.path().join("data 'x'")
        }

        fn write(path: PathBuf, text: &str) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }

        fn chosen(&self) -> Option<Terminal> {
            let gsettings = |schema: &str, key: &str| {
                self.gsettings
                    .iter()
                    .find(|(s, k, _)| *s == schema && *k == key)
                    .map(|(_, _, v)| (*v).to_owned())
            };
            let kdeglobals =
                |key: &str| (key == "TerminalApplication").then_some(self.kde?.to_owned());
            let installed = |p: &OsString| {
                let name = Path::new(p)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                self.installed.contains(&name.as_str())
            };
            chosen(&Sources {
                terminal_variable: self.variable.map(OsString::from),
                desktops: self.desktops.clone(),
                config: vec![self.config()],
                data: vec![self.data()],
                gsettings: &gsettings,
                kdeglobals: &kdeglobals,
                installed: &installed,
            })
        }
    }

    fn argv(t: &Terminal) -> Vec<String> {
        t.argv
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    fn runs_with(t: &Terminal) -> Option<Vec<String>> {
        t.runs_with
            .as_ref()
            .map(|w| w.iter().map(|a| a.to_string_lossy().into_owned()).collect())
    }

    /// Mint 27: no terminal Skwir knows but `xterm`, Cinnamon's setting
    /// naming its own (#60).
    #[test]
    fn cinnamon_s_setting_is_asked_before_the_list() {
        let mut fake = Fake::new("X-Cinnamon");
        fake.installed = vec!["velocitty", "xterm"];
        fake.gsettings = vec![
            (
                "org.cinnamon.desktop.default-applications.terminal",
                "exec",
                "velocitty",
            ),
            (
                "org.cinnamon.desktop.default-applications.terminal",
                "exec-arg",
                "--",
            ),
        ];
        let t = fake.chosen().unwrap();
        assert_eq!(argv(&t), ["velocitty"]);
        assert_eq!(runs_with(&t).unwrap(), ["--"]);
    }

    #[test]
    fn a_setting_naming_a_terminal_not_installed_is_passed_over() {
        let mut fake = Fake::new("ubuntu:GNOME");
        fake.installed = vec!["ptyxis", "xterm"];
        fake.gsettings = vec![(
            "org.gnome.desktop.default-applications.terminal",
            "exec",
            "gnome-terminal",
        )];
        assert_eq!(argv(&fake.chosen().unwrap()), ["ptyxis"]);
    }

    #[test]
    fn the_variable_comes_first() {
        let mut fake = Fake::new("X-Cinnamon");
        fake.variable = Some("foot");
        fake.gsettings = vec![(
            "org.cinnamon.desktop.default-applications.terminal",
            "exec",
            "velocitty",
        )];
        assert_eq!(argv(&fake.chosen().unwrap()), ["foot"]);
    }

    #[test]
    fn the_lists_come_before_the_desktop_s_setting_its_own_first() {
        let mut fake = Fake::new("GNOME");
        fake.installed = vec!["ptyxis", "kitty", "gnome-terminal"];
        fake.gsettings = vec![(
            "org.gnome.desktop.default-applications.terminal",
            "exec",
            "gnome-terminal",
        )];
        Fake::write(
            fake.config().join("xdg-terminals.list"),
            "# chosen\nkitty.desktop\n",
        );
        Fake::write(
            fake.config().join("gnome-xdg-terminals.list"),
            "missing.desktop\n\norg.gnome.Ptyxis.desktop:new-window\n",
        );
        Fake::write(
            fake.data().join("applications/org.gnome.Ptyxis.desktop"),
            "[Desktop Entry]\nType=Application\nName=Ptyxis\nExec=ptyxis --new-window %U\nX-TerminalArgExec=--\n",
        );
        Fake::write(
            fake.data().join("applications/kitty.desktop"),
            "[Desktop Entry]\nType=Application\nExec=kitty\n",
        );
        let t = fake.chosen().unwrap();
        assert_eq!(argv(&t), ["ptyxis", "--new-window"]);
        assert_eq!(runs_with(&t).unwrap(), ["--"]);
        // Without the desktop's list, the other; its entry says no flag.
        std::fs::remove_file(fake.config().join("gnome-xdg-terminals.list")).unwrap();
        let t = fake.chosen().unwrap();
        assert_eq!(argv(&t), ["kitty"]);
        assert_eq!(runs_with(&t).unwrap(), ["-e"]);
    }

    #[test]
    fn an_entry_id_is_found_in_a_folder_its_dash_names() {
        let fake = Fake::new("");
        Fake::write(
            fake.data().join("applications/vendor/term-plus.desktop"),
            "[Desktop Entry]\nType=Application\nExec=term-plus\n",
        );
        let t = entry(
            &[fake.data().join("applications")],
            "vendor-term-plus.desktop",
        )
        .unwrap();
        assert_eq!(argv(&t), ["term-plus"]);
        assert!(entry(&[fake.data().join("applications")], "../x.desktop").is_none());
    }

    #[test]
    fn plasma_s_and_xfce_s_choices_are_read() {
        let mut fake = Fake::new("KDE");
        fake.installed = vec!["konsole", "xterm"];
        fake.kde = Some("konsole --separate");
        assert_eq!(argv(&fake.chosen().unwrap()), ["konsole", "--separate"]);

        let mut fake = Fake::new("XFCE");
        fake.installed = vec!["xfce4-terminal", "xterm"];
        Fake::write(
            fake.config().join("xfce4/helpers.rc"),
            "TerminalEmulator=xfce4-terminal\n",
        );
        Fake::write(
            fake.data().join("xfce4/helpers/xfce4-terminal.desktop"),
            "[Desktop Entry]\nX-XFCE-Commands=xfce4-terminal;\nX-XFCE-CommandsWithParameter=xfce4-terminal -x \"%s\";\n",
        );
        let t = fake.chosen().unwrap();
        assert_eq!(argv(&t), ["xfce4-terminal"]);
        assert_eq!(runs_with(&t).unwrap(), ["-x"]);
        // As Xfce's own helpers say it: the program by `%B`, the first of
        // its binaries installed.
        Fake::write(
            fake.data().join("xfce4/helpers/xfce4-terminal.desktop"),
            "[Desktop Entry]\nX-XFCE-Binaries=Terminal;xfce4-terminal;\nX-XFCE-Commands=%B;\nX-XFCE-CommandsWithParameter=%B -x %s;\n",
        );
        let t = fake.chosen().unwrap();
        assert_eq!(argv(&t), ["xfce4-terminal"]);
        assert_eq!(runs_with(&t).unwrap(), ["-x"]);
    }

    #[test]
    fn debian_s_alternative_then_the_list() {
        let mut fake = Fake::new("Hyprland");
        fake.installed = vec!["x-terminal-emulator", "foot"];
        let t = fake.chosen().unwrap();
        assert_eq!(argv(&t), ["x-terminal-emulator"]);
        assert_eq!(runs_with(&t).unwrap(), ["-e"]);
        fake.installed = vec!["foot", "xterm"];
        assert_eq!(argv(&fake.chosen().unwrap()), ["foot"]);
        fake.installed = vec![];
        assert!(fake.chosen().is_none());
    }
}
