# ADR-181: Notes travel in a file kept where the user chooses

Status: accepted 2026-12-30, its author's (the user's word of 2026-12-28:
new ADRs accepted by their author, reviewed by the user after; the
choices are the user's of 2026-12-30, from issue 72 by HibernalGlow:
the sidecars made plain, and a notes file for a folder, both in 0.12.0;
Skwir speaks no WebDAV and no GitHub, and holds no token). Amends
ADR-027 ("No format of our own").

## Context

- **Issue 72** asks for a file's tags, rating and comment to follow it
  from one machine to another, through WebDAV or a private GitHub
  repository: a file of notes kept there, merged three ways against what
  was last agreed, with a way to settle what both sides changed.
- **Notes stay where the desktop and other applications keep them**
  (ADR-027): attributes, which a copy to most clouds drops; XMP
  sidecars, which any tool copying a folder carries; a Mac's `._` files.
  An XMP sidecar is already written beside every file edited where the
  user says so (`notes.xmp.write`, Create).
- **Skwir speaks no file-system protocol and holds no credential**
  (ADR-077, ADR-081): a server's folder is a mount an installed tool
  makes, the `remote` plugin starting it (rclone and GVfs speak WebDAV).
  A new use of the network needs an ADR of its own (AGENTS.md).
- **Nothing of Skwir's is a database** (ADR-000, 3): the one cache may
  be deleted, losing nothing a recomputation does not give back.
- **A file's identity is the machine's** (ADR-049): another machine's
  copy of a file has another device and inode. What two machines share
  of a file is its path below the folder they both hold.

## Decision

1. **Two ways, the simpler first.** Where the files themselves travel
   (Syncthing, Nextcloud, Dropbox, a USB disk, rsync), their notes go
   with them in XMP sidecars: XMP sidecars › Write › Create writes one
   beside every file edited, read by darktable, digiKam and Lightroom
   too, and Make Notes Agree writes them for the files tagged before.
   Skwir adds nothing but its words and the guide's "Notes on several
   machines". Where the files travel without their sidecars, or not at
   all (a library copied once, a camera's cards on each machine), a
   folder's notes go in a **notes file**, below.
2. **A notes file is the notes of a folder's files, kept where the user
   chooses** (`notes-sync.folders`: records of a folder and a file):
   a synced folder, a server's folder mounted by the `remote` plugin
   (WebDAV through rclone or GVfs), a git work tree the user commits and
   pulls. Skwir reads and writes that file as any file; how it reaches
   other machines is the user's tool's. No request of Skwir's leaves the
   machine, and no credential is asked or kept.
3. **Its format** is Skwir's, open and small: UTF-8 JSON Lines. The
   first line says what it is and its version, `{"skwir-notes":1}`; each
   other line is one file, its path relative to the folder with `/`
   between names, in NFC (a Mac's names are NFD), lines sorted by path:
   two machines that changed different files make a change git merges.

   ```json
   {"path":"Trips/alps.jpg","tags":{"alps":1,"todo":-2},"rating":[8,3],"comment":["At dawn",1]}
   ```

   **Each note stands beside how many times it was changed**, and a
   removal is written as one: `todo` was given, then removed (its second
   change); a rating removed is `[null,4]`. So a line, a file or a whole
   notes file that says less than before (another machine's write over
   this one's, an older copy put back, a sync tool's file emptied) says
   nothing was removed. A file never noted has no line. Two lines of one
   file (git's union merge) are read as the later of each note. A field
   Skwir does not know is kept as read; a later version's file is
   refused, unread. A tag's color, pin and label are the user's settings,
   not a file's notes: they do not travel. This amends ADR-027's "No
   format of our own": no other application reads a folder's notes as one
   file of relative paths, and XMP's per-file packets are what point 1
   gives.
4. **A sync merges three ways**, a note at a time: what the folder's
   files hold here (read from every store the policy reads, as a listing
   reads them), what the notes file says, and what this machine last knew
   of both (the **base**, kept in Skwir's cache by the settings' record,
   the notes file and the folder).
   - **Not what the base says: changed here since**, and counted one
     change more than the base and the notes file knew. It stands. Where
     the notes file had changed that rating or comment too, to another
     value, the review says how many files were decided so.
   - **As the base says: the later of the base and the notes file.** A
     tag removed there is removed here because its removal is written
     there, never because it is absent. Changed as often on two machines
     that wrote over each other, neither is later: this machine's is
     kept, counted once more, and said as above.
   - **Lost is not removed.** Before a note missing here is told as
     removed: where it could not be read (an attribute refused, a sidecar
     half written), the file is left out, here and there, and said; where
     the file is another than the base saw under that name (downloaded
     again, saved anew: another inode, or born at another time), or its
     notes were then read from other stores, they are given back. So a
     note truly removed from a file saved anew since the last sync comes
     back once, in a step the review shows.
   - **Given is not changed here.** The lines a plan would give files here
     are kept beside the base (**offered**): where the plan stops, or its
     last step is left out, once it gave some, the next sync knows them for
     the other machine's. Each is kept until the base knows as much, so a
     plan applied after a later one was made is known too.
   - **With no base** (a first sync, the cache deleted), tags are the
     union, and a rating or a comment that differs is this machine's: as
     ADR-027 says of stores, nothing is dropped, and at worst a tag
     removed elsewhere comes back once.
   - Tags are compared case aside, the notes file's spelling kept, so
     that machines spelling one differently agree.
5. **A sync is a plan, reviewed** (`notes-sync.sync`): one `set_notes`
   step for each file here whose notes change, setting those that change
   alone, written to every store the policy writes (ADR-027), then one
   step writing the notes file (where it leads, for a link). The window
   proposes it once the walk ends (it may change many files, from another
   machine); an agent or a script is answered the plan.
   - A file noted otherwise since the review, gone, or whose notes cannot
     be written is left out, said, and the rest goes on
     (`SetNotes::over`).
   - A notes file changed since it was read is not written: sync again.
   - The base moves, as the notes file is written, for each note a file
     here then has as merged.
   - Undo puts the files' notes, the notes file (refused if it changed
     since) and the base back: the next sync finds what this one found.
6. **Asked, never on a pace.** A sync runs when asked: Sync Now on the
   folder's record in Settings, the palette, an agent. Skwir runs no
   daemon (ADR-000, 3) and nothing syncs while it is closed. Following
   the notes file and the folder to sync by themselves is left for later.
7. **What is not here is left as it is.** A line whose file is not below
   the folder here (not arrived yet, or removed) stays in the notes file
   as read (or as this machine last knew it, where the notes file says
   less); a sync never removes a line. A file renamed here is a new
   line, its old one left: what moved is not known across machines (a
   content fingerprint would read every file).
8. **The walk** is a search's (never through a link, never into a
   private folder or one the exclusions keep from searches, a package a
   file, ADR-125, ADR-158), hidden files included as the tag places
   count them. Asked in a window, it runs on a thread of its own;
   elsewhere, where the command was asked.
   A name that is not UTF-8 has no line; the review says how many.

## Consequences

- The `notes-sync` plugin (group Tags and notes) depends only on the
  core and the platform; with no folder named it reads nothing.
- Two machines syncing one notes file at once through a tool that keeps
  the last write lose no change made on one machine alone: the machine
  written over writes its changes again at its next sync. A rating or a
  comment changed on both before they met is the one changed the more
  often, and where it is not this machine's, unsaid. Through one that keeps both
  (Syncthing's conflict copies), Skwir reads the file named, never its
  copies, and the same holds.
- A note removed keeps a few bytes in the notes file for good: what says
  to the other machines that it was.
- The base costs the cache a line per file with notes for each folder
  synced; deleting the cache brings back, once, a tag removed on
  another machine since.
- A folder on an encrypted drive or in a vault is not synced: its notes
  file, kept elsewhere, would say its files' names and notes in the clear
  (ADR-172, 1). A notes file kept on such a drive is the user's file
  there.
- Two folders of the list naming one notes file are refused: a path
  would be either's.
- **Left:** a plan stopped once it gave some notes, then another sync, then
  the first plan undone: Undo's removal of them is taken for one made
  here. A note this machine cannot hold (a tag with a comma, in
  attributes alone; a store written but not read) is offered again at each
  sync; categories holding one tag at a time are not asked by the merge.
