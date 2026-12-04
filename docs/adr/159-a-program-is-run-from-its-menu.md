# ADR-159: A program is run from its menu

Status: accepted 2026-12-03, on the user's choices for skwir-org/skwir#26
(a Run item for executables). Built on Linux the same day, checked in a
window on Xvfb; macOS compiled only; Windows has no Run (5). Amended the
same day on the user's choices for skwir-org/skwir#29 (double-clicking a
program): opening a program is a setting, Open it by default (3); a
program nothing opens says so, with what runs it (6); Skwir's own viewer
is no fallback for Open (7). Amended 2026-12-04, reported by the user: a
start refused as not found says what was not (2), and, on the user's
choice, a program run in the background that fails says so as it ends
(2); and, after the review before 0.9.0, on the user's choice, the
setting counts one program opened alone whose name may be one too (3),
and Run by path asks what the menu asks (6).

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
     A link, by its target's name and its own alike (amended 2026-12-04,
     `mime::named_as_a_program`).
2. **Two items, Run and Run in Terminal**, in the group that opens it,
   after Open (orders 1 and 2): Skwir cannot tell a program that opens a
   window from one that writes to a terminal, and a script may be either.
   Both run the file alone, in its folder, off the window's thread in its
   lane. Run starts it in the background, what it writes going nowhere;
   Run in Terminal opens the user's terminal there, kept open on their
   shell once it ends (`open::then_your_shell`), for what it wrote. A
   program that does not start (no permission on its drive, no `#!` line)
   is said. Where the system says only that something was not found, what
   was not is said (amended 2026-12-04): the interpreter its `#!` line
   names, that line ending as on Windows, or the loader of a program built
   for another system (`program::starter_of`, read in `process::spawn`
   once the start failed), never as if the program had gone. One run in
   the background that fails once started (amended 2026-12-04, the user's
   choice) says so as it ends, with Run in Terminal, which shows what it
   wrote: "“….sh” failed: it ended with status 127", "… it crashed
   (SIGSEGV)", in the words custom actions say it with
   (`process::ended_said`). One that succeeds, or that someone stopped
   (`SIGTERM`, `SIGKILL`, `SIGINT`, `SIGHUP`: a task manager's End or
   Kill), says nothing: no file manager tells how a program it started
   ended, and a program with a window closing is no news. What it wrote
   is not kept: piped to Skwir, a program that outlives it would be killed
   by its next write once Skwir quits (`SIGPIPE`).
3. **Double-click and Enter open a program as the user chose**
   (amended for #29), the setting `open-with.programs` in Settings ›
   General › Opening files, where Run is (5):
   - **Open it**, the default: what the type's application does, as
     before (a script shows in its editor). A program runs only when Run
     is chosen, so a script just downloaded, or any file of an exFAT
     drive, never starts by a stray double-click.
   - **Ask each time**: a question that stays until answered (Run, Run in
     Terminal, and Open in the application that opens its kind of file
     where one does); closed, nothing is done.
   - **Run it**: as Run does, in the background.

   The setting counts only a file that is a program **by its bytes**
   (`skwir_platform::program`: a `#!` line; an ELF executable, or a
   shared object with an interpreter or marked a position-independent
   executable, never a library; a Mach-O executable, whole or universal),
   read on the worker that opens it, and that the user may run by its
   mode as stat-ed then: stricter than the menu, which reads no bytes, so
   neither a photo marked executable nor a `README` of an exFAT drive
   ever runs on a double-click.

   Amended 2026-12-04 (the review before 0.9.0, the user's choice): it
   counts a program only where its **name** says it may be one too, as
   the menu's Run asks it (`mime::may_be_a_program`): an `invoice.pdf`
   that is a program by its bytes, extracted with its run bit, opens as a
   document, never runs nor asks. A link is asked by both its names, its
   target's and its own, which the user sees (`mime::named_as_a_program`,
   the menu's `runs` and Run alike): a link `invoice.pdf` to a program
   named `invoice` is a document too. And it counts only a file **opened
   alone**: Enter on many files opens each as its type, never starting
   every program selected nor asking of each, as Run takes one program.
   What is opened is read only where what is done hangs on it (Ask, Run
   it, or on Linux nothing that opens it), never for every file opened.
4. **Two commands of the `open-with` plugin**, `open_with.run` and
   `open_with.run_in_terminal`, which check what they are given as the
   menu does and say why not ("… is no program you may run"). An agent's
   call asks the user first (`Effect::Acts`, as Run Command…); a window
   answering another program's dialog offers neither (they open
   elsewhere). Never a plan, never undone: what a program does is its
   own, as Open's application's is.
5. **Linux and macOS** (Unix, where a file has a run bit). Windows has no
   Run: its Open runs a program, and its files have no run bit to ask.
6. **A program nothing opens says so** (amended for #29), under Open it
   on Linux: the desktop's opener would refuse it (KDE's `kde-open` runs
   no program: KIO's "launching executables is not allowed in this
   context") or show it in a viewer with nothing to show. A notice says
   "… is a program", with Run and Run in Terminal buttons, which run that
   file (`open_with.run` takes a `path`, whole as every path given from
   outside the window: one the user may run whose name says it may be a
   program, as the menu asks; amended 2026-12-04, where its bytes were
   enough and a relative path was taken before); one the user may not
   run is said so, with no button. A Mac's opener runs a Unix program in
   Terminal, as Finder does, and is left to.
7. **Skwir's own viewer is no fallback for Open** (amended for #29).
   `skwir view`'s entry (ADR-151) declares `application/octet-stream`,
   which the catalog, as the desktop, takes for every file's parent: a
   program no application declares opened in it ("No preview").
   `Catalog::default_for_lineage` now passes it by but where a list names
   it the default for the file's own type (the user's choice); Open With
   still lists it.

## Consequences

- A file of an exFAT drive whose name says nothing (a `README`) shows
  Run; run, it fails, saying why. Its name is all a menu may read.
- `runs` is a menu's token, as `kind:` and `has:` are: a key binding's
  `when` (the pane's key context) has no types.

## Rejected

- **Running on double-click**, or asking each time (Run, Display,
  Cancel), as the default: what starts a program must be chosen, never a
  habit's click. Each is the user's to choose (3, amended for #29).
- **A program typed by its name for the double-click** (amended for
  #29): what the menu offers Run for may be any file of an exFAT drive
  whose name says nothing; a double-click that runs must know it is one.
- **Reading the file as the menu opens** (`#!`, an ELF header) to type a
  program by its bytes: a menu opens from memory, and a drive may be a
  server that waits.
- **The run bit alone**: every file of an exFAT drive would offer Run.
- **One item that guesses where to run**: wrong for a script that opens
  a window, or a program that writes and ends.
- **Agents refused (`UserOnly`)**: stricter than Run Command…, which
  runs any command line once the user allows it.
