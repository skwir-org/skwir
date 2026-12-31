# ADR-181: Notes travel in a file kept where the user chooses

Status: accepted 2026-12-30, its author's (the user's word of 2026-12-28:
new ADRs accepted by their author, reviewed by the user after; the
choices are the user's of 2026-12-30, from issue 72 by HibernalGlow:
the sidecars made plain, and a notes file for a folder, both in 0.12.0;
Skwir speaks no WebDAV and no GitHub, and holds no token). Amended
2026-12-31, before any release had it (the user's choices of that day:
one shared folder, a file a machine, the latest change stands): points 2
to 5 and 7 are as amended. Amends ADR-027 ("No format of our own").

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
2. **The machines share one folder, and each writes a file of its own
   in it.** The **sync folder** (`notes-sync.place`) is one all the
   user's machines reach: a sync tool's, a server's mounted by the
   `remote` plugin (WebDAV through rclone or GVfs), a git work tree. For
   each folder synced (`notes-sync.folders`: a folder, and the name every
   machine gives it, its own unless written) each machine keeps one
   **notes file** there, `<name>.<machine>.jsonl`, which it alone writes,
   and reads the others'.
   - So two machines never write one file: Syncthing makes no conflict
     copy, a last write wins over nothing, git merges without a question.
   - A folder is paired by its name, whatever its path on each machine.
   - A machine is named once, by its host name and a random number
     (`notes-sync.machine`), so that two of one name are two.
   - Each file says all its machine knows, the others' lines included: the
     file of a machine gone for good may be deleted.
   - The first machine makes the sync folder, never the folders above it:
     a server not mounted would be made on this disk.
   Skwir reads and writes these files as any file; how they reach the
   other machines is the user's tool's. No request of Skwir's leaves the
   machine, and no credential is asked or kept.
3. **Its format** is Skwir's, open and small: UTF-8 JSON Lines. The
   first line says what it is, its version, whose it is; each other line
   is one file, its path relative to the folder with `/` between names, in
   NFC (a Mac's names are NFD), lines sorted by path.

   ```json
   {"skwir-notes":1,"folder":"Photos","machine":"desktop-1a2b3c4d"}
   {"path":"Trips/alps.jpg","tags":{"alps":1798700000000,"todo":-1798700500000},"rating":[8,1798700000000],"comment":["At dawn",1798700000000]}
   ```

   **Each note stands beside when it was last changed**, in milliseconds
   since 1970, and a removal is written as one: `todo` was removed (a
   negative time); a rating removed is `[null,1798700500000]`. So a line,
   a file or a whole notes file that says less than before (an older copy
   put back, a sync tool's file emptied) says nothing was removed. A file
   never noted has no line. Two lines of one file (git's union merge) are
   read as the later of each note. A field Skwir does not know is kept as
   read; a later version's file is refused, unread, and said, the other
   machines' read all the same. A line of a path longer than any system
   has is no file's. A tag's color, pin and label are the user's settings,
   not a file's notes: they go in a file of their own (7). This amends
   ADR-027's "No format of our own": no other application reads a
   folder's notes as one file of relative paths, and XMP's per-file
   packets are what point 1 gives.
4. **The latest change stands, on every machine alike.** What the machines
   say of a file is the later of each note over all their files; a sync
   merges it, a note at a time, with what the file holds here (read from
   every store the policy reads, as a listing reads them), against what
   this machine last knew (the **base**, kept in Skwir's cache).
   - **Not what the base says: changed here since.** When: as the file, or
     what holds its notes beside it, last changed, where that is after the
     last sync; now, where that says nothing. Never earlier than what this
     machine knew: a change made knowing another is later than it, however
     wrong a clock. Two changes of one instant are told apart by their
     value, alike everywhere.
   - **Of two changes the later stands**, whichever machine syncs first.
     The review says how many files' rating or comment was changed on two
     sides so.
   - **Lost is not removed.** Before a note missing here is told as
     removed: where it could not be read (an attribute refused, a sidecar
     half written), the file is left out, and said; where the file is
     another than the base saw under that name (downloaded again, saved
     anew: another inode, or born at another time), or its notes were then
     read from other stores, they are given back; else, telling it is a
     step of its own in the review, which may be left out.
   - **What the user's own edits did is known, not guessed**
     (`NoteStores::observe_edits`): each note an edit in Skwir, or its Undo,
     gave, changed or removed, and when, is kept in the plugin's cache by
     the file's path in its folder until a sync told it. It is told so, at
     that time, whatever became of the file since (saved anew, renamed).
     An edit says nothing of the notes it found missing already, and what
     a sync gives, or its Undo takes back, is no edit
     (`SetNotes::elsewhere`).
   - **Notes go with the file they are on.** A file the base knew under a
     name, found under another (a batch renamed, two files swapped, by
     Skwir or not), took its notes with it: they are its new name's, with the
     times they had, so that a rename makes nothing new: what was changed
     since, anywhere, is later. And a new file later under the old one is given none of them, nor asked
     about. A file given notes here under a name that is another file's
     elsewhere by now (several renamed in a row, the notes come before the
     files) leaves them, and takes what is said of its new name. Where
     a volume does not tell its files apart, only what Skwir renamed is
     known so. A file moved aside as an unknown one is written in its place
     (an editor's backup, a sync tool's old versions) leaves its notes to
     the new one too: they were lost, not moved.
   - **A copy come since says nothing new.** A file put in another's
     place, or come where the base knew none, with notes of its own (a
     backup put back, one downloaded again; not one born here before the
     last sync, which had none then) holds notes of no known time:
     what the machines said stands, once looked over, and only what none
     ever said of it is new. By itself, nothing is taken from either side:
     it waits. Not so of what Skwir changed there since.
   - **Half a star** given to a store of whole ones (an XMP sidecar) reads
     back rounded up: it is known for the half given. Not where a store
     read keeps halves too: a whole one there was given.
   - **Given is not changed here.** The lines a plan would give files here
     are kept beside the base (**offered**): where the plan stops, or its
     last step is left out, once it gave some, the next sync knows them for
     the other machines'. Each is kept until the base knows as much, so a
     plan applied after a later one was made is known too.
   - **A first sync** drops nothing: tags are the union, one removed
     elsewhere and held here given again, and where a rating or a comment
     differs the machines that met keep theirs, since when it was noted
     here is not known (a library copied today holds last year's ratings).
     With the cache deleted, this machine's own notes file says what it
     knew.
   - Tags are compared case aside, the notes files' spelling kept, so
     that machines spelling one differently agree.
5. **A sync is a plan, reviewed** (`notes-sync.sync`): one `set_notes`
   step for each file here whose notes change, setting those that change
   alone, written to every store the policy writes (ADR-027); one for each
   file whose notes went missing here, told as removed; then one step
   writing this machine's notes file. A link in that file's place is
   replaced, never followed: whoever writes in the sync folder could have
   it lead to any file of the user's. The
   window proposes it once the walk ends (it may change many files, from
   another machine); an agent or a script is answered the plan.
   - A file noted otherwise since the review, gone, or whose notes cannot
     be written is left out, said, and the rest goes on
     (`SetNotes::over`).
   - The base moves, as the notes file is written, for each note a file
     here then has as merged. It takes the later of each note, so the step
     conflicts with nothing: a plan applied late takes nothing back.
   - **It keeps nothing else waiting.** What it writes for itself (the
     base, this machine's files) is said to touch no other action's files:
     a sync runs beside a copy, and what the user did before it is undone
     as ever.
   - **Undo is of this machine.** The files' notes go back here, and stay
     so: what the others said is refused, not a change to tell them. What
     the plan removed elsewhere is given back there, as a change made
     now. Sync Now offers again what was refused.
6. **Asked, or by itself where the user says so** (amended 2026-12-31,
   the user's word). A sync runs when asked: Sync Now on the folder's
   record in Settings, the palette, an agent. **Sync automatically**
   (`notes-sync.automatic`, off) does it while Skwir is open and shows a
   window; Skwir runs no daemon (ADR-000, 3), and nothing syncs while it
   is closed.
   - **What Skwir changes** is told three seconds after the last plan that
     touched the folder, those files alone read.
   - **What the other machines say** is taken in as their files change: the
     sync folder is watched, a server's, which signals nothing, looked at
     each minute while someone looks at Skwir and each five otherwise. The
     files alone they say something new of are read, each named part by
     part through folders here: a notes file is no path to follow, `..`
     and links refused.
   - **What other programs change** is found as Skwir comes to the front,
     at most each ten minutes: the folder is walked, and the notes of the
     files whose change time moved read, or that of the file beside them
     holding their notes; those known to hold notes in a folder that
     changed (a sidecar deleted); those of a folder not listed before (one
     renamed). Where change times do not tell
     (`filesystem::change_times_tell`), every file is read, at most each
     hour. A folder on a server is not walked unasked.
   - **It is applied without a review**, the one background change that
     is: the user allowed it by the switch, and what it does is what the
     user did on another machine. **Two things wait** to be looked over, a
     question that stays offering it once: a folder's first sync, and
     notes gone here that Skwir did not remove, or an older copy's put
     back, never told elsewhere by themselves.
   - **Undo passes over it** (`Plan::by_itself`): Ctrl+Z is of what the
     user did last. The History lists each sync that changed a file here
     and takes it back; what was refused so is not given again by itself
     until either side says something new. Nothing is said as one ends.
   - **What a file could not be given** (in use, its disk full, noted as
     the sync ran) is no refusal: it is read and given again, five seconds later,
     then four times longer each time, an hour at most, and said after the
     third. A place notes are kept in that comes or goes as they are read
     (a plugin turned off) has them read again, not found gone.
   - The switch says when it last synced, with how many machines, what
     waits and what failed. One folder that cannot be synced, by its name
     or its server, holds no other back. Two Skwirs of one machine take
     turns, a folder at a time (a lock in the runtime folder).
7. **What was chosen for tags goes along** (`notes-sync.tags`, on;
   amended 2026-12-31): their colors, the pinned ones and their order, the
   categories holding one tag at a time, in one file a machine
   (`skwir-tags.<machine>.jsonl`), each choice with its time, merged as a
   note is. They are settings by core's names, read only where a plugin
   declares them. At a first sync what each machine pinned is all kept,
   and of two colors the one shared first. All of them gone at once is a
   settings file lost, no choice: they are given back. They go with the folders: none
   synced, neither are they. A label file (ADR-175) below the sync folder
   is on every machine's list, by its path in that folder; one kept
   elsewhere stays its machine's own. A category holding one tag asks the
   merge too: of two given apart, the latest stands.
8. **A command carries the sync folder where no tool follows it**
   (`notes-sync.command`, empty; amended 2026-12-31): git, rclone. Skwir
   speaks neither WebDAV nor any forge's API and holds no credential
   (ADR-077); the user writes one line, run by the system's shell in the
   sync folder before the other machines' files are read and after this
   one's is written, given up after two minutes. Nothing of Skwir's
   writes there while it runs. An Undo does not run it: what is undone is
   sent by the next sync. Nor does an agent's or a script's asking for a
   plan: it runs once the plan is accepted, and the plan says so. By
   itself, at most each
   two minutes to send, and each five to fetch, fifteen while nobody looks
   at Skwir. No agent sets it, nor the sync folder it runs in
   (`for_the_user_alone`); a plan's step says that it runs, never what.
   It is told which files are this machine's (`SKWIR_MACHINE`), to send
   those and fetch the others': plain WebDAV keeps no file times, and a
   tool comparing its server's clock with ours could put an older file
   back.
   Failing, it is said, and what is here is synced all the same.
9. **What is not here is left as it is.** A line whose file is not below
   the folder here (not arrived yet, or removed) stays in the notes files
   as read; a sync never removes a line. A file renamed here is a new
   line, its old one left: what moved is not known across machines (a
   content fingerprint would read every file). So files renamed on one
   machine alone, onto each other's names, are given each other's notes on
   the others: a file's path is what the machines share of it.
10. **The walk** is a search's (never through a link, never into a
   private folder or one the exclusions keep from searches, a package a
   file, ADR-125, ADR-158), hidden files included as the tag places
   count them. Asked in a window, it runs on a thread of its own;
   elsewhere, where the command was asked.
   A name that is not UTF-8 has no line; the review says how many.

## Consequences

- The `notes-sync` plugin (group Tags and notes) depends only on the
  core and the platform; with no folder named it reads nothing.
- Two machines syncing at once lose nothing: neither writes the other's
  file. A conflict copy made all the same (one machine's file restored on
  two disks) is read as another file of the folder's.
- The latest change is as good as the clocks: a rating changed on two
  machines apart, one's clock an hour wrong, may keep the older. What a
  machine knew of is never undone so.
- A note removed keeps a few bytes in the notes file for good: what says
  to the other machines that it was.
- The base costs the cache a line per file with notes for each folder
  synced; deleting the cache loses nothing its notes file says.
- A folder on an encrypted drive or in a vault is not synced: its notes
  file, kept elsewhere, would say its files' names and notes in the clear
  (ADR-172, 1). A notes file kept on such a drive is the user's file
  there.
- Two folders of the list under one name are refused: a path would be
  either's. So is a name some system can give no file.
- **Left:** two files swapped by hand on two machines, the notes of the
  first swap come before the second, end with each other's; a tag taken
  off one of a file's hard links in Skwir is asked about under the other;
  a note this machine cannot hold (a tag with a comma, in
  attributes alone; a store written but not read) is offered again at each
  sync; a sync's choices for tags are undone, and refused, as one; of a
  tag pinned on two machines in two spellings, one stands; the lines of
  files gone from every machine are never cleaned away. A disk not
  mounted, its empty mount point left, cannot be told from a folder
  emptied: nothing is told removed of files that are not here.
