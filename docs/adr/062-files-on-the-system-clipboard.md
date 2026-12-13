# ADR-062: Files on the system clipboard

Status: accepted, 2026-10-16. Built on Linux (X11 and Wayland). Amended
2026-12-11: macOS and Windows have their part (decision 7). Amended
2026-12-12: on Windows a cut pasted ends both ways (decision 8).
Amended 2026-12-13: a Mac's file URLs are promised, and Skwir pastes its
own copy from what it copied (decision 9).

## Context

- Copy and Cut filled a clipboard of Skwir's own (the `ops-basic`
  plugin's: entries by identity, whether they were cut, where from). Other
  applications saw nothing: a file copied in Skwir could not be pasted in
  another file manager, nor one copied there in Skwir.
- Every Linux file manager puts files on the system clipboard, in two
  families that do not read each other (checked on 2026-10-16: Dolphin
  26.08, Thunar 4.20.7 and PCManFM-Qt 2.3 run on a display of their own,
  the clipboard read after each copy and cut; Nautilus, Nemo and Caja
  from their sources):
  - GTK's (Nautilus, Thunar, Nemo): `x-special/gnome-copied-files`,
    `copy` or `cut` then one `file://` URI a line; Caja the same bytes
    as `x-special/mate-copied-files`. Text: the paths, one a line.
  - KDE's (Dolphin): `text/uri-list`, and `application/x-kde-cutselection`
    = `1` for a cut. Text: `file://` URLs.
  - Thunar reads only GNOME's list: it cannot paste Dolphin's files
    (Paste greyed). Dolphin reads only the URI list: Thunar's cut pasted
    in Dolphin was copied, the file left in both folders. PCManFM-Qt
    offers and reads both, and moved Dolphin's cut.
  - A name that is not UTF-8 (`lat\xe9.txt`): Thunar wrote its byte
    (`lat%E9.txt`); Dolphin wrote `lat%EF%BF%BD.txt`, another file.
- Windows Explorer puts `CF_HDROP` and "Preferred DropEffect" (a cut is
  a move), and no text. Finder puts one `public.file-url` per file and
  has no cut (Option-Command-V moves at paste time).
- gpui's clipboard held text and images only, wrote one text, read
  another application's text on the UI thread without a deadline
  (Wayland's pipe) or for up to 4 s per format (X11), and never said that
  the clipboard changed.

## Decision

1. **The system's clipboard is the one clipboard.** Copy and Cut put the
   files on it (`Outcome::Files`, which the window writes); Skwir's own
   remembers what it put there, by identity, while it is still there.
   Once anything else is copied, by another application or in Skwir (a
   path, a name being renamed), Skwir's is forgotten and cut entries are
   no longer dimmed, as in every file manager.
2. **Both families are offered**, so any of them pastes: GNOME's list
   (no trailing newline, which Nautilus 44 refuses), MATE's, the URI list
   (CRLF), KDE's cut flag on a cut, and the paths as text, one a line, as
   Copy Path writes them. A name that is not UTF-8 is percent-encoded byte
   for byte in the URIs; in the text it is written as its URI (Thunar's
   choice), never lossily.
3. **Pasting what another application copied** reads GNOME's list, then
   MATE's, then the URI list with KDE's flag, on a worker, never on the
   UI thread. Only `file://` URIs are files: Skwir speaks no file-system
   protocol (ADR-021), so others are left out and said. The paste is a
   copy or a move as the clipboard says, applied at once and undoable, as
   a drop from another application is (its entries read from the disk on
   a worker). Text is never taken for paths.
4. **The command asks the window for it.** `clipboard_paste` with nothing
   in Skwir's clipboard answers `WantsClipboard` (typed, as
   `NothingSelected`); the window reads the system's and runs it again
   with what it holds as `clipboard` (`ClipboardArg`: entries and whether
   they were cut). An agent or a script passes `clipboard` itself, or is
   told the clipboard holds nothing; it never reads the user's.
5. **Pasting Skwir's own cut empties the system clipboard** once every cut
   entry has moved, so no other application moves them again. Another
   application's cut, once pasted, is left where it is: its files have
   gone from where it names them, and pasting it again says so. On
   Windows that application is told, and forgets it (decision 8).
6. **Skwir's terminal types files pasted quoted**, as files dropped on
   it: their text, a path a line, would run line by line in a shell that
   takes no bracketed paste.
7. **Each system its own way** (amended 2026-12-11; until then macOS
   and Windows kept Skwir's own clipboard apart from the system's).
   Windows: Explorer's `CF_HDROP`, "Preferred DropEffect" a move for a
   cut, and the paths as text, read on a worker, each name once, a cut
   where the drop effect says a move (gpui patch 0099); the files are
   Skwir's while the window it put them there for owns the clipboard.
   macOS: Finder's items, a
   `public.file-url` each, the first with the paths as text (0100). A Mac's
   pasteboard says no cut (Finder moves what it copied as it pastes,
   Option held): a cut in Skwir is pasted as a move by Skwir alone, while
   the pasteboard holds what it put there, and Finder copies it. A Mac
   tells no change of its pasteboard, so Skwir looks at it as it comes to
   the front, writes or reads it. A Mac reads it on the window's thread,
   where gpui reads text: AppKit does not say a pasteboard may be read
   elsewhere, and Finder writes its URLs whole. What they name is found
   on a worker. Finder's references (`file:///.file/id=<volume>.<file>`)
   are handed to Skwir as they are (gpui patch 0103) and followed to
   their files by Skwir, on a worker of its own in the lane of the volume
   the first names (a remote's, by its device; else the shared one),
   cancelled with the paste; one that leads nowhere (a file since
   deleted) is said gone (amended 2026-12-12, twice: gpui followed them
   on the system's pool, neither cancelled nor in a remote's lane).
8. **On Windows a cut pasted ends both ways** (amended 2026-12-12), as
   Microsoft's delete-on-paste has it ("Handling Delete-on-Paste
   Operations", the Shell's clipboard formats), and Explorer does:
   - Skwir's files are a data object of its own on the clipboard
     (`OleSetClipboard`), each format given as it is asked, and Skwir's
     while the clipboard holds that object (`OleIsCurrentClipboard`).
   - The application that pastes Skwir's cut says "Paste Succeeded" with a
     move on that object: the cut is over, the clipboard is emptied of it
     and its entries are no longer dimmed. Where it also says it copied
     the files for Skwir to delete ("Performed DropEffect" a move: an
     unoptimized move, where the source deletes), Skwir deletes nothing
     on another's word: the files stay, and the cut is over.
   - Skwir pasting another application's cut tells it, once the plan that
     moves the files applied whole, on the clipboard's object
     (`OleGetClipboard`), while it holds those files still, cut:
     "Performed DropEffect" none (Skwir moved them: nothing is left to
     delete), "Logical Performed DropEffect" a move, then "Paste
     Succeeded" a move. A plan cancelled or stopped by an error tells
     nothing; one that skipped names taken tells it all the same.
   - As Skwir ends, the files it put there stay, as data of their own
     (`OleFlushClipboard`), as Explorer's do.
   Wine answers all but telling another application (its clipboard
   object takes nothing said to it); the full workflow's Windows job
   runs gpui's clipboard tests on a real Windows, where a thread of the
   test tells the platform's. Explorer's side is read from Microsoft's
   documentation, not tried.

9. **A Mac's file URLs are promised** (amended 2026-12-13). A copy puts
   an item for each file on the pasteboard, as before, but each says it
   holds a `public.file-url` that a data provider gives as a reader asks
   (gpui patch 0105), on the window's thread, where AppKit asks; the
   first holds the paths as text at once. Skwir keeps what it copied
   (the paths, the text, whether it was cut) while the pasteboard's
   change count says it holds them, and its own paste, of files or of
   text, takes them from there without asking the pasteboard, which
   would ask the provider for each. Measured on GitHub's Mac runner
   (2026-12-13, 100,000 files): a copy made every URL and item and put
   them there in 6.0 s on the window's thread, most of it the
   pasteboard taking the items (4.99 s); promised, 1.8 s; Skwir's paste
   read them back in 1.5 s, now none.

## Consequences

- gpui (patch 0024) offers files with a cut flag beside a text, reads
  another application's files off the main thread, empties the clipboard
  of the files it put there, says when they are no longer there, and
  tells the application whose cut was moved, where the system has a way
  (Windows'). On
  Wayland a set selection takes the latest input's serial (a Copy from the
  menu used the last key press's, which a compositor may refuse once
  another client set the selection since).
- A clipboard manager that takes the clipboard over with every type
  (wl-clip-persist) re-offers Skwir's own `pid/` type on Wayland, so
  Skwir's files stay its own (read from its documentation, not tried); one
  that keeps text alone takes their place, and Skwir forgets them. When
  Skwir quits, what it put there goes unless a manager kept it; Skwir's
  own clipboard went with it already.
- Copying text anywhere forgets a cut in Skwir: what files managers do,
  and what the system's clipboard holds.
- A Skwir cut is a move wherever it is pasted: GTK's file managers read
  GNOME's `cut`, Dolphin KDE's flag. Between Thunar and Dolphin the
  families still do not meet; Skwir pastes both.
- Images and text pasted as new files (Nautilus, Dolphin) are another
  decision, for later.
- Dimming another application's cut, as Nautilus does, needs the
  clipboard read on each change, which X11 tells only through XFixes: not
  done.
- A Mac's copy still makes an item a file on the window's thread (1.8 s
  for 100,000): AppKit has no other way to put many files on the
  pasteboard (`NSFilenamesPboardType`, one list, is deprecated since
  macOS 10.14 for an item each), and an item must exist to be promised.
  What a promise moves is paid when another application pastes: the
  provider gives each URL on Skwir's window thread as that application
  reads, the window waiting meanwhile, and AppKit asks for every URL not
  yet given as Skwir quits normally, so that the pasteboard outlives it.
  The full workflow's Mac job says how long another process takes to
  paste 100,000, made at once and promised (gpui's `promised_paste`,
  whose main thread serves the promises as an application's does);
  read in the same process, a promise is given from a background
  thread, a tenth of a second each. Finder pasting promised URLs is
  untried (no Finder on a runner), its reading as documented. A copy of a few files is as before.
