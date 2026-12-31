# ADR-062: Files on the system clipboard

Status: accepted, 2026-10-16. Built on Linux (X11 and Wayland). Amended
2026-12-11: macOS and Windows have their part (decision 7). Amended
2026-12-12: on Windows a cut pasted ends both ways (decision 8).
Amended 2026-12-13: Skwir pastes its own copy on a Mac from what it
copied; a Mac's file URLs are made at once, promised ones tried and
dropped (decision 9). Amended 2026-12-14: a cut of Skwir's that another
application pastes by copying it, asking for the originals to go, is a
move Skwir ends, removing only what the cut held as it was made, asked
by the system alone (decision 8); another application's cut Skwir
pasted is emptied from the clipboard (decision 5); a Mac's files have
no Cut, and Move Item Here moves what was copied, as in Finder, the
pasteboard written again where Skwir's copy went (decision 7).
Amended 2026-12-30: a picture or a text on the clipboard is pasted as a
new file (decision 10); 2026-12-31, after a review: a read that fails is
said apart from none, and the folder is the key's.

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
5. **A cut pasted is over, whoever cut it and whoever pasted it**
   (amended 2026-12-14, the user's call). Until then, another
   application's cut that Skwir pasted stayed on the clipboard, and
   pasting it again said its files were gone.
   - Pasting Skwir's own cut empties the system clipboard once every cut
     entry has moved, so no other application moves them again.
   - Pasting another application's cut empties it too, once the plan that
     moved the files applied whole, as long as the clipboard holds those
     files still, cut, and nothing else (GNOME's list or KDE's flag on
     Linux, Explorer's on Windows; gpui patch 0107). On Windows that
     application is told first, and forgets it (decision 8).
   - What was copied meanwhile stays:
     - on X11 the emptying is dated with the time the owner says it took
       the clipboard (`TIMESTAMP`), which the server ignores once anyone
       took it since. An owner that says no time keeps its cut;
     - on Wayland it waits for the offer read to be the clipboard's
       still, and for a window of Skwir's with the keyboard's focus, as a
       selection is set: where none had it when the files moved (the
       user went elsewhere), at the next focus, the clipboard read again
       as the compositor offers it then (amended 2026-12-14, after
       review: until then the cut stayed). The offer is told by its
       files, cut: a new cut of the same files made elsewhere meanwhile
       is emptied too, which loses nothing (they are where they were,
       and cut again they are moved again). Wayland says nothing that
       tells the two apart, and no timer stands in for it;
     - on Windows the clipboard is held through the look and the
       emptying.
   - A Mac's pasteboard says no cut: nothing there.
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
   pasteboard says no cut: Finder moves what was copied as it pastes,
   Option held. So on a Mac files have no Cut, as in Finder (amended
   2026-12-14, the user's call: one meaning on a Mac, whichever
   application pastes). Copy, then Move Item Here (Option+Cmd+V, beside
   Paste in the context menu and the menu bar, an item of its own there:
   gpui shows no item that Option changes) moves what was copied, in
   Skwir or in Finder alike, both ways: Finder's copy moved by Skwir
   (`clipboard_paste` with `move`), Skwir's moved by Finder, which needs
   nothing of Skwir. Paste (Cmd+V) copies, whoever pastes. Until then a
   cut in Skwir was a move when Skwir pasted it and a copy when Finder
   did. Skwir's own copy moved stays a copy, following the files where
   they went, and so does the pasteboard (amended 2026-12-14, after
   review: until then it named where they were, so Finder's Paste failed
   where its own copy, references that follow their files, would not):
   once a plan of the window moved or renamed them, applied whole, Skwir
   writes them there again where they went, while the pasteboard holds
   what Skwir wrote. A plan stopped part way leaves it. A Mac tells no
   change of its pasteboard, so Skwir looks at it as it comes to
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
     and its entries are no longer dimmed.
   - Where it also says it copied the files for Skwir to delete
     ("Performed DropEffect" a move: an unoptimized move, where the
     source deletes; a zip folder's, a phone's), Skwir ends the move
     (amended 2026-12-14, the user's call): it removes the originals for
     good, at once, with no review and no trash. Until then Skwir deleted
     nothing "on another's word". The user, who had asked for a move,
     was left with two copies and believed the files moved.
   - The user's reason: a cut pasted is a move, wherever it is pasted.
     On Linux the application that pastes (Nautilus, Dolphin) makes the
     whole move itself; Windows only splits it in two, the second half
     the source's. Trashing the originals after a copy would give the
     move another meaning. A Mac's pasteboard says no cut: Finder copies
     Skwir's (decision 7).
   - A move removes only what it took, and only the paste elsewhere ends
     it (amended 2026-12-14, after review).
   - Guards:
     - only Skwir's own cut, while the clipboard holds Skwir's object,
       and once. gpui hands the files with the paste
       (`on_clipboard_files_to_remove`), before they are said gone;
     - only files that are still the ones cut: the identity they had when
       cut, at the same path. One replaced since stays, left out and said;
     - only what the cut held as it was made, as it was then (amended
       2026-12-14, after a second review: until then a time of the cut,
       this machine's, was compared with the files' times, so a file
       moved in keeping times from before it, on a volume that keeps no
       change time, FAT's or exFAT's, or one saved on a server whose
       clock is behind, or after this machine's clock stepped back, was
       deleted, never copied). As the cut is made, `ops-basic` reads
       what it holds on a worker in its lane, cancelled with the cut:
       each entry, at every depth, by its path below the entry cut, its
       identity, its kind and, but for a folder, its size and times
       modified, changed and made (`CutHeld`, a 64-bit key an entry,
       sorted: 800 kB for 100,000, let go with the cut). The end removes
       only an entry held as it is now. Anything else stays: made or
       moved in since, another file under its name, written, any time
       set or changed, unread. No time is compared with a clock. A file
       cut that is not held as it is now is left out and said. In a
       folder cut, what is not held stays, a folder not held is never
       entered, and each folder holding what stays stays; a folder held
       is entered whatever its times (they move as its names come and
       go), the folder cut too. The rest goes, and the step says how many
       items stayed. A browser saving into a folder cut while it is
       copied loses nothing. Pasted before the reading ended, the end
       removes nothing and says so: the originals stay. What arrives in
       a folder in the moment between the cut and the reading listing
       that folder is read as held: the reading starts with the cut, the
       other application's copy only with its paste;
     - nothing where the application says it moved the files itself;
     - only the system asks it: the command exists on Windows alone and
       no agent or script runs it (`never_from_elsewhere`).
   - Skwir cannot undo it, as it cannot undo a move Nautilus or Dolphin
     made: it never learns where the copies went. Activity says it as the
     move's end ("Moved 3 items to where they were pasted"), with no
     Undo; with no window up, the desktop's notice says it. A file
     that cannot be removed (one in use) is said, and Retry goes on.
   - Built as:
     - core's step `EndMove`, which removes its file alone: what is
       beside the file stays, as another application's move leaves it.
       In a folder it removes what one walk listed of it, but for what
       the cut did not hold as it is now (`below::Tree::walk_held`). It
       carries what the cut held in memory alone: a step read back from
       elsewhere has none and removes nothing;
     - a plan from `ops-basic`'s `clipboard_cut_pasted`, registered on
       Windows alone, which changes nothing until it applies. It is
       declared `never_from_elsewhere`: no tool lists it, and an agent's
       call or a script's is refused where it is dispatched. Until then
       an agent could ask a plan ending a move nothing pasted, which,
       approved, deleted for good;
     - the program applies that plan as the user's own action going on
       (ADR-080, 9), and forgets the cut. It hears the clipboard once,
       whatever window is up, and with none (ADR-115). Until then each
       window heard it, and with no window up the originals stayed and
       nothing was said.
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

9. **A Mac's own copy pasted from what was copied; URLs made at once**
   (amended 2026-12-13). Skwir keeps what it copied (the paths, the
   text, whether it was cut) while the pasteboard's change count says it
   holds them, and its own paste, of files or of text, takes them from
   there, reading no URL back (gpui patch 0105). A copy makes every
   file's URL and item at once, as Finder does. Promising each URL
   instead, a data provider giving it as a reader asks, was built and
   measured on GitHub's Mac runner (2026-12-13, 100,000 files): the copy
   took 1.7 s rather than 5.1 s, but another process's paste did not end
   within 300 s, where made at once it read them in 10 s; the window
   would have answered for each meanwhile. The user chose to make them
   at once. Skwir's own paste read them back in 1.4 s, now none. Measured
   after (run 49129561503): a promise is answered, but costs another
   application's paste about half a millisecond a file (100 in 54 ms,
   1,000 in 0.53 s), paid on Skwir's window thread; every path in one
   item, as the deprecated `NSFilenamesPboardType` holds them, took
   longer than an item a file (7.9 s written, 20.6 s pasted, against
   7.3 s and 12.1 s), and promised whole it gave a reader of URLs none.
   An item a file made at once stays.
10. **A picture or a text is pasted as a new file** (amended
   2026-12-30), as in Nautilus and Dolphin, by the same Paste: its key
   and its menu item, with nothing asked.
   - **Files first.** Only where the clipboard names no file at all is
     its content read; a list of files that are all gone still says so,
     and one offered but not read (its owner slow to give it, another
     program holding the clipboard) says it could not be read, never
     taken for no files: their paths' text is never made a file (gpui
     0126, `ClipboardFiles::unread`). A text or a picture not read in
     time is said so too, not "nothing to paste".
     Then text before a picture: a spreadsheet's cells, a formula and a
     document's lines come as both, and what was copied is the text. A
     picture copied in a browser or by a screenshot tool comes as a
     picture alone, or beside its HTML, which is not read. An empty text
     counts for none, and the picture is not asked for once a text is
     chosen: asking it each time makes its owner draw it (amended
     2026-12-31). A text is written with the line ends it was copied
     with. A Mac's Move Item Here has nothing to move there, and says
     there is nothing to paste.
   - **Where its key found the folder.** The folder a paste makes its
     file in, or puts its files in, is the one its key found (the
     Folders pane's under the cursor), whatever the cursor did while the
     clipboard was read (`Asked`, carried through
     `run_with_clipboard`).
   - **Named by what it is and when**: `Pasted image 2026-12-30 at
     09.05.07.png`, `Pasted text 2026-12-30 at 09.05.07.txt`, in the
     user's time zone. The day sorts as it is written, and the time has
     dots, since Windows takes no colon in a name. A picture keeps the
     type it was offered in and that type's extension; nothing is
     converted. A name taken gets ` (2)`, as a copy kept beside does. In
     English whatever the language, as the names a copy makes. Naming a
     text by its first words was left out: what was copied may be a
     password, and a name shows in listings, the History and logs.
   - **A plan like any other** (`op::WriteNew`): written in a staging
     folder and placed whole, never over what is there, undone to the
     trash, or removed while it is as it was made where no trash is kept
     (`op::Unwrite`). It is written as a copy is: counted, cancelled
     between two chunks, written out with the plan onto a drive the user
     can unplug. The file made is selected.
   - **What it holds stays in memory.** The window reads the clipboard
     off its thread and hands what it read to `clipboard_paste_content`
     as a typed value, beside the arguments, which are logged. The step's
     data, its description and its debug form never hold it: a step read
     back from its data is refused. The History counts its bytes among
     those it holds. The command is `.never_from_elsewhere()`: an agent
     or a script never has the user's clipboard pasted, and makes a file
     with `new_file`.
   - **Where a folder is shown.** A tag, a search or the trash takes
     files alone, and says so.

## Consequences

- gpui (patch 0024) offers files with a cut flag beside a text, reads
  another application's files off the main thread, empties the clipboard
  of the files it put there, says when they are no longer there, and
  tells the application whose cut was moved, where the system has a way
  (Windows'), then empties the clipboard of that cut while it holds it
  still (0107, Linux and Windows). On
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
  families still do not meet; Skwir pastes both. On Windows, where the
  application that pastes it copies and leaves the source to delete,
  Skwir removes the originals for good (decision 8). Skwir cannot take
  that back; the copy where they were pasted is the user's.
- gpui reads the clipboard's text or picture off the main thread on
  Linux and Windows (patch 0126), text first on X11 too, where its
  synchronous read takes the picture first; a Mac's pasteboard is read
  on the main thread, as AppKit has it.
- A picture Windows holds as a bitmap alone is pasted as gpui gives it,
  a PNG or a BMP.
- Dimming another application's cut, as Nautilus does, needs the
  clipboard read on each change, which X11 tells only through XFixes: not
  done.
- A Mac's copy makes every file's URL and item on the window's thread,
  5 s for 100,000 on GitHub's runner, most of it the pasteboard taking
  them: AppKit has no other way to put many files there
  (`NSFilenamesPboardType`, one list, is deprecated since macOS 10.14
  for an item each), and promised URLs cost another application's paste
  more than a copy saves (decision 9). The full workflow's Mac job says
  how long a copy takes and another process's paste of it (gpui's
  `paste_from_another`, whose main thread runs AppKit's loop). Finder
  pasting is untried (no Finder on a runner).
