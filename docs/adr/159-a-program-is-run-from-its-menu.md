# ADR-159: A program is run from its menu

Status: accepted 2026-12-03, on the user's choices for skwir-org/skwir#26
(a Run item for executables). Built on Linux the same day, checked in a
window on Xvfb; macOS compiled only; Windows has no Run (5).

## Context

- **Open hands a file to the desktop** (`open::open_path`), so on Linux
  what a program does when opened depends on the handler `xdg-open`
  finds for its type: often none for a program, an editor for a script.
  Windows' Open runs an `.exe`; macOS's runs a Unix program in Terminal.
- **The run bit alone says little**: a drive formatted for Windows
  (exFAT, NTFS) mounted by udisks gives every file `rwxr-xr-x`, photos
  included. FAT is mounted with `showexec`.
- **A menu opens from memory**: what it offers is told by the entries as
  listed and stat-ed (their mode, owner and group) and their names, never
  by reading them. A program's name seldom says what it is (`backup`,
  `setup.bin`); a script's (`.sh`, `.py`) and an AppImage's do, and the
  type database marks those as descending from `application/x-executable`.
- **Run Command…** (the shell plugin) and custom actions (ADR-152)
  already start programs; an agent's call of either asks the user first.

## Decision

1. **Run shows for one program the user may run**: the menu's `runs`
   token, which holds of one entry selected when both hold:
   - the user may run it by its mode, owner and group as stat-ed (a
     link's are its target's): the run bit of their class, owner, else
     group, else others; any for root (`Entry::may_run`, `op::Me::may_run`);
   - its name types it as what may be a program
     (`mime::may_be_a_program`): its type descends from
     `application/x-executable` (a program, a script, an AppImage), or its
     name says nothing of what it is (no type, `application/octet-stream`).
     A library (`.so`), a picture, a document never, whatever their mode.
2. **Two items, Run and Run in Terminal**, in the group that opens it,
   after Open (orders 1 and 2): Skwir cannot tell a program that opens a
   window from one that writes to a terminal, and a script may be either.
   Both run the file alone, in its folder, off the window's thread in its
   lane. Run starts it in the background, what it writes going nowhere;
   Run in Terminal opens the user's terminal there, kept open on their
   shell once it ends (`open::then_your_shell`), for what it wrote. A
   program that does not start (no permission on its drive, no `#!` line)
   is said.
3. **Double-click and Enter never run a program**: Open stays what it is,
   the type's application. A program runs only when Run is chosen, so a
   script just downloaded, or any file of an exFAT drive, never starts by
   a stray double-click.
4. **Two commands of the `open-with` plugin**, `open_with.run` and
   `open_with.run_in_terminal`, which check what they are given as the
   menu does and say why not ("… is no program you may run"). An agent's
   call asks the user first (`Effect::Acts`, as Run Command…); a window
   answering another program's dialog offers neither (they open
   elsewhere). Never a plan, never undone: what a program does is its
   own, as Open's application's is.
5. **Linux and macOS** (Unix, where a file has a run bit). Windows has no
   Run: its Open runs a program, and its files have no run bit to ask.

## Consequences

- A file of an exFAT drive whose name says nothing (a `README`) shows
  Run; run, it fails, saying why. Its name is all a menu may read.
- `runs` is a menu's token, as `kind:` and `has:` are: a key binding's
  `when` (the pane's key context) has no types.

## Rejected

- **Running on double-click**, or asking each time (Run, Display,
  Cancel): what starts a program must be chosen, never a habit's click.
- **Reading the file as the menu opens** (`#!`, an ELF header) to type a
  program by its bytes: a menu opens from memory, and a drive may be a
  server that waits.
- **The run bit alone**: every file of an exFAT drive would offer Run.
- **One item that guesses where to run**: wrong for a script that opens
  a window, or a program that writes and ends.
- **Agents refused (`UserOnly`)**: stricter than Run Command…, which
  runs any command line once the user allows it.
