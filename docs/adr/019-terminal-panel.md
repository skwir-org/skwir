# ADR-019: A terminal panel, and which engine draws it

Status: accepted, 2026-09-26. Built on Linux; compiled only for macOS and
Windows (on Windows the pane and the shell do not follow each other:
`docs/PORTING.md`, section 9).

## Context

Dolphin's F4 terminal follows the folder shown, and a `cd` typed there
takes the view along; people miss it elsewhere. Skwir only had "Open
Terminal Here" (Shift+F4), handing the folder to `$TERMINAL`, which then
knows nothing of the pane.

Principle 4 says use the user's terminal, but it cannot be embedded (no
way on Wayland; X11's XEmbed is gone). So the panel needs its own VT
engine, within principle 2's budget:

- **libghostty-vt:** likely the best core long-term, but its 0.2 API is
  unstable, and building needs Zig 0.16 and downloads Ghostty's source in
  `build.rs`. Not now.
- **`alacritty_terminal`: chosen.** Pure Rust, Apache-2.0, behind Alacritty
  and Zed's terminal; brings the pty, an event loop and selection; most
  dependencies already in the tree.
- `vt100`, `wezterm-term`: less used in this role.

Zed's terminal crates are GPL; nothing is taken from them.

## Decision

- **The `terminal` plugin** owns the pty and the engine
  (`alacritty_terminal` 0.26). It registers a `TerminalProvider` in
  `App::terminals`, `terminal.program`, `terminal.scrollback`,
  `terminal.follow` and F4. Disabling it hangs up every shell it started,
  even if the UI still holds a handle
  (`crates/plugins/terminal/tests/session.rs`).
- **The engine never leaves the plugin.** Core's `terminal` module defines
  what the UI draws (`Screen`) and sends (`Input`), free of toolkit and
  engine types, so another engine (libghostty-vt, once stable and buildable
  offline) replaces only the plugin. Core holds it because plugin and UI
  must agree, like `media::MediaSession`.
- **Nothing waits on the UI thread.** The engine's thread reads and parses
  the pty; the session thread takes inputs and publishes a `Screen` (`Arc`
  swap plus revision), waking the app at most every 8 ms, so a flood costs
  a frame per refresh. The UI's `sync` compares a revision. The shell
  starts on a worker (`Shell::off_thread`): a fork, and a working directory
  on a disk that may sleep. Idle, every thread sleeps.
- **Pane and shell follow each other** without shell integration:
  - Pane to shell: the plugin types `\x05\x15 cd '<dir>'\r` (clear the
    prompt; a leading space keeps it out of most histories; quoted for the
    shell's family) only while the shell's process group has the terminal
    (`tcgetpgrp`), so an editor never gets it; a folder asked for meanwhile
    is typed when the shell is back. Unknown shells (nu, xonsh) are never
    typed into.
  - Shell to pane: after output the plugin reads the shell's working
    directory; a change it did not type is the user's, and the pane
    follows.
- **Keys.** With the keyboard in the terminal, every root binding is the
  shell's (`NoAction` in the `Terminal` context): Tab completes, Ctrl+L
  clears. Only F4 and Ctrl+Shift+P (the palette) reach the window.
  Ctrl+Shift+C / V copy and paste; Shift+PgUp / PgDn page the history.
  Text goes through gpui's input handler (dead keys, compose, input
  methods); other keys are xterm-encoded by the plugin.
- **Drawing.** The grid element (`elements/terminal.rs`) measures cell and
  grid in `prepaint` and sends a size only when it changes. ASCII runs are
  shaped at exactly the cell width, ligatures off, each run at its own
  column, so bold or fallback glyphs cannot drift. ANSI colours are theme
  tokens (`Theme::terminal`). The cursor does not blink (animations must
  end by themselves); unfocused, it is an outline.
- **Clipboard.** Selection copies to the primary selection; the middle
  button pastes. Programs cannot touch the clipboard (OSC 52 off). Paste
  is bracketed when asked; an end marker inside pasted text is dropped.
- **One terminal per window,** under the panes of the tab shown, following
  the active pane. F4 hides it without ending the shell; the shell exiting
  closes it. Open state and height are remembered (`session.rs`); a
  restored panel starts its shell at the first sync, never before the
  first frame.

## Consequences

- Never opened, the panel allocates nothing and runs no thread.
- The shell's folder comes from `process::working_dir`: `/proc/<pid>/cwd`
  on Linux, `proc_pidinfo` on macOS (compiled only), nothing on Windows
  (`docs/PORTING.md`, section 9).
- Environment: `TERM=xterm-256color`, `COLORTERM=truecolor`,
  `TERM_PROGRAM=skwir`; the engine adds `ALACRITTY_WINDOW_ID`, `WINDOWID`.
- F4 inside a program that uses it (mc's Edit) closes the panel instead.
- Not yet: mouse reporting (htop, mc take no clicks; the wheel on the
  alternate screen sends arrows), showing input-method text while
  composed, the kitty keyboard protocol, history search, a font size of
  its own. Links came with ADR-029.

## Amendments

### 2026-09-26: measured

Release build, Xvfb with lavapipe, isolated XDG directories, a 5-entry
folder.

| Measure                                | Result                                                       |
| -------------------------------------- | ------------------------------------------------------------ |
| Stripped binary                        | 44.95 → 45.45 MB (+1.1 %)                                     |
| Idle PSS, panel closed (3 starts each) | 89.9/90.0/90.5 → 90.2/90.6/90.3 MB (noise); 84 threads       |
| Opening the panel                      | +2.3 MB PSS (1.9 MB heap); 2 threads per session             |
| Opening it first in a fresh process    | +45 MB, mostly lavapipe's first mono text (18 MB libLLVM, 14 MB GPU buffers), as for a text preview |
| 300 000 lines of `seq`                 | +29 MB PSS (history: 10 000 × 100 cells × 24 B); ~6.4 cores for 2 s under lavapipe, then 0 % |
| Idle, panel open                       | 0 % CPU                                                      |

### 2026-10-14: the copy and paste keys

The decision named Ctrl+Shift+C / V, but nothing bound them: only the
palette ran `ui.terminal_copy` and `ui.terminal_paste`. Ctrl+Shift+C
reached the program as Ctrl+C (`0x03`): copying interrupted it.
Ctrl+Shift+V arrived as Ctrl+V.

- Both are bound in the `Terminal` context. `keymap::install` binds the
  window's shadowed keys before every other binding, so a key bound in
  the terminal wins over the same keys bound to the window in any layer
  (a user's Ctrl+Shift+C for the whole window had silenced it again). A
  test reads the bindings as GPUI does.
- Shift+Insert pastes what the middle button pastes, the primary
  selection, on Linux (`ui.terminal_paste` with `from: primary`), as
  xterm, Konsole, foot, kitty and Alacritty do. On Windows Ctrl+Insert
  and Shift+Insert copy and paste the clipboard, as Windows Terminal
  does; on macOS Cmd+C and V. Both are compiled only.

### 2026-10-14: the terminal's menu

The right button (or the Menu key) opens a menu: Copy (when something
is selected), Paste, Select all (Ctrl+Shift+A), and Clear the history
when there is one. On a link, the items a Ctrl+click and its tooltip
gave: Follow link (saying where it leads when a program wrote it), in a
new tab for a path, and Copy link address or Copy path.

- Select all and Clear the history are the session's
  (`Input::SelectAll`, `Input::ClearHistory`). Everything selected ends
  at the last line written or the cursor, not at the blank rows under
  the prompt. The history is cleared as a program's `CSI 3 J` clears it:
  the screen stays, a selection in the history goes.
- From the keyboard the menu stands above the cursor's cell, which the
  grid marks in its prepaint, or above the panel when no cursor is
  drawn: the terminal is at the window's foot.
- Shift+F10, the other key of a menu, stays the program's, as the other
  F-keys are.
- An agent may open the menu; selecting everything (the desktop's
  primary selection on Linux) and clearing the history ask first, as
  copying does.

### 2026-10-14: paths typed at the prompt

Files dropped on the terminal, or the selection with Ctrl+Shift+Enter
(`ui.terminal_paths`, from the files or the terminal, as Midnight
Commander puts a path on its command line), are typed at the prompt,
each quoted for the shell and followed by a space; the keyboard goes to
the terminal for the rest of the command.

- The session quotes them (`TerminalSession::quote`, answered from
  memory), with the rules the `cd` it types follows (`follow::word`):
  absolute, no control character, UTF-8; for `cmd`, no `%` or `"`. A
  shell whose quoting is not known gets nothing, and the window says so.
- They go as a paste: bracketed when the shell asked, never with an
  Enter, so nothing runs.
- A drop asks nothing there: no file is copied or moved.
- Only the user types paths into a shell: an agent may not run
  `ui.terminal_paths`, as it may not paste.

### 2026-12-10: the shell follows only at an empty prompt

A `cd` typed for the pane cleared what the user had typed at the prompt
and not run, which was lost. Putting the line back through the line
editor's kill ring, the first answer that day, edited it in ways a
review found harmful: in an open `for … do` the restored line ran in
the new folder; `!$` and `!!` named the plugin's `cd`; in vi's command
mode the `#` it typed ran the line, and in zsh's vi keys Ctrl+U killed
only back to where insert began, so the line ran with the `cd` after it;
the kill ring was the plugin's; its last keys reached whatever read
next. So the plugin no longer edits a line the user typed: it types a
`cd` only at an empty prompt, and holds the folder until there is one.

- An empty prompt (the session's `at_prompt`): the shell's process group
  has the terminal, on the main screen (a full-screen program has the
  alternate one); its line editor reads; and nothing is typed there
  since the last line the shell ran, or Ctrl+C (`prompt::Line`).
- How the line editor shows that it reads and that it ran a line is
  learned from the shell (`prompt::Editor`), the strongest sign kept:
  - Its own marks (OSC 133, which fish 4 writes, as does a shell
    integration): a line is run once `C` follows its Enter, and the
    editor reads while its prompt (`A`, `B`) is drawn and no line runs
    (fish's `read` draws its prompt while one does).
  - Bracketed paste (bash, zsh): the line editor turns it off as it
    takes a line, on as it reads again; a line is run once it is turned
    off after its Enter. Turned on again while it is on, it is a
    program a widget runs (fzf, skim), which ends turning it off, or on
    as it found it (fzf, where the terminal answers its question, as
    the engine does): either gives the line back to the editor, kept,
    and is no line taken. fish turns it off and on around code of its
    own too (a completion, an abbreviation, Alt+Enter), its line kept:
    there only its marks tell.
  - The marks are read in the shell's output as it passes to the engine
    (`prompt::Scan`, in the pty the event loop reads, `Watched`), so
    none blinks by between two looks. A sign is learned once an Enter
    was answered so and the editor then showed that it reads: a command
    that writes one (`printf`) does not teach it. PowerShell, whose
    programs run in its own process group, learns none.
  - A turning of bracketed paste read while a program of another
    process group has the terminal (a command, a shell the user's line
    starts, `ssh`) is that program's, as the session asks the terminal
    once a mark is read: the line editor let go before it ran, so a
    shell killed at its prompt, or a connection lost there, leaves
    nothing on. One turning it off while the editor's was on is the
    editor's own, read once the command had the terminal. A mark is
    read just after it is written: a program's is taken for the shell's
    only where the program lost the terminal in between, writing it as
    it ends, which a shell waiting at its prompt does not.
  - Neither shown (mksh, ksh, yash, PowerShell and bash without
    bracketed paste, by the terminal out of its canonical mode; dash,
    with no line editor, whenever it has the terminal): an Enter is
    taken to run the line once the shell answers it with output and the
    terminal is then still for 100 ms (`SETTLE`), so the shell has done
    what follows it (its line editor letting the terminal go, a program
    taking it). But one with Alt (Escape before it in the same bytes),
    and one after Tab, Shift+Tab, Ctrl+R, Ctrl+S or Ctrl+Space since the
    last Enter (what may offer a completion or a search), count as keys:
    the next Enter empties the line.
- What is typed: every byte sent for the user (keys, pastes,
  `ui.terminal_paths`) while the line editor reads them; keys sent while
  a program has the terminal or the alternate screen, or a command reads
  (`read`), are not the line's, so quitting `less` with `q` or answering
  a `read` holds nothing. A program a widget runs (fzf's Alt+C, Ctrl+R,
  Ctrl+T) has the terminal in the shell's process group, on the main
  screen: its keys are not the line's where it turns bracketed paste on
  again. Where it turns nothing on, in bash and zsh, an Enter after an
  Alt+letter that edits no word, or a Ctrl key that edits nothing
  (`^G ^O ^Q ^X ^Z ^\ ^] ^^`), since the last Enter leaves the line
  typed: a widget may have read it, run a line of its own and pushed the
  user's to the next prompt, which runs with the `cd` in zsh's vi keys
  and is killed by it in emacs keys. The next Enter empties it. An
  Enter that only took what the editor offered (fish's pagers, after
  Tab or Ctrl+R; zsh's menu selection) or opened a line more
  (Alt+Enter in zsh and fish; an open block in fish) leaves the line
  typed. An Enter after zsh's push-line (Alt+Q) leaves
  the next prompt typed, as zsh fills it again; bash's Ctrl+O and zsh's
  Alt+A, which run the line and fill the next prompt, are keys like any
  other.
- The `cd` waits 100 ms after the user's last key (a Ctrl+C), for the
  shell to act on it; where the shell shows its marks, its output delays
  nothing, so a job writing in the background does not hold it back.
- Otherwise the pane's folder is held (`Follow::wanted`), as while a
  program has the terminal, and typed once the prompt is empty again:
  after the user's line is run, once what it ran has ended, or after
  Ctrl+C. The user's line runs in the folder where it was typed. A line
  that moves the shell is the user's: the pane follows it there, and the
  folder held is forgotten.
- The keys: End then Ctrl+U for bash (readline takes End in its emacs
  and vi insert modes; vi's types Ctrl+E as text), Ctrl+E then Ctrl+U
  for the others, then ` cd '<dir>'` and Enter. At an empty prompt they
  kill nothing, in emacs keys or vi's (zsh's vi keys type Ctrl+E as
  text, which Ctrl+U takes back). No mark, no yank: the kill ring stays
  the user's, and nothing waits for the next prompt. The `cd` is the
  line's until the shell runs it. PowerShell's line is the
  `Set-Location` alone: it is typed on Unix only, where Escape is a
  prefix of its emacs keys (who has the terminal is not known on
  Windows yet, so nothing is typed there; `cmd`'s line keeps its
  Escape).
- A volume let go of (ADR-149) is left only at an empty prompt too, at
  once while it settles, and never held: a shell with a line typed, as
  one running a program, keeps its folder, and the volume may be
  refused as busy.

This keeps the line rather than putting it back after the folder
changes, as the user asked: it runs where it was typed, unedited, and
the shell follows once it is run or cleared.

Where a line is edited after all, each tried on a pseudo-terminal:

- Keys typed ahead while a command ran, which the shell reads at its
  next prompt, are not seen: Ctrl+U clears them into the kill ring
  before the `cd`.
- A prompt the shell filled itself (zsh's `print -z`, a widget): its
  emacs keys clear it; in zsh's vi keys, which zsh takes by itself where
  `$EDITOR` names vi, Ctrl+U kills only back to where insert began, so
  the `cd` joins that line, which runs. In emacs keys, a prompt filled
  with several lines keeps all but the last, which run before the `cd`.
- A continuation prompt in bash and zsh (an open block, a quote): their
  line editor takes the line and reads again, so it counts as empty and
  the `cd` becomes a line of the block. fish keeps reading there; a
  shell integration's marks would tell in bash and zsh.

Other limits:

- A command the user's line starts that reads with the shell's own line
  editor (bash's `read -e`, zsh's `vared`, ksh93's `read`, PowerShell's
  `Read-Host`), in a shell showing no bracketed paste one that reads
  keys one by one (`read -n 1`), and in dash any `read` or `$(…)`,
  looks like the prompt: it gets the `cd` as its line. Those that read
  the terminal's line (bash's and zsh's `read`, `$(head -n1)`), fish's
  `read`, zsh's `read -q` and bash's `read -n 1` where the shell shows
  bracketed paste wait for the prompt.
- PowerShell runs its programs in its own process group: one that reads
  the terminal out of its canonical mode on the main screen (ssh, a
  REPL) looks like its prompt and gets the `cd`. A full-screen program,
  on the alternate screen, never does, whatever the shell.
- A sign the shell stops showing (bracketed paste turned off in bash or
  zsh, `exec` into a shell without it) leaves its prompt looking like a
  command that reads, and the shell follows no more in that session. A
  sign dropped is not told from such a command (bash's `read` after a
  prompt looks as dash's prompt after `exec dash`), which would get the
  `cd` again if the sign were let go of.
- Where neither marks nor bracketed paste show, output that never stops
  (a job writing in the background at least every 100 ms) holds the
  `cd` back while it writes.
- A line emptied with its own keys (Ctrl+U, Backspace) counts as typed
  until it is run or Ctrl+C; so does a line run with an Enter after a
  key that may run a widget (above) where none ran, until the next line.
- A widget's program that turns nothing on, bound to a key that edits
  (a word key with Alt, a letter) or in a shell that shows no sign,
  where its Enter is taken for the line's.
- A program of the shell's own process group (a widget's) that ends
  with bracketed paste left on (killed), or one of another that turns
  it on as it ends, makes the shell's prompts look like a widget's
  program, so the shell follows no more until the terminal is reset
  (`reset`, which writes `RIS`).
- dash drops the line it reads after a Ctrl+C at its prompt, a `cd`
  included.
