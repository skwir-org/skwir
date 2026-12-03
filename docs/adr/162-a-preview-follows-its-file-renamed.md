# ADR-162: A preview follows its file renamed

Status: accepted 2026-12-03, on the user's ask (renaming a file read its
preview again, though nothing of it changed). Built on Linux and checked
there in a window on Xvfb; not compiled for Windows and macOS yet (no
code of one system). Amends ADR-101 (what is held
names the file as it was read, and knows where it is now) and ADR-136
(the panel's file playing is one case of this). Amended 2026-12-04 on
the user's answer: a document session's version is its size and time
modified alone (4), which also ends the refusal of a page after a tag
or a mode changed.

## Context

- **The panel's key held the entry and its path** (`PreviewKey`: pane,
  entry, path, what is read, providers). An entry is its file under one
  name (ADR-049: `EntryId::in_folder` hashes the folder and the name), so
  a rename changes both: F2, Bulk Rename, an Undo or Redo of one,
  another program's rename (`ListingEvent::Renamed`), the folder shown
  moving (every entry in it renamed), a move shown in a tree. Each was
  another preview: the file read again, "Loading…", the page, the place
  in a text, the zoom, the folds and the find lost. Only a file playing
  was kept (ADR-136, `renamed_playing`).
- **What reads the file after it is shown keeps its path.** What is held
  (ADR-101) opens it again past what it holds (a text past 16 MiB, a
  remote's blocks, a reader kept for a map's tiles). A document's engine
  stats it before each page (its version: size, time modified, change
  time) and starts again by its path after a plan took it (Windows) or
  it hung. An archive's helper (a comic, an archive's members) the same;
  `SQLite` over a map's tiles reopens by its path. A key moved alone would
  have shown the next page as an error.
- **A rename changes the change time** (ext4, btrfs, tmpfs all set it on
  the inode renamed): the document engine's check took it for a rewrite.
  So did a tag written as an attribute or a mode changed, which change
  no byte and which the panel never takes for a rewrite (its `Version`
  and what is held compare size and time modified): the next page was
  refused, "document changed; reopen the preview", though nothing was
  reopened (found 2026-12-03, a probe on the stand-in engine).
- **Reading again in place** (as a file rewritten is,
  `Shell::preview_changed`) keeps the place, but reads the file again (a
  download on a mount that keeps nothing, ADR-101), runs LibreOffice or a
  model's reader again, and the reader drops its pages, its find and its
  selection while its engine starts again (`reader_reopen`).

## Decision

1. **A preview is of a file, not of a name.** The entry shown, renamed or
   moved, is the same preview when it is the same file of the same pane,
   read through the same file (a link's target) by the same providers
   (`PreviewKey::moved_to`), its preview shown (not still asked of the
   name it had), and its new name decides what the old one did: its type
   by name (`mime::of_entry`) and what its text is colored as (its
   extension, else its whole name, as `highlight::language_of` takes it;
   a folder colored as nothing): `Named`. The panel follows it
   (`Shell::follow_moved`): nothing is read again and the reader stays
   where it was. A rename that changes the type or the colors is another
   preview, read again as before; so is the file standing for a folder,
   found by its path in it. A file playing plays on whatever its new
   name (ADR-136).
2. **Where the file is now is one value, shared**
   (`skwir_core::fs::Whereabouts`): what is held (`Held::whereabouts`),
   every helper made from it (`Held::whereabouts_for_program`: a
   document's engine, an archive's helper, a map's `SQLite`), and what
   says it keeps the file open (`kept_open`, so a plan taking the new name
   lets go of it first). The panel moves it once (`HeldSlot::moved_to`,
   which also keeps the providers' answers); each opens and stats the
   file there from then on. A copy written for a program (a remote's
   file held whole) stays where it is; a plain path given to a helper
   (`From<PathBuf>`) is a file of its own nobody moves.
3. **`Held::path` names the file as it was read.** Its type, its
   language, the folder its relative links resolve from in what is
   already shown. Nothing opens or stats it: where it is now is
   `whereabouts` (the default field reader, the index's checksum, the
   Office conversion's fingerprint moved to it).
4. **A document session's version is its size and time modified**
   (`document::session_version`), as what is held takes it (ADR-101), never
   its change time: a move, a tag written as an attribute or a mode
   changed is the same version, rewritten (at its new name or not) another,
   refused as before. A rewrite that sets its time modified back to what
   it was at the same size goes unseen, as it does by the panel and by
   what is held. A preview's cache keeps what it made of a file by its
   change time still (`file_version`): there a change of it only makes
   again. (Built first, the same day, as the change time taken when a
   move came with it; amended to this on 2026-12-04.)
5. **What the panel kept by entry follows it**: the walk (no step), the
   wish to play it, its other ways of looking (answered by the ask's
   serial, so an ask begun before the move lands), the count of it, a
   picture's sharper part. What waits on the file shown (a slideshow)
   compares the file (`PreviewState::shown`), never the entry id.

## Consequences

- A rename of the file shown, by any of the ways above, leaves its
  preview as it was, with no read; Properties is collected again for the
  new entry (its fields read by its new path).
- A preview still on its way when its file is renamed is asked again at
  the new name, as before; so is the stand-in of a folder renamed.
- A tag or a mode changed on a document shown leaves its engine reading
  it: its next page is drawn.
- Not done: not compiled for Windows and macOS yet. On Windows a plan
  renaming the file takes it from a document's engine first (ADR-136),
  whose next request starts it again where the panel moved it: a page
  asked between the plan's end and the panel following the rename fails
  once.
