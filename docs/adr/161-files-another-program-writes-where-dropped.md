# ADR-161: Files another program writes where they are dropped

Status: accepted 2026-12-03, on the user's choice for skwir-org/skwir#28
(files dragged from KDE's Ark are refused): every system's way, not
Ark's alone. Built on Linux and checked there in windows: Ark on Wayland
(headless sway) and on X11, X11's direct save from Engrampa (Xvfb).
Windows: its writing tested under Wine against a source of the tests',
its drop target compiled only (Wine draws no gpui window). macOS:
compiled and linted only (7). Amended 2026-12-04, after the review
before 0.9.0: three known deviations, left for a machine of each system
(8).

## Context

- **Some drags carry no files.** What an archive manager drags out of an
  archive, an attachment dragged out of a mail program, a picture out of
  a browser exist nowhere yet: the source offers to write them where they
  are dropped, once the target says where.
  - **KDE's Ark** offers only where it answers on the session bus
    (`application/x-kde-ark-dndextract-service` and `-path`); the target
    asks it to extract what is selected in it into a folder
    (`org.kde.ark.DndExtract.extractSelectedFilesTo`), as Dolphin does.
    Ark extracts in its own time, with its own progress and questions,
    and says nothing over the bus once done. On Wayland and X11 alike.
  - **X11's direct save (XDS)**: the source names a file on its window
    (`XdndDirectSave0`); the target writes back the URI to save at, asks
    the source to save, and the source answers `S`, `F` or `E` (Thunar's
    side is the reference read: the specification's page refuses robots).
    Engrampa, file-roller's kin, browsers. X11 only.
  - **macOS file promises** (`NSFilePromiseReceiver`): Mail's attachments,
    Photos, archive managers.
  - **Windows' virtual files** (`FileGroupDescriptorW` and
    `FileContents`): Outlook's attachments, Explorer's zip folders.
- **gpui took a drag only for the files it names** (`text/uri-list`,
  `CF_HDROP`, `NSFilenamesPboardType`) and refused every other.
- **A user's single action is a plan Skwir applies and can undo**
  (`docs/invariants/commands.md`): Skwir writes it, so it can take it
  back.

## Decision

1. **gpui has a drag of promised files** (patch 0093, `PromisedFiles`,
   `FileDropEvent::PromiseEntered`): taken as `ExternalPaths` are, by
   `on_drop`, and asked for by the drop's handler while the drop is
   dispatched, never later (the source lets go of them once it ends).
   Who writes them (`PromiseKeeper`): **Ark**, its bus name and object,
   for the application to ask; or **the platform** (`PlatformPromise::
   write_into`, a folder and the application's rule for a name taken),
   which keeps its protocol and says what it wrote and, each apart, what
   failed (`PromiseWritten`): some files of many may fail. A drag naming
   files is taken as files where it also promises some.
2. **Each platform keeps its protocol**: Wayland and X11 read Ark's two
   types (patch 0094); X11 answers a direct save, finishing the drop only
   once the source said whether it saved, five minutes at most: a source
   may ask its own question first (Engrampa, about a name taken); macOS
   and Windows, see 7.
3. **Ark is asked by Skwir** (`skwir_platform::ark::extract_into`, Linux),
   on a worker, on a bus connection of its own with a call timeout: an
   Ark that hangs never holds the shared one. Its bus name and object
   path are checked as such; a folder whose path is no UTF-8 cannot be
   named to it, and is said so.
4. **They go where files from other programs go** (`dnd::droppable_dir`
   and the panes' backgrounds): a folder's row, the background beside a
   pane's rows (the folder it shows), the sidebar's folders, a tab, a
   folder of the address, the columns, each marked under the pointer. A search, the
   Trash, a tag's place, the terminal panel and a dialog's window take
   none: they exist nowhere until written in a folder.
5. **No name is overwritten by Skwir's choice.** Where the target places
   the files (a virtual file's name, a direct save's, a Mac's promise,
   received in a folder of the volume's own and moved into place without
   replacing anything), a name taken goes beside it as what is made there
   (`name (2).ext`, `op::clash::kept_name`). Where the source places
   them itself (Ark; Engrampa's direct save, which takes the folder of
   the URI and writes its entries by their own names), it asks its own
   question.
6. **It is no plan of Skwir's**, and Undo has nothing to take back:
   another program writes the files, as when one saves into the folder.
   What the platform says it wrote is selected once listed, where the
   pane still shows the folder; what Ark extracts arrives in its own
   time, unselected. A failure is said, the platform's words in Skwir's
   sentence ("What was dropped was not written into …").
7. **macOS and Windows** (patches 0095, 0096).
   - **macOS**: the window takes `NSFilePromiseReceiver`'s types beside
     the paths'; a drag with no paths and promises enters as promised
     files, the drop answered YES only where its handler asked for them.
     They are received, on an operation queue of their own, into a
     folder of the destination's volume (`NSItemReplacementDirectory`),
     then each moved into place at the name Skwir chooses, never
     replacing (`renamex_np`, `RENAME_EXCL`). Compiled and linted for
     Apple silicon; nothing of it has run.
   - **Windows**: a drag offering `FileGroupDescriptorW` and
     `FileContents` with no `CF_HDROP` enters as promised files, their
     names read from the descriptors. At the drop the data object is
     taken to a thread of its own (an agile reference; the source's
     asynchronous mode, `IDataObjectAsyncCapability`, used where it has
     one), which writes each item: folders made, contents read as a
     stream, a memory block or a compound file, in chunks, a file that
     fails midway removed, write times kept. A descriptor's name is
     untrusted: an absolute name, a drive, a share, `..`, a device's
     name, a stream, what Windows forbids in a name is refused and never
     asked for, so nothing lands outside the folder. Tested under Wine
     with a source of the tests', in-process and through a proxy; the
     drop target itself compiled only. Not read: the ANSI descriptor, a
     file given as a temporary file (`TYMED_FILE`).

8. **Known deviations** (amended 2026-12-04, the review before 0.9.0;
   neither changed blind, without a Mac or Windows to try them on):
   - **A Mac's folder to receive in is made on the main thread.**
     `MacFilePromise::write_into` runs in the drop's handler, and asks
     `NSFileManager` for a folder of items being replaced on the
     destination's volume (`received_in_beside`), which makes it there:
     a slow destination (a server's share, a disk waking) holds the
     window while it is made. AppKit must be given the folder while the
     drop is dispatched. Ways out: receive in the user's temporary folder,
     always local, and move each file into place on the background
     executor (a copy across volumes, then the exclusive rename); or make
     the folder ahead, as the drag enters, off the main thread.
   - **No deadline on Windows' and a Mac's promised files.** X11 gives a
     direct save five minutes; the thread writing Windows' virtual files
     calls the source (`GetData`, a stream read to its end) with no time
     limit and nothing that cancels it, and a Mac's drop waits until AppKit
     lets go of the reader. A source that hangs keeps the thread, or the
     task and its folder, for good; one that streams without end fills the
     disk. Ways out: a deadline and a cancel token as X11's
     (`CoCancelCall` from a timer, the thread made cancellable with
     `CoEnableCallCancellation`, a bound on the bytes a descriptor's size
     announces), and a timer racing the Mac's answers.
   - **A folder that goes beside a name taken is named as a file is**
     (`Project (2).v2`, where a copy's would be `Project.v2 (2)`):
     `gpui::NameFor` is given a name alone, never whether it names a
     folder, so `dnd::free_path` asks `op::clash::kept_name` for a file.
     Way out: `NameFor` told whether it is a folder (patches 0093 to 0096:
     Windows' descriptor and a Mac's file received know it).

## Consequences

- A drag from Ark refused before now extracts where it is dropped, on
  Wayland and X11, as in Dolphin.
- A direct save's source may write under names of its own (Engrampa
  suggests `xds.txt` and writes its entries' names): nothing is selected
  then, and the reveal asked for goes after its wait.
- The drop of a direct save stays open on X11 until its source answers:
  a second drop meanwhile gives the first up.

## Rejected

- **Ark's files extracted into a hidden folder, then moved in by a plan
  of Skwir's** (Undo, Skwir's question for a name taken): Ark says
  nothing once done, so the plan would start on a guess.
- **Reading Ark's archive ourselves** from its window's title or the
  drag: the drag names no archive, and what Ark shows (a folder inside,
  what is selected) is Ark's.
- **A direct save's `F` answered by writing what the source then sends**
  (`application/octet-stream`): Thunar does not either; the failure is
  said.
- **Ark's protocol in gpui**: gpui speaks no D-Bus of its own for a
  program's request; Skwir's bus rules (one shared connection, a
  connection of its own with a timeout for a program that may hang)
  are Skwir's.
