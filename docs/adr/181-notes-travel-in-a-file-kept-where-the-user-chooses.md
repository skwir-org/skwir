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
   other line is one file, `{"path":"Trips/alps.jpg","tags":["alps"],
   "rating":8,"comment":"…"}`, its path relative to the folder with `/`
   between names, in NFC (a Mac's names are NFD), lines sorted by path:
   two machines that changed different files make a change git merges
   by itself. A file with no notes has no line. A field Skwir does not
   know is kept as read; a later version's file is read, never written.
   A tag's color, pin and label are the user's settings, not a file's
   notes: they do not travel. This amends ADR-027's "No format of our
   own": no other application reads a folder's notes as one file of
   relative paths, and XMP's per-file packets are what point 1 gives.
4. **A sync merges three ways**, a file at a time: what the folder's
   files hold here (read from every store the policy reads, as a listing
   reads them), what the notes file holds, and what both held at this
   machine's last sync (the **base**, kept in Skwir's cache by the
   notes file and folder). A tag added or removed on one side since the
   base is added or removed (case aside, this machine's spelling kept);
   a rating or a comment changed on one side takes that side's; changed
   on both to different values, this machine's wins, and the review says
   which files it decided so. With no base (a first sync, the cache
   deleted), tags are the union, and a rating or a comment that differs
   is this machine's: as ADR-027 says of stores, nothing is dropped, and
   at worst a tag removed elsewhere comes back once.
5. **A sync is a plan, reviewed** (`notes-sync.sync`): one `set_notes`
   step for each file here whose notes change, written to every store
   the policy writes (ADR-027), then one step writing the notes file,
   which Undo puts back as it was (refused if it changed since). The
   window proposes it once the walk ends (it may change many files,
   from another machine); an agent or a script is answered the plan.
   The base moves when the notes file is written, for each file whose
   notes here are then the merged ones: a file whose step failed or was
   left out is merged again at the next sync, and nothing it changed
   elsewhere is taken for a change made here.
6. **Asked, never on a pace.** A sync runs when asked: Sync Now on the
   folder's record in Settings, the palette, an agent. Skwir runs no
   daemon (ADR-000, 3) and nothing syncs while it is closed. Following
   the notes file and the folder to sync by themselves is left for later.
7. **What is not here is left as it is.** A line whose file is not below
   the folder here (not arrived yet, or removed) stays in the notes file
   as read; a sync never removes a line. A file renamed here is a new
   line, its old one left: what moved is not known across machines (a
   content fingerprint would read every file).
8. **The walk** is a search's (never through a link, never into a
   private folder or one the exclusions keep from searches, a package a
   file, ADR-125, ADR-158), hidden files included as the tag places
   count them, in the folder's lane where a remote holds it (ADR-077).
   A name that is not UTF-8 has no line; the review says how many.

## Consequences

- The `notes-sync` plugin (group Tags and notes) depends only on the
  core and the platform; with no folder named it reads nothing.
- Two machines syncing one notes file at once through a tool that keeps
  both versions (Syncthing's conflict copies) leave the second for the
  user: Skwir reads the file named, never its copies.
- The base costs the cache a line per file with notes for each folder
  synced; deleting the cache brings back, once, a tag removed on
  another machine since.
- A notes file on an encrypted drive is the user's file there; the base
  is sealed with the cache's (ADR-172) when its folder is on one.
