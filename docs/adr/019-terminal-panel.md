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
  has the terminal, and no full-screen program the alternate screen;
  nothing has been typed there since the user's last
  Enter or Ctrl+C (`follow::Line`, from every byte sent for the user
  while the shell has the terminal: keys, pastes, `ui.terminal_paths`;
  of bytes holding an Enter, what follows the last one decides; an Enter
  after zsh's push-line, Alt+Q, leaves the prompt typed, as zsh fills it
  again, and bash's Ctrl+O and zsh's Alt+A, which run the line and fill
  the next prompt, are keys like any other); the shell has answered the
  last Enter with output; its line editor reads, as it showed at its
  prompts (bracketed paste on: bash, zsh, fish; else the terminal out of
  its canonical mode: mksh, ksh, yash, PowerShell; a shell with no line
  editor, dash, whenever it has the terminal); and the terminal has been
  still for 100 ms (`SETTLE`), so the shell has done what follows the
  Enter it answered (its line editor letting the terminal go, a program
  taking it), which a look between the two would miss.
- Otherwise the pane's folder is held (`Follow::wanted`), as while a
  program has the terminal, and typed once the prompt is empty again:
  after the user's Enter, once what it ran has ended, or after Ctrl+C.
  The user's line runs in the folder where it was typed. A line that
  moves the shell is the user's: the pane follows it there, and the
  folder held is forgotten.
- Keys sent while a program has the terminal are the program's and hold
  nothing: quitting `less` with `q` does not keep the shell from
  following.
- The keys: End then Ctrl+U for bash (readline takes End in its emacs
  and vi insert modes; vi's types Ctrl+E as text), Ctrl+E then Ctrl+U
  for the others, then ` cd '<dir>'` and Enter. At an empty prompt they
  kill nothing the user typed, in emacs keys or vi's (zsh's vi keys type
  Ctrl+E as text, which Ctrl+U takes back); in emacs keys they clear a
  prompt the shell filled again itself (zsh's push-line, `print -z`). No
  mark, no yank: the kill ring stays the user's, and nothing waits for
  the next prompt. PowerShell's line is the `Set-Location` alone: it is
  typed on Unix only, where Escape is a prefix of its emacs keys (who
  has the terminal is not known on Windows yet, so nothing is typed
  there; `cmd`'s line keeps its Escape).
- A volume let go of (ADR-149) is left only at an empty prompt too, at
  once while it settles, and never held: a shell with a line typed, as
  one running a program, keeps its folder, and the volume may be
  refused as busy.

This keeps the line rather than putting it back after the folder
changes, as the user asked: it runs where it was typed, unedited, and
the shell follows once it is run or cleared.

Limits, each tried on a pseudo-terminal:

- An Enter that leaves the shell at a continuation prompt (an open
  block, a quote) counts as an empty line: the `cd` becomes a line of
  the block. Only a shell's prompt marks (OSC 133, which fish 4 emits)
  could tell; that is left for later.
- A command the user's Enter starts that reads with the shell's own line
  editor (fish's `read`, bash's `read -e`, ksh93's `read`, PowerShell's
  `Read-Host`), in a shell showing no bracketed paste one that reads
  keys one by one (`read -n 1`), and in dash any `read` or `$(…)`,
  looks like the prompt: it gets the `cd` as its line, as it did before.
  Those that read the terminal's line (bash's and zsh's `read`,
  `$(head -n1)`) wait for the prompt, as do zsh's `read -q` and bash's
  `read -n 1` where the shell shows bracketed paste.
- In zsh's vi keys, which zsh takes by itself where `$EDITOR` names vi,
  Ctrl+U kills only back to where insert began: a prompt zsh filled
  again itself (`print -z`, a widget) is not cleared, and the `cd` joins
  that line, which runs. In its emacs keys, a prompt it filled with
  several lines keeps all but the last, which run before the `cd`.
- PowerShell runs its programs in its own process group: one that reads
  the terminal out of its canonical mode on the main screen (ssh, a
  REPL) looks like its prompt and gets the `cd`, as before. A
  full-screen program, on the alternate screen, never does, whatever
  the shell.
- Keys typed ahead while a program runs, which the shell reads once it
  ends, are not seen: the `cd` clears them into the kill ring.
- A line emptied with its own keys (Ctrl+U, Backspace) counts as typed
  until Enter or Ctrl+C.
- dash drops the line it reads after a Ctrl+C at its prompt, a `cd`
  included.
