//! A command line in the desktop's `Exec` grammar (the Desktop Entry
//! specification's "The Exec key"): what an application's entry runs
//! ([`crate::apps::Application`]) and what a custom action runs (ADR-152).
//! No shell reads it. Its words are the program and its arguments, and a
//! field code stands for whole arguments (a file's path or its URI), so a
//! name, whatever it holds, never becomes a command.
//!
//! An entry's line is read as the desktop reads it ([`Line::desktop`]):
//! leniently, a code it does not know expanding to nothing, the files
//! appended where it names none. A line someone types is read strictly
//! ([`Line::typed`]). What a shell would read and nothing here does (a
//! pipe, a variable, `~`), a code the line cannot mean and a quote left
//! open are refused, each saying what to write instead, and nothing is
//! appended that the line does not name.

use crate::keyfile;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What a typed line may not hold outside quotes: the specification's
/// reserved characters that a shell would read (spaces, quotes and the
/// backslash are its grammar's own).
const SHELLS: &[char] = &[
    '|', '>', '<', ';', '&', '$', '`', '*', '?', '~', '#', '(', ')',
];

/// A part of an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    /// `%f` (or `%u`, its URI): the run's file.
    File {
        uri: bool,
    },
    /// `%F` (or `%U`), an argument of its own: every file of the run.
    Files {
        uri: bool,
    },
    /// `%i`, an argument of its own: `--icon` and the entry's icon.
    Icon,
    /// `%k`: where the entry is.
    Path(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Arg {
    pieces: Vec<Piece>,
    /// Quoted: given even when empty, as written.
    quoted: bool,
}

/// What an entry's `%c`, `%i` and `%k` stand for.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    /// `%c`: its name.
    pub name: &'a str,
    /// `%i`: its icon.
    pub icon: Option<&'a str>,
    /// `%k`: where its desktop file is.
    pub source: &'a Path,
    /// Whether `%u` and `%U` give `file://` addresses. An application's
    /// entry is given paths, as `GLib` gives them, unless it asks for
    /// addresses (`X-GIO-NoFuse`): the specification allows either, and
    /// some programs read a path alone (Mint's package installer quits on
    /// an address). An action another file manager keeps (Dolphin's) is
    /// still given addresses.
    pub addresses: bool,
}

/// A command line read in the `Exec` grammar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    args: Vec<Arg>,
    icon: Option<String>,
    /// Whether the files are appended where it names none: an entry's
    /// line, as the desktop runs it.
    appends: bool,
}

impl Line {
    /// An application's `Exec`, unescaped as a string value, read as the
    /// desktop reads it: a code it does not know, or one where it means
    /// nothing (`%F` inside a word), expands to nothing, and an argument
    /// left empty is dropped; quoted words keep their characters, `%%`
    /// aside.
    #[must_use]
    pub fn desktop(exec: &str, entry: Entry<'_>) -> Self {
        let mut args = Vec::new();
        for (word, quoted) in keyfile::exec_words(exec) {
            if quoted {
                args.push(Arg {
                    pieces: vec![Piece::Text(word.replace("%%", "%"))],
                    quoted: true,
                });
                continue;
            }
            let alone = match word.as_str() {
                "%F" => Some(Piece::Files { uri: false }),
                "%U" => Some(Piece::Files {
                    uri: entry.addresses,
                }),
                "%i" => Some(Piece::Icon),
                _ => None,
            };
            if let Some(piece) = alone {
                args.push(Arg {
                    pieces: vec![piece],
                    quoted: false,
                });
                continue;
            }
            let mut pieces = Vec::new();
            let mut literal = String::new();
            let mut chars = word.chars();
            while let Some(c) = chars.next() {
                if c != '%' {
                    literal.push(c);
                    continue;
                }
                match chars.next() {
                    Some(code @ ('f' | 'u')) => {
                        flush(&mut pieces, &mut literal);
                        pieces.push(Piece::File {
                            uri: code == 'u' && entry.addresses,
                        });
                    }
                    Some('c') => literal.push_str(entry.name),
                    Some('k') => {
                        flush(&mut pieces, &mut literal);
                        pieces.push(Piece::Path(entry.source.to_path_buf()));
                    }
                    Some('%') => literal.push('%'),
                    // Deprecated codes, and the ones that stand alone
                    // when not a whole argument, expand to nothing.
                    _ => {}
                }
            }
            flush(&mut pieces, &mut literal);
            args.push(Arg {
                pieces,
                quoted: false,
            });
        }
        Line {
            args,
            icon: entry.icon.map(str::to_owned),
            appends: true,
        }
    }

    /// A line someone typed, read strictly: it starts with the program;
    /// `%f`, `%u`, `%F` and `%U` name the files, once at most, outside
    /// quotes, the last two as arguments of their own; `%%` is a percent
    /// sign; what a shell would read is quoted. Nothing is appended that
    /// it does not name.
    ///
    /// # Errors
    /// What it holds that the grammar refuses, saying what to write
    /// instead.
    pub fn typed(text: &str) -> anyhow::Result<Self> {
        Self::read_strictly(text, Escapes::Typed)
    }

    /// A line another file manager wrote (an entry's `Exec`, a Nemo or
    /// Thunar action's), refused as [`Line::typed`] refuses a line but for
    /// a backslash outside quotes before a character that needs none,
    /// which there keeps it as the desktop reads an entry's (`\a` is `a`,
    /// as `GLib` has it): it was not typed here, and cannot be edited where
    /// it is said.
    ///
    /// # Errors
    /// As [`Line::typed`].
    pub fn imported(text: &str) -> anyhow::Result<Self> {
        Self::read_strictly(text, Escapes::Desktop)
    }

    fn read_strictly(text: &str, escapes: Escapes) -> anyhow::Result<Self> {
        let words = split(text, escapes)?;
        let mut args = Vec::with_capacity(words.len());
        let mut codes = 0usize;
        for (at, word) in words.iter().enumerate() {
            let arg = typed_arg(word, &mut codes)?;
            if at == 0 && (arg.names_files() || arg.is_blank()) {
                anyhow::bail!(skwir_core::words!(
                    exec_program_first = "the line starts with the program to run",
                    note = "An error in a command line someone typed (a custom action's): its first word is a field code or empty, not a program."
                ));
            }
            args.push(arg);
        }
        if args.is_empty() {
            anyhow::bail!(skwir_core::words!(
                exec_empty = "the line is empty: it starts with the program to run",
                note = "An error in a command line someone typed (a custom action's): nothing was written."
            ));
        }
        if codes > 1 {
            anyhow::bail!(skwir_core::words!(
                exec_one_code = "a line names its files once, with one of %f, %u, %F or %U",
                note = "An error in a command line someone typed (a custom action's). %f, %u, %F and %U are field codes: keep them as written."
            ));
        }
        Ok(Line {
            args,
            icon: None,
            appends: false,
        })
    }

    /// The program it starts, as written: its first word.
    #[must_use]
    pub fn program(&self) -> Option<OsString> {
        self.expand(&[]).into_iter().next()
    }

    /// Whether it names the files, with `%f`, `%u`, `%F` or `%U`.
    #[must_use]
    pub fn names_files(&self) -> bool {
        self.args.iter().any(Arg::names_files)
    }

    /// Whether every file of a run is given at once (`%F` or `%U`), else
    /// one run per file.
    #[must_use]
    pub fn takes_many(&self) -> bool {
        self.args
            .iter()
            .any(|arg| matches!(arg.pieces.as_slice(), [Piece::Files { .. }]))
    }

    /// The command lines that run it on `files`: one when it takes several
    /// at once, else one per file, and one when there are none or a typed
    /// line names none. Paths go in as they are, bytes and all; `%u` and
    /// `%U` give `file://` URIs where the line asks for addresses (a typed
    /// line, an action's, an entry's with `X-GIO-NoFuse`; see
    /// [`Entry::addresses`]), else paths.
    #[must_use]
    pub fn runs(&self, files: &[PathBuf]) -> Vec<Vec<OsString>> {
        let given = self.names_files() || self.appends;
        if self.takes_many() || files.is_empty() || !given {
            vec![self.expand(files)]
        } else {
            files
                .iter()
                .map(|f| self.expand(std::slice::from_ref(f)))
                .collect()
        }
    }

    fn expand(&self, files: &[PathBuf]) -> Vec<OsString> {
        let mut argv: Vec<OsString> = Vec::new();
        for arg in &self.args {
            match arg.pieces.as_slice() {
                [Piece::Files { uri }] => {
                    argv.extend(files.iter().map(|f| file_arg(f, *uri)));
                    continue;
                }
                [Piece::Icon] => {
                    if let Some(icon) = &self.icon {
                        argv.push("--icon".into());
                        argv.push(icon.into());
                    }
                    continue;
                }
                _ => {}
            }
            let mut out = OsString::new();
            for piece in &arg.pieces {
                match piece {
                    Piece::Text(text) => out.push(text),
                    Piece::File { uri } => {
                        if let Some(file) = files.first() {
                            out.push(file_arg(file, *uri));
                        }
                    }
                    Piece::Path(path) => out.push(path),
                    // Only ever an argument of its own, above.
                    Piece::Files { .. } | Piece::Icon => {}
                }
            }
            if arg.quoted || !out.is_empty() {
                argv.push(out);
            }
        }
        if self.appends && !self.names_files() {
            argv.extend(files.iter().map(|f| f.as_os_str().to_owned()));
        }
        argv
    }
}

impl Arg {
    fn names_files(&self) -> bool {
        self.pieces
            .iter()
            .any(|p| matches!(p, Piece::File { .. } | Piece::Files { .. }))
    }

    /// Whether it holds no text at all, quoted or not: no program.
    fn is_blank(&self) -> bool {
        self.pieces
            .iter()
            .all(|p| matches!(p, Piece::Text(t) if t.is_empty()))
    }
}

fn flush(pieces: &mut Vec<Piece>, literal: &mut String) {
    if !literal.is_empty() {
        pieces.push(Piece::Text(std::mem::take(literal)));
    }
}

fn file_arg(path: &Path, uri: bool) -> OsString {
    if uri {
        crate::uri::file_uri(path).into()
    } else {
        path.as_os_str().to_owned()
    }
}

/// A character of a typed word, and whether it was quoted (or escaped).
type Char = (char, bool);

/// What a backslash outside quotes is written before in a typed line:
/// what the line would otherwise read (a space, a quote, a backslash, what
/// a shell reads). Before anything else it means nothing, and a Windows
/// path's would be eaten (`C:\tools` read `C:tools`): refused.
fn keeps(c: char) -> bool {
    keyfile::separates(c) || matches!(c, '"' | '\'' | '\\') || SHELLS.contains(&c)
}

/// A typed word: its characters, and whether any of it was quoted (`""`
/// is an empty argument, given as one).
struct Word {
    chars: Vec<Char>,
    quoted: bool,
}

/// What a backslash outside quotes may be written before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Escapes {
    /// A line typed here: only before what it keeps ([`keeps`]).
    Typed,
    /// A line another program wrote: before anything, as the desktop
    /// reads an entry's.
    Desktop,
}

/// A typed line's words, split as [`keyfile::exec_words`] splits an
/// entry's (double quotes escaping `"`, `` ` ``, `$` and `\`; single quotes
/// escaping nothing; a backslash outside them taking the next character as
/// it is), each character saying whether it was quoted; a quote left open
/// is refused, and a backslash `escapes` does not let through.
fn split(text: &str, escapes: Escapes) -> anyhow::Result<Vec<Word>> {
    let mut words = Vec::new();
    let mut current: Vec<Char> = Vec::new();
    let mut quoted = false;
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => match chars.next() {
                Some(next) => {
                    if !matches!(next, '"' | '`' | '$' | '\\') {
                        current.push(('\\', true));
                    }
                    current.push((next, true));
                }
                None => current.push(('\\', true)),
            },
            (Some(_), c) => current.push((c, true)),
            (None, '"' | '\'') => {
                quote = Some(c);
                quoted = true;
                in_word = true;
            }
            (None, '\\') => match chars.next() {
                Some(next) if escapes == Escapes::Desktop || keeps(next) => {
                    // The desktop reads `\%F` as `%F`, the files: a percent
                    // sign so kept is one as written, not one quoted.
                    let quoted = !(escapes == Escapes::Desktop && next == '%');
                    current.push((next, quoted));
                    in_word = true;
                }
                // Last, the desktop drops it.
                None if escapes == Escapes::Desktop => {}
                // Before anything else (a Windows path's `C:\tools`), or
                // last, it would be eaten unseen.
                _ => anyhow::bail!(skwir_core::words!(
                    exec_backslash = "a backslash outside quotes keeps the character after it as it is: put a path with backslashes in quotes, or write each backslash as \\\\",
                    note = "An error in a command line someone typed (a custom action's): a backslash outside quotes before a letter, a digit or nothing, as in a Windows path. \\\\ is two backslashes, as written: keep it."
                )),
            },
            (None, c) if keyfile::separates(c) => {
                if in_word {
                    words.push(Word {
                        chars: std::mem::take(&mut current),
                        quoted,
                    });
                    quoted = false;
                    in_word = false;
                }
            }
            (None, c) => {
                current.push((c, false));
                in_word = true;
            }
        }
    }
    if quote.is_some() {
        anyhow::bail!(skwir_core::words!(
            exec_open_quote = "a quote is opened and never closed",
            note = "An error in a command line someone typed (a custom action's)."
        ));
    }
    if in_word {
        words.push(Word {
            chars: current,
            quoted,
        });
    }
    Ok(words)
}

/// One typed word as an argument, counting the file codes it holds.
fn typed_arg(word: &Word, codes: &mut usize) -> anyhow::Result<Arg> {
    let chars = word.chars.as_slice();
    if let [('%', false), (c @ ('F' | 'U'), false)] = chars {
        *codes += 1;
        return Ok(Arg {
            pieces: vec![Piece::Files { uri: *c == 'U' }],
            quoted: false,
        });
    }
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let mut at = 0;
    while let Some(&(c, quoted)) = chars.get(at) {
        at += 1;
        if c != '%' {
            if !quoted && SHELLS.contains(&c) {
                anyhow::bail!(skwir_core::words!(
                    exec_shell_character = "`{ $character }` means something to a shell, and no shell reads this line: quote it, or run the line as sh -c \"…\" sh %F",
                    character = c.to_string(),
                    note = "An error in a command line someone typed (a custom action's). character: the character, as written; sh -c \"…\" sh %F is a command line to keep as written."
                ));
            }
            literal.push(c);
            continue;
        }
        let next = chars.get(at).copied();
        if let Some(('%', _)) = next {
            at += 1;
            literal.push('%');
            continue;
        }
        if quoted {
            // Quoted, a percent sign is one (a format's `%s`, a date's
            // `%Y`), unless what follows names files, which it then would
            // not: refused rather than given as written.
            if let Some((code @ ('f' | 'u' | 'F' | 'U'), _)) = next {
                anyhow::bail!(skwir_core::words!(
                    exec_code_in_quotes =
                        "`{ $code }` is not replaced inside quotes: take it out of them",
                    code = format!("%{code}"),
                    note = "An error in a command line someone typed (a custom action's). code: a field code that names files, as written."
                ));
            }
            literal.push('%');
            continue;
        }
        match next {
            Some((code @ ('f' | 'u'), false)) => {
                at += 1;
                *codes += 1;
                flush(&mut pieces, &mut literal);
                pieces.push(Piece::File { uri: code == 'u' });
            }
            Some((code @ ('F' | 'U'), false)) => {
                anyhow::bail!(skwir_core::words!(
                    exec_code_alone =
                        "`{ $code }` stands for several files, so it is an argument of its own",
                    code = format!("%{code}"),
                    note = "An error in a command line someone typed (a custom action's): %F or %U inside a longer word. code: the field code, as written."
                ));
            }
            Some((letter, false)) if letter.is_ascii_alphabetic() => {
                anyhow::bail!(skwir_core::words!(
                    exec_unknown_code = "`{ $code }` is no field code here: %f, %u, %F and %U name the files, and %% is a percent sign",
                    code = format!("%{letter}"),
                    note = "An error in a command line someone typed (a custom action's). code: what was written; %f, %u, %F, %U and %% are field codes: keep them as written."
                ));
            }
            _ => {
                anyhow::bail!(skwir_core::words!(
                    exec_lone_percent = "a percent sign is written %%",
                    note = "An error in a command line someone typed (a custom action's): a % alone, outside quotes. %% is how it is written: keep it."
                ));
            }
        }
    }
    flush(&mut pieces, &mut literal);
    Ok(Arg {
        pieces,
        quoted: word.quoted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Unix's paths, as the tests that use it.
    #[cfg(unix)]
    fn entry() -> Entry<'static> {
        Entry {
            name: "X",
            icon: Some("x-icon"),
            source: Path::new("/apps/x.desktop"),
            addresses: false,
        }
    }

    // Unix's paths, as the tests that use it.
    #[cfg(unix)]
    fn strings(runs: Vec<Vec<OsString>>) -> Vec<Vec<String>> {
        runs.into_iter()
            .map(|argv| argv.into_iter().map(|a| a.into_string().unwrap()).collect())
            .collect()
    }

    // Unix's paths, as the tests that use it.
    #[cfg(unix)]
    fn typed(text: &str, files: &[&str]) -> Vec<Vec<String>> {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        strings(Line::typed(text).unwrap().runs(&files))
    }

    fn refused(text: &str) -> String {
        Line::typed(text).unwrap_err().to_string()
    }

    // Unix's paths.
    #[cfg(unix)]
    #[test]
    fn a_typed_line_gives_each_name_whole() {
        let names = [
            "/d/it's a b.txt",
            "/d/\"quoted\".txt",
            "/d/$(touch x).txt",
            "/d/two\nlines.txt",
            "/d/; rm -rf ~",
        ];
        assert_eq!(
            typed("code --new %F", &names),
            [["code", "--new"]
                .into_iter()
                .chain(names)
                .map(str::to_owned)
                .collect::<Vec<_>>()],
            "%F: one run, every name an argument as it is"
        );
        assert_eq!(
            typed("gimp %f", &names[..2]),
            [vec!["gimp", names[0]], vec!["gimp", names[1]]],
            "%f: one run per file"
        );
        assert_eq!(
            typed("viewer --file=%f", &names[2..3]),
            [vec!["viewer".to_owned(), format!("--file={}", names[2])]],
        );
        assert_eq!(
            typed("open %U", &names[..1]),
            [vec!["open", "file:///d/it's%20a%20b.txt"]],
        );
        assert_eq!(
            typed(
                r#"sh -c "printf '%s\n' \"\$@\" | wc -l" sh %F"#,
                &names[..1]
            ),
            [vec![
                "sh",
                "-c",
                r#"printf '%s\n' "$@" | wc -l"#,
                "sh",
                names[0]
            ]],
            "what a shell reads goes in quotes, given to one asked for"
        );
        assert_eq!(
            typed("'my tool' \"\" 50%% '50%' %f", &names[..1]),
            [vec!["my tool", "", "50%", "50%", names[0]]],
            "quoted words, an empty one too, and percent signs"
        );
        assert_eq!(
            typed("git gui", &names[..2]),
            [vec!["git", "gui"]],
            "a line that names no files is given none"
        );
        assert_eq!(typed("tool %f", &[]), [vec!["tool"]]);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_utf8_reaches_the_program_as_it_is() {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::OsStr::from_bytes(b"/d/caf\xe9.txt");
        let runs = Line::typed("viewer %f")
            .unwrap()
            .runs(&[PathBuf::from(name)]);
        assert_eq!(runs[0][1].as_bytes(), name.as_bytes());
    }

    #[test]
    fn what_a_typed_line_cannot_mean_is_refused() {
        for (text, says) in [
            ("", "is empty"),
            ("   ", "is empty"),
            ("%F", "starts with the program"),
            ("'' %f", "starts with the program"),
            ("tool \"%f", "never closed"),
            ("tool 'a", "never closed"),
            ("tool %f %F", "once"),
            ("tool %f %u", "once"),
            ("tool \"%f\"", "inside quotes"),
            ("tool '--x=%F'", "inside quotes"),
            ("tool --files=%F", "argument of its own"),
            ("tool %d", "no field code"),
            ("tool %i", "no field code"),
            ("tool %c %f", "no field code"),
            ("tool %k", "no field code"),
            ("tool 50%", "is written %%"),
            ("tool %-x", "is written %%"),
            ("tool %\"f\"", "is written %%"),
            ("convert %F | lpr", "`|`"),
            ("tool %F > out.txt", "`>`"),
            ("tool $HOME %F", "`$`"),
            ("~/bin/tool %F", "`~`"),
            ("tool *.txt", "`*`"),
            ("tool %f; rm x", "`;`"),
            ("tool `id`", "means something to a shell"),
            ("tool (x)", "`(`"),
            ("tool #x", "`#`"),
            ("tool a&b", "`&`"),
            (r"C:\tools\x.exe %F", "backslash"),
            (r"tool --dir=C:\out %F", "backslash"),
            (r"tool \%f", "backslash"),
            ("tool x\\", "backslash"),
        ] {
            let error = refused(text);
            assert!(
                error.contains(says),
                "{text:?} said {error:?}, not {says:?}"
            );
        }
    }

    /// A line another program wrote keeps what a backslash outside quotes
    /// is written before, as the desktop reads it, and is refused as a
    /// typed line is otherwise.
    #[test]
    fn an_imported_line_reads_its_backslashes_as_the_desktop_does() {
        let program = |text: &str| Line::imported(text).unwrap().program().unwrap();
        assert_eq!(program(r"\tool %F"), "tool");
        assert_eq!(program(r"my\ tool %F"), "my tool");
        assert!(Line::imported(r"tool \a %F").is_ok());
        assert!(Line::imported("tool x\\").is_ok(), "last, dropped");
        assert!(Line::typed(r"tool \a %F").is_err());
        // `\%F` is the files, as the desktop reads it, where a typed line
        // refuses the backslash.
        let escaped = Line::imported(r"tool \%F").unwrap();
        assert!(escaped.names_files() && escaped.takes_many());
        assert!(Line::typed(r"tool \%F").is_err());
        let refused = Line::imported("convert %F | lpr").unwrap_err().to_string();
        assert!(refused.contains("`|`"), "{refused}");
    }

    /// A Windows path is written quoted, or each backslash doubled: never
    /// eaten (`C:\tools` read `C:tools`, said not installed).
    #[test]
    fn a_windows_path_keeps_its_backslashes() {
        let program = |text: &str| Line::typed(text).unwrap().program().unwrap();
        for text in [
            r#""C:\tools\x.exe" %F"#,
            r"'C:\tools\x.exe' %F",
            r"C:\\tools\\x.exe %F",
        ] {
            assert_eq!(program(text), r"C:\tools\x.exe", "{text}");
        }
        assert_eq!(program(r"tool\ name %F"), "tool name");
    }

    #[test]
    fn a_typed_line_says_how_it_takes_files() {
        let line = |text| Line::typed(text).unwrap();
        assert!(line("a %F").names_files() && line("a %F").takes_many());
        assert!(line("a %u").names_files() && !line("a %u").takes_many());
        assert!(!line("a b").names_files());
        // Backslashes and quotes take what a shell would read as it is.
        assert!(Line::typed(r"tool a\|b \$HOME '~' %F").is_ok());
        // A no-break space is the word's: `50 %` stays one argument.
        assert_eq!(
            Line::typed("tool 50\u{202f}%% %F").unwrap().runs(&[])[0],
            ["tool", "50\u{202f}%"]
        );
    }

    #[test]
    fn a_valid_typed_line_splits_as_an_entry_s_does() {
        for text in [
            "a b c",
            r#"sh -c "echo \"a b\" \$HOME" x"#,
            "'my tool' \"x y\" z",
            r"a\ b c",
            r#"a "q\\w" "e\x""#,
            "tool 50\u{202f}%% a\u{a0}b\tc",
        ] {
            let typed: Vec<String> = split(text, Escapes::Typed)
                .unwrap()
                .into_iter()
                .map(|w| w.chars.into_iter().map(|(c, _)| c).collect())
                .collect();
            let entry: Vec<String> = keyfile::exec_words(text)
                .into_iter()
                .map(|(w, _)| w)
                .collect();
            assert_eq!(typed, entry, "{text:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_entry_s_line_is_read_as_the_desktop_reads_it() {
        let files: Vec<PathBuf> = ["/d/it's a b.txt", "/d/ü.txt"]
            .iter()
            .map(PathBuf::from)
            .collect();
        let desktop = |exec| Line::desktop(exec, entry());
        assert_eq!(
            strings(desktop("game").runs(&files[..1])),
            [vec!["game", "/d/it's a b.txt"]],
            "no field code: the file is appended"
        );
        assert_eq!(
            strings(desktop("tool --title=%c %i --file=%f %d %% --k=%k").runs(&files[..1])),
            [vec![
                "tool",
                "--title=X",
                "--icon",
                "x-icon",
                "--file=/d/it's a b.txt",
                "%",
                "--k=/apps/x.desktop"
            ]],
        );
        assert_eq!(
            strings(desktop("viewer a%Fb %u").runs(&files)),
            [
                vec!["viewer", "ab", "/d/it's a b.txt"],
                vec!["viewer", "ab", "/d/ü.txt"]
            ],
            "%F inside a word means nothing; %u runs once per file"
        );
        assert_eq!(strings(desktop("viewer %f").runs(&[])), [vec!["viewer"]]);
        assert!(!desktop("game").names_files());
    }

    /// `%u` and `%U` give an application paths, as `GLib` does: Mint's
    /// package installer (`captain %u`) reads a path alone, and quit on
    /// the address Skwir gave it. An entry that asks for addresses
    /// (`X-GIO-NoFuse`) is given them.
    #[cfg(unix)]
    #[test]
    fn an_entry_is_given_paths_unless_it_asks_for_addresses() {
        let files: Vec<PathBuf> = ["/d/it's a b.deb", "/d/ü.deb"]
            .iter()
            .map(PathBuf::from)
            .collect();
        let paths = |exec| Line::desktop(exec, entry());
        assert_eq!(
            strings(paths("captain %u").runs(&files[..1])),
            [vec!["captain", "/d/it's a b.deb"]]
        );
        assert_eq!(
            strings(paths("viewer %U").runs(&files)),
            [vec!["viewer", "/d/it's a b.deb", "/d/ü.deb"]]
        );
        let addresses = |exec| {
            Line::desktop(
                exec,
                Entry {
                    addresses: true,
                    ..entry()
                },
            )
        };
        assert_eq!(
            strings(addresses("player %U").runs(&files)),
            [vec![
                "player",
                "file:///d/it's%20a%20b.deb",
                "file:///d/%C3%BC.deb"
            ]]
        );
        assert_eq!(
            strings(addresses("player %u").runs(&files[..1])),
            [vec!["player", "file:///d/it's%20a%20b.deb"]]
        );
    }
}
