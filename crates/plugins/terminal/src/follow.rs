//! The terminal and the pane shown keep to the same folder, as in Dolphin.
//!
//! Pane to terminal: when the pane goes elsewhere, the plugin types a `cd`
//! for the user, but only at an empty prompt (`Line`): the shell itself
//! has the terminal (its process group is the foreground one; a `cd`
//! typed into an editor would be text in a file), nothing has been typed
//! there since the user's last Enter or Ctrl+C, and its line editor reads
//! (the session's `at_prompt`). A line the user typed and did not run is
//! never edited: the folder the pane went to is held (`Follow::wanted`)
//! and typed once that line is run or cleared, as one asked for while a
//! program runs is caught up with when the shell has the terminal back.
//!
//! Terminal to pane: after the shell's output, the plugin reads the shell's
//! working directory from the system (`/proc/<pid>/cwd`: no shell
//! integration to install, any shell works). A change the plugin did not
//! type is the user's, and `Screen::moved` advances for the pane to follow.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// How a shell reads a quoted word, and which keys edit its line
/// (`cd_line`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// sh, zsh and their kin: `'\''` closes, escapes and reopens.
    Posix,
    /// bash: quoted as `Posix`. Its line editor, readline, takes End in its
    /// emacs mode and in vi's insert mode alike; vi's types Ctrl+E as
    /// text.
    Bash,
    /// fish: inside single quotes a backslash escapes `'` and itself.
    Fish,
    /// PowerShell: inside single quotes `''` is a quote; `-LiteralPath`
    /// takes no wildcard.
    PowerShell,
    /// Windows' `cmd`: a name in double quotes, which no Windows name
    /// holds; `%` would be expanded even there, so a path with one is not
    /// typed.
    Cmd,
}

pub fn family(program: &str) -> Option<Family> {
    let name = Path::new(program).file_name()?.to_str()?;
    // A Windows program is named with its extension.
    let name = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name);
    match name {
        "bash" => Some(Family::Bash),
        "sh" | "zsh" | "dash" | "ksh" | "mksh" | "yash" | "ash" => Some(Family::Posix),
        "fish" => Some(Family::Fish),
        "pwsh" | "powershell" => Some(Family::PowerShell),
        "cmd" => Some(Family::Cmd),
        _ => None,
    }
}

/// What PowerShell's tokenizer takes as a single quote: `'` and U+2018 to
/// U+201B (‘ ’ ‚ ‛).
const POWERSHELL_QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];

/// `path` as one word `family`'s shell reads back as it is, or `None`
/// for a path a shell line cannot carry: a name that is not UTF-8, a
/// control character (a line editor acts on it before the shell reads the
/// word), a relative path (it could read as an option), or `%` or `"` for
/// `cmd`, which expands the one even in double quotes and has no escape
/// for the other.
pub fn word(family: Family, path: &Path) -> Option<String> {
    let path = path.to_str()?;
    if path.chars().any(char::is_control) {
        return None;
    }
    // Absolute: `/…` on Unix, a drive (`C:\…`) or a share (`\\server\…`)
    // on Windows (PowerShell runs on both).
    let b = path.as_bytes();
    let absolute = path.starts_with('/')
        || path.starts_with(r"\\")
        || (b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\");
    if !absolute {
        return None;
    }
    Some(match family {
        Family::Posix | Family::Bash => format!("'{}'", path.replace('\'', r"'\''")),
        Family::Fish => format!("'{}'", path.replace('\\', r"\\").replace('\'', r"\'")),
        Family::PowerShell => {
            // PowerShell ends a single-quoted string on any of its single
            // quotes, the typographic ones too (`John’s Music`); each is
            // doubled, which reads back as itself.
            let mut word = String::with_capacity(path.len() + 2);
            word.push('\'');
            for c in path.chars() {
                if POWERSHELL_QUOTES.contains(&c) {
                    word.push(c);
                }
                word.push(c);
            }
            word.push('\'');
            word
        }
        Family::Cmd => {
            if path.contains(['%', '"']) {
                return None;
            }
            format!("\"{path}\"")
        }
    })
}

/// The keys that take `family`'s shell to `dir`: the `cd` and Enter, a
/// space first, which keeps it out of the history of shells that honour
/// that. `None` for a path a shell line cannot carry (`word`).
///
/// Typed only at a prompt the user left empty (`Line`), so nothing the
/// user typed is there. Before the `cd`, Ctrl+E Ctrl+U (End Ctrl+U for
/// bash, whose vi insert mode types Ctrl+E as text) clears what the shell
/// filled the prompt with itself (zsh's push-line, a `print -z`) in emacs
/// keys; zsh's vi keys kill only back to where insert began, which leaves
/// such a line (ADR-019's limits). At an empty prompt they do nothing in
/// either. PowerShell's line, typed on Unix alone, is the `Set-Location`
/// alone: Escape is a prefix of its emacs keys there. Off Unix nothing is
/// typed yet, as who has the terminal is not known there (ADR-035);
/// `cmd`'s line keeps the Escape that clears it.
pub fn cd_line(family: Family, dir: &Path) -> Option<Vec<u8>> {
    let dir = word(family, dir)?;
    let line = match family {
        Family::Posix | Family::Fish => format!("\x05\x15 cd {dir}\r"),
        Family::Bash => format!("\x1b[F\x15 cd {dir}\r"),
        Family::PowerShell => format!(" Set-Location -LiteralPath {dir}\r"),
        Family::Cmd => format!("\x1b cd /d {dir}\r"),
    };
    Some(line.into_bytes())
}

/// The line at the shell's prompt, as the keys the plugin sent for the
/// user while the shell had the terminal left it: empty after an Enter or
/// Ctrl+C, typed after any other key, a paste, or paths typed
/// (`ui.terminal_paths`); of bytes holding an Enter, what follows the last
/// one decides. Keys sent while a program has the terminal are the
/// program's, and are not looked at.
///
/// An Enter after zsh's push-line (Alt+Q) leaves the prompt typed, as zsh
/// fills it again with the line pushed; bash's Ctrl+O and zsh's
/// accept-and-hold (Alt+A) run the line and fill the next prompt, and
/// leave it typed as any key does. An Enter leaves the line waiting for
/// the shell to answer (with output) before it is empty: until the shell
/// has read it, a `cd` typed would come after it, read by whatever the
/// line starts.
#[derive(Debug, Default)]
pub struct Line {
    typed: Typed,
    /// The last byte was an Escape: the next is a key with Alt.
    escape: bool,
    /// An Enter typed that the shell has not answered yet.
    unanswered: bool,
}

/// What was typed since the last Enter or Ctrl+C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Typed {
    #[default]
    Nothing,
    Keys,
    /// Keys, zsh's push-line among them: the prompt after the next Enter
    /// or Ctrl+C is filled again.
    Pushed,
}

impl Line {
    /// Bytes sent to the shell for the user.
    pub fn keys(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match byte {
                b'\r' | 0x03 => {
                    self.typed = match self.typed {
                        Typed::Pushed => Typed::Keys,
                        Typed::Nothing | Typed::Keys => Typed::Nothing,
                    };
                    self.unanswered |= byte == b'\r';
                }
                b'q' | b'Q' if self.escape => self.typed = Typed::Pushed,
                _ if self.typed == Typed::Nothing => self.typed = Typed::Keys,
                _ => {}
            }
            self.escape = byte == 0x1b;
        }
    }

    /// The shell wrote something: an Enter typed before was read.
    pub fn answered(&mut self) {
        self.unanswered = false;
    }

    /// Whether the prompt is empty, as far as the keys tell.
    pub fn is_empty(&self) -> bool {
        self.typed == Typed::Nothing && !self.unanswered
    }
}

/// What the plugin typed and what it saw, to tell the user's `cd` from its
/// own.
#[derive(Debug, Default)]
pub struct Follow {
    /// Where the shell was last seen.
    seen: Option<PathBuf>,
    /// The folders the plugin typed a `cd` to and has not seen reached,
    /// oldest first.
    typed: VecDeque<PathBuf>,
    /// A folder the pane went to while the shell was not at an empty
    /// prompt: a program had the terminal, or a line was typed.
    wanted: Option<PathBuf>,
    /// The user's changes of directory, counted.
    pub moved: u64,
}

/// `cd`s in flight at most: more is a pane going back and forth faster
/// than the shell reads, and the oldest no longer matter.
const TYPED: usize = 8;

impl Follow {
    pub fn starting_in(dir: PathBuf) -> Self {
        Self {
            seen: Some(dir),
            ..Self::default()
        }
    }

    pub fn seen(&self) -> Option<&Path> {
        self.seen.as_deref()
    }

    /// The pane shows `dir`. Returns the folder to type a `cd` to now, if
    /// any: the shell must wait at an empty prompt (`ready`) and be
    /// elsewhere; else it is held until it does.
    pub fn pane_at(&mut self, dir: PathBuf, ready: bool) -> Option<PathBuf> {
        if self.seen.as_deref() == Some(dir.as_path()) && self.typed.is_empty() {
            self.wanted = None;
            return None;
        }
        if !ready {
            self.wanted = Some(dir);
            return None;
        }
        self.wanted = None;
        self.type_cd(dir)
    }

    /// The shell leaves its folder for `dir`, its volume about to be let
    /// go of: typed as the plugin's, so the pane does not follow it there.
    pub fn leave_to(&mut self, dir: PathBuf) -> Option<PathBuf> {
        self.wanted = None;
        self.type_cd(dir)
    }

    /// Whether a folder waits for the shell to be at an empty prompt.
    pub fn wants(&self) -> bool {
        self.wanted.is_some()
    }

    fn type_cd(&mut self, dir: PathBuf) -> Option<PathBuf> {
        if self.typed.back() == Some(&dir) {
            return None;
        }
        if self.typed.len() == TYPED {
            self.typed.pop_front();
        }
        self.typed.push_back(dir.clone());
        Some(dir)
    }

    /// The shell was seen in `cwd`, at an empty prompt (`ready`) or not.
    /// Returns a folder to type a `cd` to: one the pane went to while a
    /// program ran or a line was typed, once the shell waits at an empty
    /// prompt again. Each such folder is typed once, so a `cd` that fails
    /// is not retried after every prompt.
    pub fn shell_at(&mut self, cwd: &Path, ready: bool) -> Option<PathBuf> {
        if let Some(reached) = self.typed.iter().rposition(|dir| dir == cwd) {
            // One of ours, and every one typed before it is behind us, even
            // when the shell went through them between two looks and came
            // back to where it was seen last.
            self.typed.drain(..=reached);
        } else if self.seen.as_deref() != Some(cwd) {
            self.moved += 1;
            // The user went elsewhere: what the pane wanted earlier is not
            // what the user wants now.
            self.wanted = None;
        }
        self.seen = Some(cwd.to_owned());
        if !ready {
            return None;
        }
        let wanted = self.wanted.take()?;
        (wanted != cwd).then(|| self.type_cd(wanted)).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cd_line_quotes_for_its_shell() {
        let dir = Path::new("/tmp/it's a \\ dir");
        // To the end, what is there killed, the `cd` and Enter: nothing
        // else, no key left for the next prompt.
        assert_eq!(
            cd_line(Family::Posix, dir).unwrap(),
            b"\x05\x15 cd '/tmp/it'\\''s a \\ dir'\r"
        );
        assert_eq!(
            cd_line(Family::Bash, dir).unwrap(),
            b"\x1b[F\x15 cd '/tmp/it'\\''s a \\ dir'\r"
        );
        assert_eq!(
            cd_line(Family::Fish, dir).unwrap(),
            b"\x05\x15 cd '/tmp/it\\'s a \\\\ dir'\r"
        );
        assert!(cd_line(Family::Posix, Path::new("relative")).is_none());
        assert!(cd_line(Family::Bash, Path::new("/a\nrm -rf b")).is_none());
        assert_eq!(
            family("/run/current-system/sw/bin/fish"),
            Some(Family::Fish)
        );
        assert_eq!(family("/bin/bash"), Some(Family::Bash));
        assert_eq!(family("/bin/sh"), Some(Family::Posix), "maybe dash");
        assert_eq!(family("/usr/bin/zsh"), Some(Family::Posix));
        assert_eq!(family("/usr/bin/nu"), None);
    }

    #[test]
    fn a_path_is_one_word_its_shell_reads_back() {
        let path = Path::new("/tmp/it's a \\ dir");
        assert_eq!(
            word(Family::Posix, path).unwrap(),
            r"'/tmp/it'\''s a \ dir'"
        );
        assert_eq!(word(Family::Bash, path), word(Family::Posix, path));
        assert_eq!(word(Family::Fish, path).unwrap(), r"'/tmp/it\'s a \\ dir'");
        assert_eq!(
            word(Family::PowerShell, path).unwrap(),
            "'/tmp/it''s a \\ dir'"
        );
        assert_eq!(
            word(Family::Cmd, Path::new(r"C:\a b")).unwrap(),
            r#""C:\a b""#
        );
        for refused in ["/a\nrm -rf b", "/a\u{1b}[201~b", "relative", "-rf"] {
            assert!(
                word(Family::Posix, Path::new(refused)).is_none(),
                "{refused:?}"
            );
        }
        assert!(word(Family::Cmd, Path::new(r"C:\100%")).is_none());
    }

    #[test]
    fn powershell_reads_its_typographic_quotes_as_quotes() {
        // A name that ends the quoted word on a typographic quote would run
        // what follows it as commands.
        assert_eq!(
            word(
                Family::PowerShell,
                Path::new("/m/x\u{2019}; Remove-Item ~; #")
            )
            .unwrap(),
            "'/m/x\u{2019}\u{2019}; Remove-Item ~; #'"
        );
        assert_eq!(
            word(Family::PowerShell, Path::new("/m/‘a’ ‚b‛ 'c'")).unwrap(),
            "'/m/‘‘a’’ ‚‚b‛‛ ''c'''"
        );
        assert_eq!(
            cd_line(Family::PowerShell, Path::new("/m/Jo’s Music")).unwrap(),
            " Set-Location -LiteralPath '/m/Jo’’s Music'\r".as_bytes()
        );
    }

    #[test]
    fn a_windows_shell_is_sent_its_own_cd() {
        let dir = Path::new(r"C:\Users\it's a dir");
        assert_eq!(
            cd_line(Family::PowerShell, dir).unwrap(),
            b" Set-Location -LiteralPath 'C:\\Users\\it''s a dir'\r"
        );
        assert_eq!(
            cd_line(Family::Cmd, dir).unwrap(),
            b"\x1b cd /d \"C:\\Users\\it's a dir\"\r"
        );
        assert!(cd_line(Family::Cmd, Path::new(r"C:\100%")).is_none());
        assert!(cd_line(Family::PowerShell, Path::new(r"relative\x")).is_none());
        assert!(cd_line(Family::PowerShell, Path::new(r"\\server\share")).is_some());
        assert_eq!(family("pwsh.exe"), Some(Family::PowerShell));
        assert_eq!(family("/usr/bin/pwsh"), Some(Family::PowerShell));
        // No Escape on Unix, the only place it is typed: there it is a
        // prefix of the emacs keys of PowerShell's line editor.
        assert_eq!(
            cd_line(Family::PowerShell, Path::new("/home/me")).unwrap(),
            b" Set-Location -LiteralPath '/home/me'\r"
        );
        assert_eq!(family("cmd.exe"), Some(Family::Cmd));
    }

    #[test]
    fn the_shell_follows_the_pane_and_its_own_cds_are_not_the_users() {
        let mut follow = Follow::starting_in("/home".into());
        assert_eq!(follow.pane_at("/home".into(), true), None, "already there");
        assert_eq!(follow.pane_at("/a".into(), true), Some("/a".into()));
        assert_eq!(follow.pane_at("/b".into(), true), Some("/b".into()));
        // The shell reads both lines in turn: neither is the user's.
        assert_eq!(follow.shell_at(Path::new("/a"), true), None);
        assert_eq!(follow.shell_at(Path::new("/b"), true), None);
        assert_eq!(follow.moved, 0);
        // The user types a cd.
        assert_eq!(follow.shell_at(Path::new("/c"), true), None);
        assert_eq!(follow.moved, 1);
        // The pane follows it there, and nothing is typed back.
        assert_eq!(follow.pane_at("/c".into(), true), None);
        // There and back again before the shell was looked at.
        assert_eq!(follow.pane_at("/d".into(), true), Some("/d".into()));
        assert_eq!(follow.pane_at("/c".into(), true), Some("/c".into()));
        assert_eq!(follow.shell_at(Path::new("/c"), true), None);
        assert_eq!(follow.shell_at(Path::new("/d"), true), None);
        assert_eq!(follow.moved, 2, "/d was left behind: now it is the user's");
    }

    #[test]
    fn a_running_program_is_left_alone_and_caught_up_with_once() {
        let mut follow = Follow::starting_in("/home".into());
        assert_eq!(follow.pane_at("/a".into(), false), None);
        assert_eq!(follow.pane_at("/b".into(), false), None);
        // The program writes; the shell is still in the background.
        assert_eq!(follow.shell_at(Path::new("/home"), false), None);
        // The prompt comes back: go where the pane is now.
        assert_eq!(follow.shell_at(Path::new("/home"), true), Some("/b".into()));
        // The cd failed (no permission): it is not typed again.
        assert_eq!(follow.shell_at(Path::new("/home"), true), None);
        assert_eq!(follow.moved, 0);
    }

    #[test]
    fn a_line_is_empty_after_enter_answered_or_ctrl_c() {
        let mut line = Line::default();
        assert!(line.is_empty());
        line.keys(b"rm -r build");
        assert!(!line.is_empty());
        // Enter: empty once the shell answers.
        line.keys(b"\r");
        assert!(!line.is_empty(), "not read yet");
        line.answered();
        assert!(line.is_empty());
        // What follows the last Enter decides: a paste of two lines.
        line.keys(b"echo one\recho two");
        line.answered();
        assert!(!line.is_empty());
        line.keys(b"\x03");
        assert!(line.is_empty(), "Ctrl+C drops the line");
        // A bracketed paste, line ends and all, is typed, not run.
        line.keys(b"\x1b[200~echo one\recho two\r\x1b[201~");
        line.answered();
        assert!(!line.is_empty());
        line.keys(b"\x03");
        // An arrow (the history), Ctrl+O, Alt+A: typed.
        for keys in [&b"\x1b[A"[..], b"\x0f", b"\x1ba"] {
            let mut line = Line::default();
            line.keys(keys);
            assert!(!line.is_empty(), "{keys:?}");
        }
    }

    #[test]
    fn zsh_push_line_fills_the_prompt_after_the_next_enter() {
        let mut line = Line::default();
        // Alt+Q pushes the line; another is typed and run.
        line.keys(b"rm -r build");
        line.keys(b"\x1bq");
        line.keys(b"ls\r");
        line.answered();
        assert!(!line.is_empty(), "the line pushed is back");
        line.keys(b"\r");
        line.answered();
        assert!(line.is_empty());
        // Escape, then the key: the same.
        line.keys(b"\x1b");
        line.keys(b"Q\r");
        line.answered();
        assert!(!line.is_empty());
    }

    #[test]
    fn a_line_typed_holds_the_pane_s_folder_until_it_is_run() {
        let mut follow = Follow::starting_in("/home".into());
        // The prompt holds a line: nothing typed, the folder held.
        assert_eq!(follow.pane_at("/a".into(), false), None);
        assert!(follow.wants());
        // The line runs where it was typed; the shell answers.
        assert_eq!(follow.shell_at(Path::new("/home"), false), None);
        // At an empty prompt again: the shell follows.
        assert_eq!(follow.shell_at(Path::new("/home"), true), Some("/a".into()));
        assert!(!follow.wants());
        assert_eq!(follow.shell_at(Path::new("/a"), true), None);
        assert_eq!(follow.moved, 0);
        // A line that moved the shell is the user's: the pane follows it,
        // and what it wanted before is forgotten.
        assert_eq!(follow.pane_at("/b".into(), false), None);
        assert_eq!(follow.shell_at(Path::new("/c"), true), None);
        assert_eq!(follow.moved, 1);
        assert!(!follow.wants());
    }

    #[test]
    fn the_users_cd_forgets_what_the_pane_wanted() {
        let mut follow = Follow::starting_in("/home".into());
        follow.pane_at("/a".into(), false);
        assert_eq!(follow.shell_at(Path::new("/elsewhere"), true), None);
        assert_eq!(follow.moved, 1);
    }
}
