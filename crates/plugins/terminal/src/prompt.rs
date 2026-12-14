//! Whether the shell waits at an empty prompt, where a `cd` may be typed
//! for the pane (ADR-019): what the keys sent for the user left there
//! (`Line`), and how the shell's line editor shows that it reads and that
//! it took a line (`Editor`), learned from the shell itself: the marks it
//! writes, read from its output as it passes to the engine (`Scan`), else
//! the terminal's mode. Where PowerShell says it is, in Skwir's own OSC
//! with the session's key, is read there too (`Told`), never what it
//! prints: no other shell's or program's report is taken.

use std::path::PathBuf;

use parking_lot::Mutex;

/// Where PowerShell last said it is, while it had the terminal
/// (`Scan::feed`). PowerShell keeps its location apart from its process's
/// folder on every system: what Skwir starts it with says where it is each
/// time it waits for a line (`session::start_args`).
pub type Told = Mutex<Option<PathBuf>>;

/// What starts a report of where the shell is: Skwir's own OSC, no
/// terminal's, `OSC 7701 ; key ; number ; path ST`. The key is the
/// session's (`session::session_key`), which no file or other program
/// knows, so text printed (a file holding a report, another shell's or a
/// remote session's prompt) is never taken for one; the number is one
/// more at each report, so the shell's own report printed again (a
/// transcript) is not; the path is its UTF-8 in Base64, where no byte ends
/// the OSC and a Windows console's code page changes none.
const TELLS: [u8; 5] = *b"7701;";

/// The length of a session's key, in characters (`session::session_key`).
pub const KEY_LEN: usize = 32;

/// The longest report read, in bytes after `7701;`: the key, a number,
/// and a Windows path of 32,767 characters, each up to three bytes in
/// UTF-8, in Base64. Longer, it is not one.
const TOLD_MAX: usize = KEY_LEN + 1 + 20 + 1 + 4 * (3 * 32_767_usize).div_ceil(3);

/// The marks a shell's line editor wrote, as last read from its output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Bracketed paste turned off (`CSI ? 2004 l`), counted: bash's and
    /// zsh's line editors turn it off when they take a line (and on a
    /// signal, or around a job's notice); fish's whenever it runs code of
    /// its own (an abbreviation, a completion), its line kept.
    pub let_go: u64,
    /// Bracketed paste, as last turned on or off.
    pub paste: Pasting,
    /// Command lines the shell said it runs (`OSC 133 ; C`), counted:
    /// fish's own marks (since fish 4), and a shell integration's.
    pub ran: u64,
    /// The shell said its prompt is drawn (`OSC 133 ; A` or `B`) since the
    /// last command line it ran ended (`D`); not a prompt drawn while one
    /// runs, as fish's `read` draws.
    pub prompt: bool,
    /// Between a command line's `C` and its `D`.
    running: bool,
}

/// Bracketed paste, as the shell's output last turned it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pasting {
    #[default]
    Off,
    On,
    /// Turned on again while it was on: a program the line editor runs
    /// (fzf, skim, from a widget) has the terminal, and the editor reads
    /// no more until that program ends, turning it off, or on as it found
    /// it (fzf, which asks the terminal): either gives the terminal back
    /// to the editor (`On`), its line kept. A program of another process
    /// group never makes it so (`Seen::apply`); one of the shell's own
    /// that ends with it left on (killed) makes the shell's prompts look
    /// so, until the terminal is reset (`RIS`, `reset`).
    Again,
}

/// A mark the shell wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    PasteOn,
    PasteOff,
    Prompt,
    Ran,
    Done,
    /// The terminal reset whole (`RIS`, `ESC c`): bracketed paste off.
    Reset,
    /// Where the shell says it is (`TELLS`): `Scan::report` reads it.
    Told,
}

impl Seen {
    /// `front`: the shell's process group had the terminal as the mark
    /// was read.
    fn apply(&mut self, mark: Mark, front: bool) {
        match mark {
            // A program of another process group has the terminal (a
            // command, a shell the shell starts, `ssh`): its toggles are
            // its own, and the line editor let go before it ran, so a
            // shell that ended with paste on (killed at its prompt, a
            // connection lost) leaves none. One read while the editor's
            // was on is the editor's own turning it off, read once the
            // command had the terminal: the line taken.
            Mark::PasteOff if !front && self.paste == Pasting::On => {
                self.let_go += 1;
                self.paste = Pasting::Off;
            }
            Mark::PasteOn | Mark::PasteOff if !front => self.paste = Pasting::Off,
            // The program's, as it ends: the editor reads again, and let go
            // of nothing.
            Mark::PasteOn | Mark::PasteOff if self.paste == Pasting::Again => {
                self.paste = Pasting::On;
            }
            Mark::PasteOn if self.paste == Pasting::Off => self.paste = Pasting::On,
            Mark::PasteOn => self.paste = Pasting::Again,
            Mark::PasteOff => {
                self.let_go += 1;
                // The editor reads again once it turns it on again.
                self.paste = Pasting::Off;
            }
            Mark::Reset => self.paste = Pasting::Off,
            Mark::Prompt => self.prompt |= !self.running,
            Mark::Ran => {
                self.ran += 1;
                self.running = true;
                self.prompt = false;
            }
            Mark::Done => {
                self.running = false;
                self.prompt = false;
            }
            // Not a mark of the line editor's (`Scan::feed`).
            Mark::Told => {}
        }
    }
}

const ESC: u8 = 0x1b;

/// Reads the marks in what the shell writes, as it passes: bytes in any
/// pieces, a sequence split between two reads included. Everything else
/// passes unread; text is skipped to the next Escape. A string (DCS, APC,
/// PM, SOS) is text to it as to the engine (vte 0.15), where any Escape
/// ends one: a sequence in it after an Escape (tmux's passthrough doubles
/// them) is one the engine applies too.
#[derive(Debug, Default)]
pub struct Scan {
    state: Scanning,
    /// The private mode's number being read.
    number: u16,
    /// One of the private modes read was 2004, bracketed paste.
    paste: bool,
    /// The OSC's first bytes: enough for `133;A`.
    osc: [u8; 5],
    len: usize,
    /// What a report of where the shell is says after its `7701;`, as it
    /// is read.
    told: Vec<u8>,
    /// It said more than `TOLD_MAX`: no location.
    overlong: bool,
    /// The session's key (`session::session_key`), which a report holds;
    /// `None`, none is read (a shell other than PowerShell).
    key: Option<Box<[u8]>>,
    /// The number of the last report taken: one numbered so again, or
    /// lower, is a report printed again, not the shell now.
    said: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Scanning {
    #[default]
    Text,
    Escape,
    Csi,
    /// `CSI ?`: private modes, set or reset.
    Private,
    Osc,
    /// An Escape in an OSC: its end (`ST`), or a sequence anew.
    OscEscape,
}

impl Scan {
    /// A scan that reads where the shell says it is in reports holding
    /// `key`, the session's (`session::session_key`), and in none with no
    /// key.
    pub fn with_key(key: Option<&str>) -> Self {
        Self {
            key: key.map(|key| key.as_bytes().into()),
            ..Self::default()
        }
    }

    /// Read `bytes`, the next the shell wrote, for marks; `front` tells
    /// whether the shell's process group has the terminal, asked once a
    /// mark is read. A mark is read just after it was written, so a
    /// program's is taken for the shell's only where the program lost
    /// the terminal in between: one that ends just after writing it.
    /// Where the shell says it is goes to `told`: a report holding the
    /// session's key, numbered above the last taken, read while the shell
    /// has the terminal.
    pub fn feed(
        &mut self,
        bytes: &[u8],
        seen: &Mutex<Seen>,
        told: &Told,
        front: impl Fn() -> bool,
    ) {
        let mut at = 0;
        while at < bytes.len() {
            if self.state == Scanning::Text {
                match bytes[at..].iter().position(|&byte| byte == ESC) {
                    Some(skip) => at += skip,
                    None => return,
                }
            }
            match self.step(bytes[at]) {
                Some(Mark::Told) => {
                    if let Some((said, dir)) = self.report()
                        && said > self.said
                        && front()
                    {
                        self.said = said;
                        *told.lock() = Some(dir);
                    }
                }
                Some(mark) => {
                    let front = front();
                    seen.lock().apply(mark, front);
                }
                None => {}
            }
            at += 1;
        }
    }

    fn step(&mut self, byte: u8) -> Option<Mark> {
        match self.state {
            Scanning::Text => {
                if byte == ESC {
                    self.state = Scanning::Escape;
                }
                None
            }
            Scanning::Escape => {
                self.state = match byte {
                    b'[' => Scanning::Csi,
                    b']' => {
                        self.len = 0;
                        self.told.clear();
                        self.overlong = false;
                        Scanning::Osc
                    }
                    ESC => Scanning::Escape,
                    b'c' => {
                        self.state = Scanning::Text;
                        return Some(Mark::Reset);
                    }
                    _ => Scanning::Text,
                };
                None
            }
            Scanning::Csi => {
                self.state = match byte {
                    b'?' => {
                        self.number = 0;
                        self.paste = false;
                        Scanning::Private
                    }
                    ESC => Scanning::Escape,
                    // Another sequence: its bytes hold no Escape.
                    _ => Scanning::Text,
                };
                None
            }
            Scanning::Private => match byte {
                b'0'..=b'9' => {
                    self.number = self
                        .number
                        .saturating_mul(10)
                        .saturating_add(u16::from(byte - b'0'));
                    None
                }
                b';' => {
                    self.paste |= self.number == 2004;
                    self.number = 0;
                    None
                }
                b'h' | b'l' => {
                    self.state = Scanning::Text;
                    (self.paste || self.number == 2004).then_some(if byte == b'h' {
                        Mark::PasteOn
                    } else {
                        Mark::PasteOff
                    })
                }
                ESC => {
                    self.state = Scanning::Escape;
                    None
                }
                _ => {
                    self.state = Scanning::Text;
                    None
                }
            },
            Scanning::Osc => match byte {
                0x07 => {
                    self.state = Scanning::Text;
                    self.osc_mark()
                }
                ESC => {
                    self.state = Scanning::OscEscape;
                    None
                }
                // CAN and SUB end it unread.
                0x18 | 0x1a => {
                    self.state = Scanning::Text;
                    None
                }
                _ => {
                    if self.tells() {
                        if self.told.len() < TOLD_MAX {
                            self.told.push(byte);
                        } else {
                            self.overlong = true;
                        }
                    }
                    if let Some(slot) = self.osc.get_mut(self.len) {
                        *slot = byte;
                        self.len += 1;
                    }
                    None
                }
            },
            Scanning::OscEscape => {
                if byte == b'\\' {
                    self.state = Scanning::Text;
                    self.osc_mark()
                } else {
                    self.state = Scanning::Escape;
                    self.step(byte)
                }
            }
        }
    }

    /// The OSC read is a report of where the shell is, in a session that
    /// reads them.
    fn tells(&self) -> bool {
        self.key.is_some() && self.len == TELLS.len() && self.osc == TELLS
    }

    /// What the report read says, its key the session's: its number, and
    /// the folder, absolute on this system.
    fn report(&self) -> Option<(u64, PathBuf)> {
        let mut fields = self.told.splitn(3, |&byte| byte == b';');
        if fields.next()? != self.key.as_deref()? {
            return None;
        }
        let said = fields.next()?;
        if said.is_empty() || !said.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let said = std::str::from_utf8(said).ok()?.parse().ok()?;
        let path = PathBuf::from(String::from_utf8(base64(fields.next()?)?).ok()?);
        path.is_absolute().then_some((said, path))
    }

    fn osc_mark(&self) -> Option<Mark> {
        if self.tells() {
            return (!self.overlong).then_some(Mark::Told);
        }
        if self.len < self.osc.len() {
            return None;
        }
        let [b'1', b'3', b'3', b';', kind] = self.osc else {
            return None;
        };
        match kind {
            b'A' | b'B' => Some(Mark::Prompt),
            b'C' => Some(Mark::Ran),
            b'D' => Some(Mark::Done),
            _ => None,
        }
    }
}

/// `text` decoded from Base64 (RFC 4648's alphabet, padded), as
/// PowerShell's `[Convert]::ToBase64String` writes it; `None` for anything
/// else.
fn base64(text: &[u8]) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let groups = text.len() / 4;
    let mut out = Vec::with_capacity(groups * 3);
    for (at, group) in text.chunks(4).enumerate() {
        let pad = group.iter().rev().take_while(|&&byte| byte == b'=').count();
        if pad > 2 || (pad > 0 && at + 1 < groups) {
            return None;
        }
        let mut bits = 0_u32;
        for &byte in &group[..4 - pad] {
            let digit = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = (bits << 6) | u32::from(digit);
        }
        bits <<= 6 * pad;
        out.extend_from_slice(&bits.to_be_bytes()[1..4 - pad]);
    }
    Some(out)
}

/// How the shell's line editor shows that it reads a line and that it
/// took one, learned from the shell, the strongest sign seen kept: what
/// tells its prompt from a command it runs that has the terminal (`read`,
/// `$(head -n1)`), and a line it ran from one it kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Editor {
    /// None seen: the terminal's own line (dash), a prompt whenever the
    /// shell has the terminal. An Enter is taken to run the line once the
    /// shell answers it with output (`Line`).
    #[default]
    None,
    /// The terminal out of its canonical mode while it reads (mksh, ksh,
    /// yash, PowerShell, bash without bracketed paste). An Enter as with
    /// `None`.
    Raw,
    /// Bracketed paste on while it reads, turned off when it takes the
    /// line (bash, zsh): learned once an Enter was answered so and the
    /// editor showed it again. An Enter runs the line once it is turned
    /// off after it.
    Paste,
    /// The shell's own marks (`OSC 133`: fish 4, an integration): its
    /// prompt drawn while nothing runs, and a line run said (`C`).
    /// Learned as `Paste` is.
    Marks,
}

/// The line at the shell's prompt, as the keys sent for the user left it
/// (keys, pastes, paths typed by `ui.terminal_paths`), and the plugin's
/// own `cd`s: what was typed since the last line the shell ran, or since
/// Ctrl+C. Keys sent while the shell does not read its line (a program has
/// the terminal or the alternate screen, a command reads) are the
/// program's, and are not looked at.
///
/// An Enter empties the line only once the shell is seen to run it, as its
/// `Editor` shows: an Enter that only took a completion or a search (fish's
/// pager, zsh's menu), or opened a line more (Alt+Enter in zsh and fish, an
/// open block in fish) leaves it typed. Where nothing shows it (`Raw`,
/// `None`), an Enter empties it once the shell answered with output, but
/// one with Alt (Escape before it in the same bytes) and one after Tab,
/// Shift+Tab, Ctrl+R, Ctrl+S or Ctrl+Space since the last Enter leave it
/// typed: the next Enter empties it.
///
/// An Enter after zsh's push-line (Alt+Q) leaves the prompt typed, as zsh
/// fills it again with the line pushed; bash's Ctrl+O and zsh's
/// accept-and-hold (Alt+A) run the line and fill the next prompt, and
/// leave it typed as any key does.
///
/// A program a widget runs (fzf's Alt+C, Ctrl+R, Ctrl+T) has the terminal
/// in the shell's process group, on the main screen: its keys are not the
/// line's where it turns bracketed paste on again (`Pasting::Again`). Where
/// the line editor shows bracketed paste (`Paste`), an Enter after an
/// Alt+letter that edits no word, or a Ctrl key that edits nothing
/// (`widget_key`), since the last Enter leaves the line typed, as a widget
/// may have read that Enter and run a line of its own, pushing the user's
/// to the next prompt: the next Enter empties it.
#[derive(Debug)]
pub struct Line {
    editor: Editor,
    /// The strongest sign the shell may teach: below `Paste` for
    /// PowerShell, whose programs run in its own process group, where
    /// their marks would be taken for its.
    most: Editor,
    typed: Typed,
    /// The last Enter typed, which the shell has not been seen to run yet
    /// (`Paste`, `Marks`); keys after it leave it unknown.
    asked: Option<Asked>,
    /// The last Enter typed, for the shell to show its editor with: kept
    /// until the editor is seen again, keys or none.
    taught: Option<Asked>,
    /// An Enter typed that the shell has not answered yet (`Raw`, `None`).
    unanswered: bool,
    /// A key since the last Enter after which an Enter may run no line,
    /// which then counts as a key: where nothing shows a line run (`Raw`,
    /// `None`), Tab, Shift+Tab, Ctrl+R, Ctrl+S or Ctrl+Space, what may
    /// offer a completion or a search that an Enter takes; where bracketed
    /// paste does (`Paste`), one that may run a widget (`widget_key`).
    doubt: bool,
    /// The last byte was an Escape: the next is a key with Alt.
    escape: bool,
}

/// Whether `byte`, after `before` in the same bytes, is a key that may run
/// a widget rather than edit the line: an Alt+letter other than the word
/// keys bash's and zsh's emacs keys share (back, forward, delete,
/// transpose, case) and zsh's push-line (`Typed::Pushed`), or a Ctrl key
/// neither binds to an edit (Ctrl+G, O, Q, X, Z, \, ], ^). The editor's
/// own searches and completions (Tab, Ctrl+R, Ctrl+S) are not: the Enter
/// that ends them runs the line, or lets go of nothing.
fn widget_key(before: Option<u8>, byte: u8, more: bool) -> bool {
    match byte {
        0x07 | 0x0f | 0x11 | 0x18 | 0x1a | 0x1c..=0x1e => true,
        // `ESC O` starts a key's own sequence (SS3) when more follows.
        b'O' if more => false,
        b'a'..=b'z' | b'A'..=b'Z' => {
            before == Some(ESC)
                && !matches!(
                    byte.to_ascii_lowercase(),
                    b'b' | b'c' | b'd' | b'f' | b'l' | b'q' | b't' | b'u'
                )
        }
        _ => false,
    }
}

/// What the shell had written when an Enter was typed.
#[derive(Clone, Copy, Debug)]
struct Asked {
    let_go: u64,
    ran: u64,
    /// Its prompt was marked (`OSC 133`): its bracketed paste is no sign
    /// (fish turns it off and on around its own code).
    marked: bool,
}

/// What was typed since the last line run or Ctrl+C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Typed {
    #[default]
    Nothing,
    Keys,
    /// Keys, zsh's push-line among them: the prompt after the line run or
    /// Ctrl+C is filled again.
    Pushed,
}

impl Typed {
    /// After the line is run or dropped: a line pushed comes back.
    fn after_line(self) -> Self {
        match self {
            Typed::Pushed => Typed::Keys,
            Typed::Nothing | Typed::Keys => Typed::Nothing,
        }
    }
}

impl Line {
    /// `most`: the strongest sign the shell may teach (`Editor`).
    pub fn new(most: Editor) -> Self {
        Self {
            editor: Editor::None,
            most,
            typed: Typed::Nothing,
            asked: None,
            taught: None,
            unanswered: false,
            doubt: false,
            escape: false,
        }
    }

    /// Whether the line editor reads its line, as its `Editor` shows:
    /// `raw`, the terminal out of its canonical mode.
    fn reads(&self, seen: &Seen, raw: bool) -> bool {
        match self.editor {
            Editor::Marks => seen.prompt,
            Editor::Paste => seen.paste == Pasting::On,
            Editor::Raw => raw,
            Editor::None => true,
        }
    }

    /// An Enter typed was run, as the editor shows; and what its answer
    /// shows of the editor, once the editor reads again.
    fn answer(&mut self, seen: &Seen) {
        if let Some(asked) = self.asked {
            let ran = match self.editor {
                Editor::Marks => seen.ran > asked.ran,
                Editor::Paste => seen.let_go > asked.let_go,
                Editor::Raw | Editor::None => false,
            };
            if ran {
                self.asked = None;
                self.typed = self.typed.after_line();
            }
        }
        let Some(taught) = self.taught else {
            return;
        };
        let shown = if seen.ran > taught.ran && seen.prompt {
            Editor::Marks
        } else if seen.let_go > taught.let_go && seen.paste == Pasting::On && !taught.marked {
            Editor::Paste
        } else {
            return;
        };
        self.taught = None;
        self.editor = self.editor.max(shown.min(self.most));
    }

    /// The shell has the terminal, on the main screen: what its answers
    /// and the terminal's mode (`raw`) show. Returns whether its line
    /// editor reads.
    pub fn look(&mut self, seen: &Seen, raw: bool) -> bool {
        self.answer(seen);
        if raw {
            self.editor = self.editor.max(Editor::Raw.min(self.most));
        }
        self.reads(seen, raw)
    }

    /// Bytes sent to the shell while it has the terminal, on the main
    /// screen: the user's, or the plugin's `cd` at an empty prompt.
    pub fn keys(&mut self, bytes: &[u8], seen: &Seen) {
        self.answer(seen);
        if self.editor >= Editor::Paste && !self.reads(seen, false) {
            // A command reads them, or the editor will once it is back.
            return;
        }
        for (at, &byte) in bytes.iter().enumerate() {
            match byte {
                b'\r' if at > 0 && bytes[at - 1] == ESC => self.key(),
                b'\r' => self.enter(seen),
                0x03 => {
                    self.typed = self.typed.after_line();
                    self.asked = None;
                    self.doubt = false;
                }
                b'q' | b'Q' if self.escape => {
                    self.typed = Typed::Pushed;
                    self.asked = None;
                }
                // Shift+Tab, a completion backwards, is `CSI Z`.
                b'\t' | 0x12 | 0x13 | 0x00 => {
                    self.key();
                    self.doubt |= self.editor < Editor::Paste;
                }
                b'Z' if at >= 2 && bytes[at - 2..at] == [ESC, b'['] => {
                    self.key();
                    self.doubt |= self.editor < Editor::Paste;
                }
                _ => self.key(),
            }
            let before = at.checked_sub(1).map(|before| bytes[before]);
            self.doubt |=
                self.editor == Editor::Paste && widget_key(before, byte, at + 1 < bytes.len());
            self.escape = byte == ESC;
        }
    }

    fn key(&mut self) {
        if self.typed == Typed::Nothing {
            self.typed = Typed::Keys;
        }
        self.asked = None;
    }

    fn enter(&mut self, seen: &Seen) {
        let asked = Asked {
            let_go: seen.let_go,
            ran: seen.ran,
            marked: seen.prompt,
        };
        if self.doubt {
            self.key();
        } else if self.editor >= Editor::Paste {
            self.asked = Some(asked);
        } else {
            self.typed = self.typed.after_line();
            self.unanswered = true;
        }
        self.taught = Some(asked);
        self.doubt = false;
    }

    /// The shell wrote something: an Enter typed before was read.
    pub fn wrote(&mut self) {
        self.unanswered = false;
    }

    /// Whether the prompt is empty, as far as the keys and the shell's
    /// answers tell.
    pub fn is_empty(&self) -> bool {
        self.typed == Typed::Nothing && (self.editor >= Editor::Paste || !self.unanswered)
    }

    /// Whether only output tells that an Enter was answered (`Raw`,
    /// `None`), so the terminal must be still for a while before the
    /// prompt is taken for empty.
    pub fn settles_on_output(&self) -> bool {
        self.editor < Editor::Paste
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `text`, the shell's output, shows: read in pieces of `piece`
    /// bytes.
    fn read(text: &[u8], piece: usize) -> Seen {
        let seen = Mutex::new(Seen::default());
        let mut scan = Scan::default();
        for part in text.chunks(piece) {
            scan.feed(part, &seen, &Told::default(), || true);
        }
        *seen.lock()
    }

    /// A session's key, as `session::session_key` makes one.
    const KEY: &str = "0123456789abcdef0123456789abcdef";

    /// `bytes` in Base64, as PowerShell's `[Convert]::ToBase64String`
    /// writes them.
    fn base64_of(bytes: &[u8]) -> String {
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let at = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
            let group = (at(0) << 16) | (at(1) << 8) | at(2);
            for digit in 0..4 {
                out.push(if digit <= chunk.len() {
                    char::from(DIGITS[(group >> (18 - 6 * digit)) as usize & 63])
                } else {
                    '='
                });
            }
        }
        out
    }

    /// A report of where the shell is, as Skwir's start of PowerShell
    /// writes it (`session::POWERSHELL_START`), keyed `key` and numbered
    /// `said`.
    fn report(key: &str, said: u64, path: &str) -> String {
        format!(
            "\x1b]7701;{key};{said};{}\x1b\\",
            base64_of(path.as_bytes())
        )
    }

    /// Where `text`, the shell's output, says the shell is, read in pieces
    /// of `piece` bytes in a session keyed `KEY`, the shell having the
    /// terminal (`front`) or not.
    fn told(text: &[u8], piece: usize, front: bool) -> Option<PathBuf> {
        let told = Told::default();
        let mut scan = Scan::with_key(Some(KEY));
        for part in text.chunks(piece) {
            scan.feed(part, &Mutex::default(), &told, || front);
        }
        told.into_inner()
    }

    /// A report of where the shell is, its key the session's, is read in
    /// any pieces, ended either way, the last said winning; one read while
    /// a program has the terminal, one not absolute, one cut short and one
    /// too long are not.
    #[test]
    fn where_the_shell_says_it_is_is_read_in_any_pieces() {
        #[cfg(windows)]
        let (dir, other) = ("C:\\Users\\it's \u{e9};x", "\\\\server\\share\\x");
        #[cfg(not(windows))]
        let (dir, other) = ("/home/it's \u{e9};x", "/srv/x");
        let output = format!(
            "{}PS> ls\r\nfile\r\n{}PS {dir}> ",
            report(KEY, 1, other),
            report(KEY, 2, dir).replace("\x1b\\", "\x07")
        );
        for piece in [1, 2, 5, output.len()] {
            assert_eq!(
                told(output.as_bytes(), piece, true).as_deref(),
                Some(std::path::Path::new(dir)),
                "{piece}"
            );
        }
        assert_eq!(told(output.as_bytes(), 3, false), None, "a program's");
        let path = base64_of(dir.as_bytes());
        for refused in [
            report(KEY, 1, "relative"),
            report(KEY, 1, ""),
            format!("\x1b]7701;{KEY};1;{}\x07", &path[..path.len() - 1]),
            format!("\x1b]7701;{KEY};1;{path}x\x07"),
            format!("\x1b]7701;{KEY};+1;{path}\x07"),
            format!("\x1b]7701;{KEY};;{path}\x07"),
            format!("\x1b]7701;{KEY};1\x07"),
            format!("\x1b]7701;{KEY}\x07"),
            format!("\x1b]7701;{KEY};1;{}\x07", "A".repeat(TOLD_MAX)),
        ] {
            assert_eq!(told(refused.as_bytes(), 1, true), None, "{refused:?}");
        }
        // The marks beside are read as before.
        let seen = read(
            format!("{}\x1b]133;A\x07", report(KEY, 1, dir)).as_bytes(),
            1,
        );
        assert!(seen.prompt);
    }

    /// The pane follows where the shell is, never what it prints: a report
    /// keyed otherwise (a file holding one, another session's), keyed not
    /// at all, or numbered no higher than the last taken (the shell's own,
    /// printed again from a transcript), and other terminals' reports
    /// (`OSC 9;9`, `OSC 7`) are text, as they are to a session that reads
    /// no reports.
    #[test]
    fn what_the_shell_prints_says_nowhere() {
        #[cfg(windows)]
        let (dir, share) = ("C:\\Users\\x", "\\\\203.0.113.5\\s");
        #[cfg(not(windows))]
        let (dir, share) = ("/home/x", "/net/203.0.113.5/s");
        let shown = base64_of(share.as_bytes());
        for printed in [
            report("fedcba9876543210fedcba9876543210", 3, share),
            report(&KEY[..KEY_LEN - 1], 3, share),
            report(&format!("{KEY}0"), 3, share),
            format!("\x1b]7701;3;{shown}\x1b\\"),
            format!("\x1b]7701;;3;{shown}\x1b\\"),
            format!("\x1b]9;9;\"{share}\"\x07"),
            format!("\x1b]9;9;{share}\x1b\\"),
            format!("\x1b]7;file://host{share}\x07"),
        ] {
            let output = format!("{}PS> type x\r\n{printed}", report(KEY, 1, dir));
            assert_eq!(
                told(output.as_bytes(), 1, true).as_deref(),
                Some(std::path::Path::new(dir)),
                "{printed:?}"
            );
        }
        // Numbered no higher than the last taken.
        for again in [2, 1] {
            let output = format!("{}{}", report(KEY, 2, dir), report(KEY, again, share));
            assert_eq!(
                told(output.as_bytes(), 4, true).as_deref(),
                Some(std::path::Path::new(dir)),
                "{again}"
            );
        }
        // No key: nothing is read, the session's own key's included.
        let told = Told::default();
        Scan::default().feed(
            report(KEY, 1, dir).as_bytes(),
            &Mutex::default(),
            &told,
            || true,
        );
        assert_eq!(told.into_inner(), None);
    }

    #[test]
    fn marks_are_read_from_output_in_any_pieces() {
        let fish = b"\x1b[?2004h\x1b[?2031h\x1b]133;A;click_events=1\x1b\\$ \x1b]133;B\x1b\\\
            echo a\x1b[?2004l\x1b[?2031l\r\n\x1b]133;C;cmdline_url=echo%20a\x1b\\a\r\n\
            \x1b]133;D;0\x1b\\\x1b]0;\xc5\x93 title\x07\x1b[?2004h\x1b]133;A\x07$ ";
        for piece in [1, 2, 3, 7, fish.len()] {
            let seen = read(fish, piece);
            assert_eq!(
                (seen.let_go, seen.paste, seen.ran, seen.prompt),
                (1, Pasting::On, 1, true),
                "{piece}"
            );
        }
        // Modes set together, and others left alone.
        let seen = read(b"\x1b[?1;2004h\x1b[?20045l\x1b[2004l\x1b[?2004$p", 1);
        assert_eq!((seen.let_go, seen.paste), (0, Pasting::On));
        let seen = seen_after(b"\x1b[?2004;1l");
        assert_eq!((seen.let_go, seen.paste), (1, Pasting::Off));
        // A prompt drawn while a line runs (fish's `read`) is not the
        // shell's; an OSC that only starts so is not one of the marks.
        let seen = seen_after(b"\x1b]133;C\x07\x1b]133;A\x07read> \x1b]1337;A\x07");
        assert_eq!((seen.ran, seen.prompt), (1, false));
        // An Escape that ends an OSC without `\` starts a sequence anew.
        let seen = seen_after(b"\x1b]0;title\x1b[?2004h");
        assert_eq!(seen.paste, Pasting::On);
        // fzf from zsh's Alt+C: the prompt's on, fzf's on and off, the
        // widget's line taken, the next prompt's on.
        let seen =
            seen_after(b"\x1b[?2004l\x1b[?2004h\x1b[?2004h\x1b[?2004l\x1b[?2004l\x1b[?2004h");
        assert_eq!((seen.let_go, seen.paste), (2, Pasting::On));
        // fzf's Ctrl+R where the terminal answers its question (as the
        // engine does): it ends turning paste on, as it found it.
        let seen = seen_after(
            b"\x1b[?2004h\x1b[?1000h\x1b[?2004h\x1b[?1000l\x1b[?2004h\x1b[?2004l\x1b[?2004h",
        );
        assert_eq!((seen.let_go, seen.paste), (1, Pasting::On));
        // A string is text, as to the engine: an Escape in it ends it, and
        // a sequence follows (tmux's passthrough, its Escapes doubled).
        let seen = seen_after(b"\x1bPq#0;2;0;0;0[?2004l\x1b\\\x1b_G[?2004l\x1b\\");
        assert_eq!(seen.let_go, 0);
        let seen = seen_after(b"\x1bPtmux;\x1b\x1b[?2004l\x1b\\");
        assert_eq!(seen.let_go, 1);
        // A reset (`reset`): bracketed paste off, no line taken.
        let seen = seen_after(b"\x1b[?2004h\x1b[?2004h\x1bc");
        assert_eq!((seen.let_go, seen.paste), (0, Pasting::Off));
    }

    fn seen_after(text: &[u8]) -> Seen {
        read(text, text.len())
    }

    /// A line editor that shows bracketed paste: bash's, zsh's.
    struct Paste {
        line: Line,
        seen: Seen,
    }

    impl Paste {
        /// At its first prompt, its editor learned with an Enter run.
        fn new() -> Self {
            let mut shell = Self {
                line: Line::new(Editor::Marks),
                seen: Seen::default(),
            };
            shell.shows(Mark::PasteOn);
            shell.line.keys(b"\r", &shell.seen);
            shell.shows(Mark::PasteOff);
            shell.shows(Mark::PasteOn);
            assert_eq!(shell.line.editor, Editor::Paste);
            shell
        }

        fn shows(&mut self, mark: Mark) {
            self.seen.apply(mark, true);
            self.line.look(&self.seen, true);
        }

        fn keys(&mut self, bytes: &[u8]) {
            self.line.keys(bytes, &self.seen);
        }

        /// A mark read while a program of another process group has the
        /// terminal.
        fn apart(&mut self, mark: Mark) {
            self.seen.apply(mark, false);
        }

        /// The editor takes the line, then reads again.
        fn runs(&mut self) {
            self.shows(Mark::PasteOff);
            assert!(!self.line.look(&self.seen, false), "not reading");
            self.shows(Mark::PasteOn);
        }

        fn is_empty(&mut self) -> bool {
            self.line.look(&self.seen, true) && self.line.is_empty()
        }
    }

    #[test]
    fn a_line_is_empty_once_the_shell_runs_it_or_after_ctrl_c() {
        let mut shell = Paste::new();
        assert!(shell.is_empty());
        shell.keys(b"rm -r build");
        assert!(!shell.is_empty());
        // Enter: empty once the editor takes the line.
        shell.keys(b"\r");
        assert!(!shell.is_empty(), "not taken yet");
        shell.runs();
        assert!(shell.is_empty());
        // An Enter the editor keeps (a completion, a menu): typed still,
        // whatever it writes after.
        shell.keys(b"echo al\t\r");
        assert!(!shell.is_empty());
        // Keys typed after an Enter, before the shell took the line: what
        // they are is not known.
        shell.keys(b"\rls");
        shell.runs();
        assert!(!shell.is_empty());
        shell.keys(b"\x03");
        assert!(shell.is_empty(), "Ctrl+C drops the line");
        // Alt+Enter, a line more in zsh, and the second Enter: run.
        shell.keys(b"echo one");
        shell.keys(b"\x1b\r");
        shell.keys(b"echo two");
        assert!(!shell.is_empty());
        shell.keys(b"\r");
        shell.runs();
        assert!(shell.is_empty());
        // An arrow (the history), Ctrl+O, Alt+A: typed, the line they run
        // too.
        for keys in [&b"\x1b[A"[..], b"\x0f", b"\x1ba"] {
            shell.keys(keys);
            shell.runs();
            assert!(!shell.is_empty(), "{keys:?}");
            shell.keys(b"\x03");
        }
    }

    #[test]
    fn keys_a_command_reads_are_not_the_line() {
        let mut shell = Paste::new();
        shell.keys(b"read x\r");
        shell.shows(Mark::PasteOff);
        // `read` has the line; the editor does not read.
        assert!(!shell.is_empty());
        shell.keys(b"an answer\r");
        shell.shows(Mark::PasteOn);
        assert!(shell.is_empty(), "the answer was read's");
    }

    #[test]
    fn zsh_push_line_fills_the_prompt_after_the_line_run() {
        let mut shell = Paste::new();
        // Alt+Q pushes the line; another is typed and run.
        shell.keys(b"rm -r build");
        shell.keys(b"\x1bq");
        shell.keys(b"ls\r");
        shell.runs();
        assert!(!shell.is_empty(), "the line pushed is back");
        shell.keys(b"\r");
        shell.runs();
        assert!(shell.is_empty());
        // Escape, then the key: the same.
        shell.keys(b"\x1b");
        shell.keys(b"Q\r");
        shell.runs();
        assert!(!shell.is_empty());
    }

    #[test]
    fn keys_a_program_a_widget_runs_are_not_the_line() {
        // fzf's Alt+C: fzf turns bracketed paste on again, and its Enter
        // runs the widget's `cd`, the user's line pushed to the next prompt.
        let mut shell = Paste::new();
        shell.keys(b"echo pushed");
        shell.keys(b"\x1bc");
        shell.shows(Mark::PasteOn);
        assert!(!shell.line.look(&shell.seen, true), "fzf reads");
        shell.keys(b"sub\r");
        shell.shows(Mark::PasteOff);
        assert_eq!(shell.seen.let_go, 1, "fzf's is no line taken");
        shell.runs();
        assert!(!shell.is_empty(), "the line pushed is back");
        shell.keys(b"\r");
        shell.runs();
        assert!(shell.is_empty());

        // A widget on Ctrl+G that reads a key (`read -k1`), pushes the
        // line and runs one of its own, turning nothing on.
        shell.keys(b"echo pushed");
        shell.keys(b"\x07");
        shell.keys(b"\r");
        shell.runs();
        assert!(!shell.is_empty(), "the line pushed is back");
        shell.keys(b"\r");
        shell.runs();
        assert!(shell.is_empty());
        // Alt+letters that edit words, arrows: an Enter runs the line.
        shell.keys(b"echo a b");
        for key in [&b"\x1bb"[..], b"\x1bF", b"\x1b[D", b"\x1bOD", b"\x05"] {
            shell.keys(key);
        }
        shell.keys(b"\r");
        shell.runs();
        assert!(shell.is_empty());
        // Another Alt+letter may run a widget, until Ctrl+C.
        shell.keys(b"echo a");
        shell.keys(b"\x1bh");
        shell.keys(b"\r");
        shell.runs();
        assert!(!shell.is_empty());
        shell.keys(b"\x03");
        shell.runs();
        assert!(shell.is_empty());

        // fzf's Ctrl+R left with Escape, then its Alt+C: each fzf gives
        // the terminal back to the line, kept. fzf ends turning paste off,
        // or on as it found it where the terminal answers it (the engine).
        for ends in [Mark::PasteOff, Mark::PasteOn] {
            shell.keys(b"echo pushed");
            let let_go = shell.seen.let_go;
            for key in [&b"\x12"[..], b"\x1bc"] {
                shell.keys(key);
                shell.shows(Mark::PasteOn);
                shell.keys(b"\x1b\r");
                shell.shows(ends);
                assert!(shell.line.look(&shell.seen, true), "the line read again");
                assert_eq!(shell.seen.let_go, let_go, "no line taken");
            }
            shell.runs();
            assert!(!shell.is_empty(), "the line pushed is back");
            shell.keys(b"\x03");
            shell.runs();
        }
        // fzf's Ctrl+R, its line taken, then run: the prompt is empty.
        shell.keys(b"\x12");
        shell.shows(Mark::PasteOn);
        shell.keys(b"-hist\r");
        shell.shows(Mark::PasteOn);
        shell.keys(b"\r");
        shell.runs();
        assert!(shell.is_empty());

        // A program of the shell's own process group that left bracketed
        // paste on: the shell's prompts look like a program's until the
        // terminal is reset.
        shell.keys(b"crash\r");
        shell.shows(Mark::PasteOff);
        shell.shows(Mark::PasteOn);
        shell.shows(Mark::PasteOn);
        assert!(!shell.is_empty());
        shell.keys(b"reset\r");
        shell.shows(Mark::PasteOff);
        shell.shows(Mark::Reset);
        shell.shows(Mark::PasteOn);
        assert!(shell.is_empty());
    }

    #[test]
    fn a_program_of_another_group_leaves_no_paste_on() {
        // A shell started at the prompt (`bash -i`, `ssh`) and killed at
        // its own: what it turned on is its own, and the next prompt reads.
        let mut shell = Paste::new();
        shell.keys(b"bash -i\r");
        shell.shows(Mark::PasteOff);
        shell.apart(Mark::PasteOn);
        shell.apart(Mark::PasteOff);
        shell.apart(Mark::PasteOn);
        shell.shows(Mark::PasteOn);
        assert_eq!(shell.seen.paste, Pasting::On);
        assert!(shell.is_empty());
        // The editor's own turning off, read once the command it ran has
        // the terminal: the line taken.
        let let_go = shell.seen.let_go;
        shell.keys(b"ls\r");
        shell.apart(Mark::PasteOff);
        assert_eq!(shell.seen.let_go, let_go + 1);
        shell.shows(Mark::PasteOn);
        assert!(shell.is_empty());
        // fzf from a widget is in the shell's own group: Again still.
        shell.shows(Mark::PasteOn);
        assert_eq!(shell.seen.paste, Pasting::Again);
    }

    #[test]
    fn fish_marks_tell_a_line_run_from_its_own_code() {
        let mut line = Line::new(Editor::Marks);
        let mut seen = Seen::default();
        let mut shows = |line: &mut Line, marks: &[Mark]| {
            for &mark in marks {
                seen.apply(mark, true);
            }
            line.look(&seen, true);
            seen
        };
        let prompt = [Mark::PasteOn, Mark::Prompt, Mark::Prompt];
        let now = shows(&mut line, &prompt);
        line.keys(b"echo a\r", &now);
        shows(&mut line, &[Mark::PasteOff, Mark::Ran, Mark::Done]);
        assert_eq!(line.editor, Editor::Raw, "learned once it reads again");
        let now = shows(&mut line, &prompt);
        assert_eq!(line.editor, Editor::Marks);
        assert!(line.is_empty());
        // Tab: fish runs its completions, bracketed paste off; the Enter
        // in its pager takes one, and no line runs.
        line.keys(b"echo al\t", &now);
        let now = shows(&mut line, &[Mark::PasteOff]);
        line.keys(b"\r", &now);
        let now = shows(&mut line, &[Mark::PasteOn, Mark::PasteOff, Mark::PasteOn]);
        assert!(!line.is_empty());
        // `read`: its prompt, drawn while the line runs, is not the shell's.
        line.keys(b"\x03read x\r", &now);
        let now = shows(
            &mut line,
            &[Mark::PasteOff, Mark::Ran, Mark::PasteOn, Mark::Prompt],
        );
        assert!(!line.look(&now, true), "read's prompt");
        line.keys(b"an answer\r", &now);
        let now = shows(
            &mut line,
            &[Mark::PasteOff, Mark::Done, Mark::PasteOn, Mark::Prompt],
        );
        assert!(line.look(&now, true) && line.is_empty());
    }

    #[test]
    fn without_marks_an_enter_after_a_completion_or_with_alt_waits_for_the_next() {
        // dash, or a shell before its editor is learned.
        let seen = Seen::default();
        let mut line = Line::new(Editor::Marks);
        line.keys(b"rm -r build", &seen);
        line.keys(b"\r", &seen);
        assert!(!line.is_empty(), "not answered yet");
        line.wrote();
        assert!(line.is_empty());
        for keys in [
            &b"echo al\t"[..],
            b"echo al\x1b[Z",
            b"\x12echo",
            b"\x13echo",
            b"echo \x00",
        ] {
            line.keys(keys, &seen);
            line.keys(b"\r", &seen);
            line.wrote();
            assert!(!line.is_empty(), "{keys:?}");
            line.keys(b"\r", &seen);
            line.wrote();
            assert!(line.is_empty(), "{keys:?}");
        }
        line.keys(b"echo one\x1b\r", &seen);
        line.wrote();
        assert!(!line.is_empty(), "Alt+Enter");
        // Escape, then Enter apart: vi's command mode takes the line.
        line.keys(b"\x1b", &seen);
        line.keys(b"\r", &seen);
        line.wrote();
        assert!(line.is_empty());
    }

    #[test]
    fn a_sign_the_shell_does_not_show_again_is_not_learned() {
        // bash without bracketed paste, whose user turns it on and off
        // with printf: the shell's prompt never shows it.
        let mut line = Line::new(Editor::Marks);
        let mut seen = Seen::default();
        line.look(&seen, true);
        line.keys(b"printf '\\e[?2004h'\r", &seen);
        seen.apply(Mark::PasteOn, true);
        line.wrote();
        assert!(line.look(&seen, true));
        line.keys(b"printf '\\e[?2004l'\r", &seen);
        seen.apply(Mark::PasteOff, true);
        line.wrote();
        assert!(line.look(&seen, true) && line.is_empty());
        assert_eq!(line.editor, Editor::Raw);
        // PowerShell learns nothing from marks: its programs share its
        // process group.
        let mut line = Line::new(Editor::Raw);
        let mut seen = Seen::default();
        seen.apply(Mark::PasteOn, true);
        line.keys(b"python3\r", &seen);
        seen.apply(Mark::PasteOff, true);
        seen.apply(Mark::PasteOn, true);
        line.look(&seen, true);
        assert_eq!(line.editor, Editor::Raw);
    }
}
