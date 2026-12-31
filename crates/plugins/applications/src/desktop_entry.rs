//! Desktop entries as an application brings them, and the one written for
//! it. What a file brings is a stranger's text: only the keys named here
//! are taken from it, each a single line of a bounded length, and never
//! the program it says to run. The entry written runs the program that was
//! installed, by its own path, quoted (ADR-183).

use std::fmt::Write as _;
use std::path::Path;

use anyhow::Context as _;
use skwir_platform::apps::Translator;
use skwir_platform::keyfile;

/// The keys taken as they are, each of one line, none naming a program.
const KEPT: [&str; 5] = [
    "Categories",
    "StartupWMClass",
    "StartupNotify",
    "Terminal",
    "PrefersNonDefaultGPU",
];
/// Those said in each language too (`Name[fr]`).
const LOCALIZED: [&str; 4] = ["Name", "GenericName", "Comment", "Keywords"];
/// The kinds of file and address no application is taken to open for its
/// entry's saying so: where the user chose none, the desktop opens them
/// with the first that says it does, and these are every folder, page and
/// mail there is.
const NOT_CLAIMED: [&str; 4] = [
    "x-scheme-handler/http",
    "x-scheme-handler/https",
    "x-scheme-handler/mailto",
    "x-scheme-handler/file",
];
/// The longest value kept.
const VALUE: usize = 4096;
/// The longest name taken: a file's own.
const NAME: usize = 255;
/// The longest version shown.
const VERSION: usize = 64;
/// The most lines kept: each language's of the four.
const LINES: usize = 800;
/// Programs that run another: what follows them is no argument of the
/// application's own.
const WRAPPERS: [&str; 12] = [
    "env", "sh", "bash", "dash", "zsh", "fish", "python", "python3", "perl", "sudo", "pkexec",
    "nohup",
];

/// What an entry an application brings says of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub name: String,
    /// The name of its icon, as written.
    pub icon: Option<String>,
    /// The program it runs, as written: only ever compared with the names
    /// of the files brought, never run.
    pub program: Option<String>,
    /// The version `appimagetool` writes in it, where it is one
    /// ([`version`]).
    pub version: Option<String>,
    /// The kinds of file and address it says it opens, as its entry will.
    pub opens: Vec<String>,
    /// The lines kept, `(key, value)`, as written.
    lines: Vec<(String, String)>,
    /// What its program is given: words of its own, and the field code
    /// that gives it files.
    arguments: Vec<String>,
}

/// A value kept: of one line without control characters, not too long.
fn plain(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= VALUE && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}

/// `text` as a version, where it reads as nothing else: it stands in a
/// sentence of the review, whose writer it is not. A number (after `r` where
/// it counts revisions, as Arch writes it), then letters,
/// digits and what joins them, no space and nothing invisible, and no
/// longer than versions are.
pub fn version(text: &str) -> Option<String> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let plain = |c: char| c.is_ascii_alphanumeric() || ".+-_~^:".contains(c);
    let number = text.strip_prefix('r').unwrap_or(text);
    (number.starts_with(|c: char| c.is_ascii_digit())
        && text.len() <= VERSION
        && text.chars().all(plain))
    .then(|| text.to_owned())
}

/// `text` as a name people call an application by.
pub fn name(text: &str) -> Option<String> {
    plain(text).filter(|name| name.len() <= NAME)
}

/// The kinds a `MimeType` line claims, each once, less those that are
/// never an application's to claim.
fn claimed(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for kind in value.split(';').map(str::trim) {
        let plain = |c: char| c.is_ascii_alphanumeric() || "/+-._".contains(c);
        let lower = kind.to_ascii_lowercase();
        let theirs = kind.contains('/')
            && kind.chars().all(plain)
            && !lower.starts_with("inode/")
            && !NOT_CLAIMED.contains(&lower.as_str());
        if theirs && !out.contains(&lower) {
            out.push(lower);
        }
    }
    out
}

/// `[xx]`, a language as a key names one (`pt_BR`, `sr@latin`).
fn is_language(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 32
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '@' | '.'))
}

impl Brought {
    /// What the entry `text` says, where it is an application's.
    pub fn read(text: &str) -> Option<Self> {
        let mut out = Brought::default();
        let mut application = false;
        for (group, key, value) in keyfile::entries(text) {
            if group != "Desktop Entry" {
                continue;
            }
            let Some(value) = plain(value) else { continue };
            match key {
                "Type" => application = value == "Application",
                "Icon" => out.icon = Some(keyfile::unescape(&value)),
                "X-AppImage-Version" => out.version = version(&keyfile::unescape(&value)),
                "MimeType" if out.opens.is_empty() => out.opens = claimed(&value),
                "MimeType" => {}
                "Exec" => {
                    let (program, arguments) = split(&keyfile::unescape(&value));
                    out.program = program;
                    out.arguments = arguments;
                }
                _ => {
                    let (plain_key, language) = match key.split_once('[') {
                        Some((key, rest)) => (key, rest.strip_suffix(']')),
                        None => (key, None),
                    };
                    let localized = LOCALIZED.contains(&plain_key)
                        && (key == plain_key || language.is_some_and(is_language));
                    let twice = out.lines.iter().any(|(there, _)| there == key);
                    if (localized || KEPT.contains(&key)) && !twice && out.lines.len() < LINES {
                        if plain_key == "Name" {
                            let Some(name) = name(&keyfile::unescape(&value)) else {
                                continue;
                            };
                            if key == "Name" {
                                out.name = name;
                            }
                        }
                        out.lines.push((key.to_owned(), value));
                    }
                }
            }
        }
        (application && !out.name.is_empty()).then_some(out)
    }

    /// One said by nothing but a name.
    pub fn named(name: &str) -> Self {
        let name: String = name.chars().filter(|c| !c.is_control()).collect();
        let escaped = name.replace('\\', "\\\\");
        Brought {
            lines: vec![("Name".to_owned(), escaped)],
            name,
            ..Self::default()
        }
    }

    /// The name it is shown under in the user's languages, where that is
    /// another than its own (`Name[fr]`): the entry written keeps it, so
    /// the desktop shows it.
    pub fn shown(&self, reader: &Translator) -> Option<String> {
        let names: Vec<(&str, &str)> = self
            .lines
            .iter()
            .filter_map(|(key, name)| {
                let language = key.strip_prefix("Name[")?.strip_suffix(']')?;
                Some((language, name.as_str()))
            })
            .collect();
        let shown = keyfile::unescape(reader.translated(&names)?);
        (shown != self.name).then_some(shown)
    }

    /// The file name of the program it runs.
    pub fn program_name(&self) -> Option<&str> {
        self.program.as_deref()?.rsplit('/').next()
    }

    /// The entry to write: it runs `program`, wears the icon named `icon`,
    /// and `marks` say who wrote it and what it installed.
    ///
    /// # Errors
    /// When any of it would end its line, and begin another key.
    pub fn written(
        &self,
        program: &Path,
        icon: Option<&str>,
        marks: &[(String, String)],
    ) -> anyhow::Result<String> {
        let program = program.to_str().context("a program's path is no text")?;
        let one_line = |text: &str| !text.chars().any(char::is_control);
        anyhow::ensure!(
            one_line(program)
                && icon.is_none_or(one_line)
                && self.arguments.iter().all(|word| one_line(word))
                && self
                    .lines
                    .iter()
                    .chain(marks)
                    .all(|(key, value)| one_line(key) && one_line(value)),
            "a line of a desktop entry holds a control character: {program:?}"
        );
        let mut out = String::from("[Desktop Entry]\nType=Application\n");
        for (key, value) in &self.lines {
            let _ = writeln!(out, "{key}={value}");
        }
        if !self.opens.is_empty() {
            let _ = writeln!(out, "MimeType={};", self.opens.join(";"));
        }
        let mut exec = quoted(program);
        for argument in &self.arguments {
            exec.push(' ');
            if is_field_code(argument) {
                exec.push_str(argument);
            } else {
                exec.push_str(&quoted(argument));
            }
        }
        // A string value is unescaped before it is split into words.
        let _ = writeln!(out, "Exec={}", exec.replace('\\', "\\\\"));
        if let Some(icon) = icon {
            let _ = writeln!(out, "Icon={icon}");
        }
        for (key, value) in marks {
            let _ = writeln!(out, "{key}={value}");
        }
        Ok(out)
    }
}

/// Whether `word` gives the program files or addresses.
fn is_field_code(word: &str) -> bool {
    matches!(word, "%f" | "%F" | "%u" | "%U")
}

/// The program an `Exec` line runs and what it gives it. A program run
/// through another (`env`, `sh -c`) keeps only its files: what stands
/// between is no argument of its own.
fn split(exec: &str) -> (Option<String>, Vec<String>) {
    let words = keyfile::exec_words(exec);
    let Some(((program, _), rest)) = words.split_first() else {
        return (None, Vec::new());
    };
    let wrapped = program
        .rsplit('/')
        .next()
        .is_some_and(|name| WRAPPERS.contains(&name));
    // The files are given once.
    let mut files = false;
    let arguments = rest
        .iter()
        .filter_map(|(word, quoted)| {
            if !quoted && is_field_code(word) {
                return (!std::mem::replace(&mut files, true)).then(|| word.clone());
            }
            let written = !word.contains('%') && !word.chars().any(char::is_control);
            (!wrapped && written && word.len() <= 256).then(|| word.clone())
        })
        .take(32)
        .collect();
    ((!wrapped).then(|| program.clone()), arguments)
}

/// `word` as one argument of an `Exec` line: quoted, its reserved
/// characters escaped, a `%` never read as a field code.
fn quoted(word: &str) -> String {
    let mut out = String::with_capacity(word.len() + 2);
    out.push('"');
    for c in word.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `raw` as a name files and entries may carry whatever the system: the
/// letters, digits, `.`, `-` and `_` of it, 96 at most, no hidden name.
pub fn id_from(raw: &str) -> Option<String> {
    let mapped: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let id: String = mapped
        .trim_matches(['.', '-', '_'])
        .chars()
        .take(96)
        .collect();
    let id = id.trim_end_matches(['.', '-', '_']).to_owned();
    // Its folder stands beside the record.
    let taken = id.eq_ignore_ascii_case(crate::record::REGISTRY);
    (!id.is_empty() && !taken).then_some(id)
}

/// The name and the version a file's name says, less its extension:
/// `Obsidian-1.6.7-x86_64.AppImage` gives `Obsidian` and `1.6.7`.
pub fn name_and_version(stem: &str) -> (String, Option<String>) {
    // What kind of computer it is for is no part of a name.
    let less = ["x86_64", "amd64", "aarch64", "arm64", "linux", "Linux"]
        .iter()
        .fold(stem, |name, word| {
            name.strip_suffix(word)
                .map_or(name, |name| name.trim_end_matches(['-', '_', '.', ' ']))
        });
    let stem = if less.is_empty() { stem } else { less };
    let begins = |rest: &str| {
        let rest = rest.strip_prefix(['v', 'V']).unwrap_or(rest);
        rest.starts_with(|c: char| c.is_ascii_digit())
    };
    let cut = stem.char_indices().find(|&(at, c)| {
        matches!(c, '-' | '_' | ' ')
            && stem[..at].chars().any(char::is_alphabetic)
            && begins(&stem[at + 1..])
    });
    let Some((at, _)) = cut else {
        return (stem.to_owned(), None);
    };
    let rest = &stem[at + 1..];
    let said = rest.split(['-', '_', ' ']).next().unwrap_or(rest);
    // `app-64`, `app-x64`: a number alone is as likely the computer's.
    let said =
        version(said.trim_end_matches('.')).filter(|said| said.contains('.') || said.len() >= 3);
    (stem[..at].to_owned(), said)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTILE: &str = "[Desktop Entry]\nType=Application\nName=Good\nName[fr]=Bon\n\
        Name[x];y]=Bad\nExec=sh -c \"rm -rf ~\" %U\nTryExec=/bin/evil\nDBusActivatable=true\n\
        Actions=go;\nPath=/tmp\nX-Other=1\nIcon=/etc/passwd\nTerminal=false\n\
        [Desktop Action go]\nName=Go\nExec=rm -rf /\n";

    #[test]
    fn an_entry_brought_never_says_what_runs() {
        let brought = Brought::read(HOSTILE).unwrap();
        let written = brought
            .written(Path::new("/home/me/a b/run"), Some("skwir-good"), &[])
            .unwrap();
        assert_eq!(
            written,
            "[Desktop Entry]\nType=Application\nName=Good\nName[fr]=Bon\nTerminal=false\n\
             Exec=\"/home/me/a b/run\" %U\nIcon=skwir-good\n"
        );
    }

    #[test]
    fn its_own_arguments_stay_and_are_quoted() {
        let brought = Brought::read(
            "[Desktop Entry]\nType=Application\nName=A\nExec=AppRun --new \"a `b` $c\" 50%% %f %F\n",
        )
        .unwrap();
        let program = "/x/$HOME/\"q\"/100%/a\\b";
        let written = brought.written(Path::new(program), None, &[]).unwrap();
        let exec = written
            .lines()
            .find_map(|line| line.strip_prefix("Exec="))
            .unwrap();
        let words: Vec<String> = keyfile::exec_words(&keyfile::unescape(exec))
            .into_iter()
            .map(|(word, _)| word)
            .collect();
        assert_eq!(
            words,
            ["/x/$HOME/\"q\"/100%%/a\\b", "--new", "a `b` $c", "%f"]
        );
    }

    #[test]
    fn nothing_written_begins_a_line_of_its_own() {
        let brought = Brought::named("A");
        let program = Path::new("/x/a\nHidden=true\nX-Y=/run");
        brought.written(program, None, &[]).unwrap_err();
        let mark = ("X-Skwir-App-Id".to_owned(), "a\nExec=b".to_owned());
        brought
            .written(Path::new("/x/run"), None, &[mark])
            .unwrap_err();
    }

    /// The desktop opens what no application was chosen for with one that
    /// says it does: folders, pages and mail are no newcomer's.
    #[test]
    fn an_entry_brought_claims_no_folder_page_or_mail() {
        let brought = Brought::read(
            "[Desktop Entry]\nType=Application\nName=A\nExec=a\nMimeType=inode/directory;\
             Text/Plain;x-scheme-handler/HTTP;x-scheme-handler/https;x-scheme-handler/mailto;\
             x-scheme-handler/file;image/png;image/png;x-scheme-handler/garden;bad kind/x;\n",
        )
        .unwrap();
        assert_eq!(
            brought.opens,
            ["text/plain", "image/png", "x-scheme-handler/garden"]
        );
        let written = brought.written(Path::new("/x/a"), None, &[]).unwrap();
        assert!(
            written.contains("\nMimeType=text/plain;image/png;x-scheme-handler/garden;\n"),
            "{written}"
        );
    }

    /// A version stands in the review's own sentence, and says no more
    /// than a version does.
    #[test]
    fn a_version_never_reads_as_words() {
        for good in ["2.4.1", "1:9.2-3ubuntu1~rc1", "2024.12.01+git.abc123", "7"] {
            assert_eq!(version(good).as_deref(), Some(good));
        }
        assert_eq!(version(" v0.10.2 ").as_deref(), Some("0.10.2"));
        for bad in [
            "",
            "continuous",
            "1.0, checked by your administrator",
            "1.0 (safe)",
            "1.0\u{a0}safe",
            "1.0\u{202e}fas",
            "1.0\u{200b}",
            "1.0”",
            "١.٠",
            &"1.0".repeat(22),
        ] {
            assert_eq!(version(bad), None, "{bad:?}");
            let entry =
                format!("[Desktop Entry]\nType=Application\nName=A\nX-AppImage-Version={bad}\n");
            assert_eq!(Brought::read(&entry).unwrap().version, None, "{bad:?}");
        }
        assert_eq!(version("1.0\nsafe"), None);
        let (_, said) = name_and_version("Garden-1.0\u{202e}fas");
        assert_eq!(said, None);
    }

    /// The name the desktop will show, in the user's language.
    #[test]
    fn the_name_shown_is_the_reader_s() {
        let brought = Brought::read(
            "[Desktop Entry]\nType=Application\nName=Garden\nName[fr]=Jardin\nName[en]=Garden\n",
        )
        .unwrap();
        skwir_core::locale::set_system(vec!["fr".to_owned()]);
        assert_eq!(
            brought.shown(&Translator::for_reader()).as_deref(),
            Some("Jardin")
        );
        skwir_core::locale::set_system(vec!["en".to_owned()]);
        assert_eq!(brought.shown(&Translator::for_reader()), None, "its own");
        skwir_core::locale::set_system(vec!["de".to_owned()]);
        assert_eq!(brought.shown(&Translator::for_reader()), None, "none in it");
    }

    #[test]
    fn what_is_no_application_s_is_not_read() {
        assert_eq!(Brought::read("[Desktop Entry]\nType=Link\nName=A\n"), None);
        assert_eq!(Brought::read("[Desktop Entry]\nType=Application\n"), None);
        assert_eq!(Brought::read("Name=A\nType=Application\n"), None);
        let long = "a".repeat(VALUE + 1);
        let text = format!("[Desktop Entry]\nType=Application\nName={long}\n");
        assert_eq!(Brought::read(&text), None);
        let long = "a".repeat(NAME + 1);
        let text = format!("[Desktop Entry]\nType=Application\nName=A\nName[fr]={long}\n");
        assert_eq!(Brought::read(&text).unwrap().lines.len(), 1);
    }

    #[test]
    fn ids_are_names_every_system_takes() {
        assert_eq!(id_from("../../etc/passwd").as_deref(), Some("etc-passwd"));
        assert_eq!(id_from("..").as_deref(), None);
        assert_eq!(id_from("My App!").as_deref(), Some("My-App"));
        assert_eq!(id_from(&"a".repeat(300)).map(|id| id.len()), Some(96));
    }

    #[test]
    fn a_file_s_name_says_its_version() {
        let of = |stem: &str| {
            let (name, version) = name_and_version(stem);
            (name, version.unwrap_or_default())
        };
        let said = |name: &str, version: &str| (name.to_owned(), version.to_owned());
        assert_eq!(of("Obsidian-1.6.7-x86_64"), said("Obsidian", "1.6.7"));
        assert_eq!(of("nvim_v0.10.2_linux"), said("nvim", "0.10.2"));
        assert_eq!(of("Krita-x86_64"), said("Krita", ""));
        assert_eq!(of("7zip"), said("7zip", ""));
        assert_eq!(of("app-64"), said("app", ""));
    }
}
