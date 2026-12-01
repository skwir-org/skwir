# ADR-157: A dialog goes to the folder of your window

Status: accepted 2026-11-29, on the issue's design (skwir-org/skwir#21:
a dialog that comes to where the user just was in Skwir). Amends
ADR-144 (decision 8: what Skwir Tabs is for, with a key and a setting
beside it). Built on Linux, which alone has these dialogs (ADR-141, 11),
the same day, checked in a headless compositor (Umbriel's, with a
virtual keyboard kept: without a keyboard no window is told it is
active): a dialog following to the window used last, Back, a folder gone
to in the dialog keeping it there, Ctrl+G.

## Context

- **A dialog and the user's windows are one program** (ADR-141, 2–3):
  whichever started first, both are windows of one skwir. The dialog
  reads the windows' tabs directly, with no bus.
- **"The window used last" is already defined**: the workspace's order of
  use (`Workspace::windows_by_use`, ADR-122), which Skwir Tabs follows,
  that window's folder first (ADR-144, 8).
- **Nobody tells a program which window had the focus before its own**:
  on Wayland a program hears only of its own windows, and a timer would
  be a guess. What Skwir can tell is whether one of the user's windows was
  used since the dialog's window last had the focus.
- **A name typed is no sign the user settled a folder**: it stays when the
  folder changes, and programs often fill it in.

## Decision

1. **Ctrl+G in a dialog's window goes to the folder of the window used
   last** (`ui.chooser_last_window`, bound in `choosing`): the first of
   Skwir Tabs. One step of history, so Back returns. Where the user has
   no window of their own showing a folder, or that folder does not
   open, it says so (amended 2026-12-01: it did nothing, saying
   nothing).
2. **A dialog may follow the user to that folder by itself**
   (`ui.dialog_follows`, Settings › General, beside Open and save dialogs,
   off by default). As the dialog's window gets the focus, it goes there
   when both hold:
   - one of the user's own windows was made the active one since the
     dialog's window last got the focus, or since it opened
     (`Workspace::own_uses`, counted where the workspace makes a window
     active, compared with the count as the dialog's window last got the
     focus: the window the user goes to may be told it is active before
     the dialog's is told it is not);
   - the user did nothing in the dialog since it was put where it is (as
     it first showed a folder, or as it last followed them) that the
     switch would undo: the folder shown is the one it was put in, nothing
     is selected but what it was put with, no filter is typed.
   A folder gone to in the dialog stops it while the dialog shows
   another folder than the one it was put in: the dialog is the user's
   then; gone back to that one (Back), nothing done there since, it
   follows again (amended 2026-11-30: built so, said "for good" at
   first). Back returns to where it was.
3. **Off by default because of saving**: the user glances at a Skwir
   window for something else, comes back, presses Enter, and the file
   lands in another folder. Ctrl+G covers the deliberate case.

## Consequences

- The workspace counts the uses of the user's own windows; a dialog's or
  a viewer's window is no use of them.
- The switch is a navigation like any other (`App::navigate`): history,
  the dialog's per-folder memory (ADR-145) and the filter of the request
  apply as they do for a place clicked.

## Rejected

- **A timer** ("a window had the focus less than a second before"): a
  guess, wrong on a slow machine and on a quick one.
- **A name typed stops the switch**: programs fill the name in, so it
  would stop it almost always, and the name stays as the folder changes.
- **On by default**: see 3.

## Amendment, 2026-12-01: Ctrl+G is following

On the user's answer after the review (CO-8). Ctrl+G went to the folder
without putting the dialog there: what the dialog compared as it next
got the focus was still where it first showed a folder, so after a
Ctrl+G it never followed by itself again until Back took it there.

- **Ctrl+G follows, as the dialog does by itself**: one way to follow
  (`Shell::chooser_follow`), which goes to the folder and puts the
  dialog there (its folder and selection then, what decision 2
  compares). After a Ctrl+G, the dialog follows the user again as it
  gets the focus, where they did nothing in it since.
- **A Ctrl+G that cannot follow says why**, in the window's status: no
  window of the user's shows a folder, or that folder does not open.
  Following by itself, it says nothing: the user asked for nothing then.
