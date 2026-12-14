# ADR-083: A copy onto a camera is written in place

Status: accepted, 2026-10-22, the user's choice ("Write in place"), after
`just mtp-check` ran a camera's copies for the first time and every batch
up failed. Amends the staging rule (operations.md, "Staging"; ADR-078).
Amended 2026-12-09 (a phone through GVfs written in place too; what was
placed never removed through a staging folder; a link into a device
followed; issue #37), and after that day's review (what a copy in place
takes back is what it made; a staging folder's own entry under a name a
placed file took goes with it; a note's record cut short left out).
Amended 2026-12-12 (every question a plan asks of a path follows a link
into a remote), and that day, the user's choice after review (Move to
Trash follows the links of any path it is given). Amended 2026-12-14 (one
rule for Move to Trash's plan and its steps' checks).

## Context

- A step that makes something in a destination stages it: a copy is made
  in a folder of the plan's there (`.skwir-copy-…`) and moved into place
  once whole, so a copy cut short never looks finished (operations.md).
  A batch does the same (ADR-078): folders and taken names in a folder of
  the staging folder, files in a `temp` folder of it, each moved into
  place after.
- GVfs's backend for a camera (gPhoto2, PTP; a phone in its "photos"
  mode too) moves an entry only within one folder ("Not supported (not
  same directory)", `gvfsbackendgphoto2.c`), and never a folder onto a
  folder. Through its FUSE bridge a move between folders fails as
  `EXDEV`. So no copy onto a camera could be placed: `just mtp-check`'s
  camera part, the phone mounted through GVfs's gphoto2 backend, failed
  at its first batch ("“a folder” could not be placed …: Invalid
  cross-device link"). `gio move` between folders falls back to copying
  again on the device and removing, twice the bytes over USB.
- A camera's other way is no help: its bridge sends a file only as it is
  released, after `close` returned (ADR-078), so what is written there
  through the bridge is told whole before it is.

## Decision

1. **A destination that moves nothing between its folders is written in
   place.** `fs::reach::writes_in_place`: the remote holding it says so
   (`Remote::moves_between_folders`: false for GVfs's camera mounts, told
   by its bridge's folder `gphoto2:…`). A copy there (and a move across
   to it) is made under its own name, never over what is there (each file
   and folder made new), its companions beside it
   (`builtin::copy_in_place`); failed or cancelled, what it made is
   removed, and a retry makes it again (no partial is kept, ADR-080).
2. **A batch there writes in place too** (`transfer::batch_in_place`):
   the names free there are given to a transfer that writes in place
   (`Transfer::writes_in_place`: `gio_copy`, whose `gio copy -i` replaces
   nothing) or to Skwir's own batch, with the destination itself as
   `into`; each step is told its copy is placed (`Stamp::Folder` for a
   folder). Failed, what it made goes (the names were free), and each
   step copies its own, in place.
3. **Nothing else is staged there.** `StepContext::stage` refuses such a
   destination with its reason (an archive extracted onto a camera):
   "it moves nothing between its folders (a camera): only copies are made
   there".

## Consequences

- On a camera a copy cut short is taken back by Skwir; a process that
  ends mid-copy (a crash, a kill, the device pulled out) leaves a partial
  file under its name, which nothing sweeps (no staging folder there).
  Elsewhere nothing changes.
- Retry does not go on from a large file cut short on a camera: it starts
  again.
- The rule is by kind: another backend that moves nothing between its
  folders is added to `Remote::moves_between_folders` once known.
- Tested: in core against a camera pretended at a folder named as GVfs's
  (`reach::pretend_camera`), with a count of staging folders made (none),
  a copy that fails leaving nothing, and only a transfer that writes in
  place asked; on the phone as a camera by `just mtp-check`
  (`gvfs_gphoto2_takes_by_gio_up_and_within`: by `gio`, then Skwir's own
  batch and a file alone by its step).

## Amendments

- 2026-12-09, **a phone through GVfs is written in place too, and what
  was placed is never removed through a staging folder** (issue #37).
  - Context: a tablet over MTP through GVfs (1.62): a copy into its
    Download folder said done and left only `.skwir-copy-…/lock` there;
    a move lost its source too. Traced by its reporter: the file was
    placed by its rename, then the staging folder's removal listed it in
    the staging folder under its new name, and removing that removed it
    on the device. Without Skwir: `mv` from one folder to another, then
    `rm` of what the first still lists, removes the file moved. GVfs's
    `do_move` leaves the old path in its cache, but its listing of a
    folder asks the device again (`do_enumerate`), and the file is
    listed under its new name: the listing is likely the device's (or
    libmtp's). A Pixel 5 passed `just mtp-check`'s staged copies in
    October. A move removes its source in its step, just after placing,
    while the copy is there; the staging folder goes with the plan,
    after. The tablet was reached through a link (`~/tablet` into GVfs's
    folder), which `fs::reach::of`, by the path's text, took for a local
    folder.
  - Decided:
    1. GVfs's phones (its bridge's folder `mtp:…`) are written in place,
       as its cameras: `Remote::moves_between_folders` is false for
       them. The rule is now a destination whose program moves nothing
       between its folders, or cannot be trusted to.
    2. What was placed out of a staging folder is never removed through
       it. Every placement's rename (`sys::rename_noreplace`) notes what
       leaves a staging folder of this process and what is taken back
       into one (`staging::moving`); the folder's removal leaves an
       entry listed where one was, under its old name or its new, and
       the folders holding it (`staging::remove_staged`); a folder left
       so, holding nothing else, is forgotten. On a remote each
       placement is written in the folder's note before it is made, so
       the sweep of what a run that ended left leaves it too
       (`UnderWay::sweep_noted`).
    3. Whether a folder a plan writes in is on a remote is asked with a
       link on its way followed (`fs::reach::holding`: `as_listed`,
       nothing on a remote read), once a folder a plan
       (`StepContext::remote_of`): whether it is written in place, and
       where its staging folders are noted (`staging::noted_as`).
  - Not chosen: `canonicalize` for the link, which reads through the
    remote (a server not answering would hold the step). Removing only
    `lock`, then the folder emptied: a failed extraction's or batch's
    leftovers are the folder's to remove. Looking at the copy again
    before a move removes its source: it is there then. Sweeping only
    names of Skwir's own making: a plugin's names are its own, and a
    file placed may be named `0`.
  - Consequences: on a phone through GVfs, a copy cut short by a crash
    leaves a partial file under its name, as on a camera, and Retry
    starts it again. An archive extracted, a PDF saved, a smaller copy
    made there are refused, as on a camera: made elsewhere, they are
    copied. Where a volume lists what was placed out of a staging
    folder, the folder stays (hidden, `.skwir-copy-…`), holding nothing
    of Skwir's, and is never removed: that would remove the files. A
    name a placement took that something in the same folder not placed
    also has is left with it. The plan's other questions asked by a
    path's text (its lane, a batch, the trash, sending later) still
    miss a link into a remote (`docs/PLAN.md`, What is left; built
    2026-12-12, below).

- 2026-12-09, after review, **what a copy in place takes back is what
  it made, each entry noted as it is made.** A name free when a copy
  looked may be taken before it makes it (another program, the device
  itself): a copy that failed then removed the other's file or folder,
  and a batch merged into a folder made meanwhile, or took another's
  file for its copy, a move then removing its source. Decision 2's "the
  names were free" was the assumption that failed.
  - Decided: `builtin::copy_in_place` notes each entry as it makes it
    (`StepContext::made_here`); a batch notes each name its own copy
    made (`transfer::MadeHere`: a top folder made by `Layout::made`, a
    file made new by `copy_one`) or its transfer began or made whole
    (`Told::writing`, `Told::made`). A failure removes those alone. A
    step is told its copy placed only once it was made whole; a name
    another took is neither laid out over nor merged into, and is left
    to its step, which meets it as already there.
  - `gio` says nothing of a file until its run ends, and what it holds
    open (ADR-135) names a file it then finds taken as well (it opens
    the source first) or, through GVfs's daemon, may name none: it is
    told each name of a run as the run ends (`gio_copy`). A name it
    asked of (`gio copy -i` asks of each name it finds taken, on its
    output, and leaves it) is never its own; a run that ended well made
    the others whole; one that failed began each of the others, whole or
    in part (a part may look whole on a phone): told begun, taken back
    if the batch fails, copied again by its retry. A top folder laid out
    is told made once all is copied, unless `gio` found a name taken in
    it.
  - Consequences: a run cut short by a cancel cannot say how far it
    came: of its names it did not ask of, one another made meanwhile,
    before `gio` came to it, is taken back with what `gio` made. Skwir
    itself ending mid-copy still leaves what was being written
    (consequences above).

- 2026-12-09, after review, **a staging folder's own entry under a name
  a placed file took goes with the folder; a note's record cut short is
  left out.** Staged entries are named `0`, `1`, … (and a plugin's
  names are its own): a file placed as `3` kept the folder's own entry
  `3` (a partial kept for Retry, a removal that failed), and the folder,
  forgotten, was never swept. A record of a note was framed by the `0`
  that began the next, so one cut inside the name it took read as a
  placement.
  - Decided: what was placed is noted with where it went, whole
    (`Placed::out`, the note's records); the folder's removal leaves an
    entry under the new name only where it may be the one placed: its
    kind, size and time those of what is at where it went, or where it
    went not looked at (`staging::may_be`). An entry listed under its
    old name is left as before. Each record of a note ends with a `0`
    (tag, place in the folder, `0`, where it went, `0`), the folder's
    path too; a record without both is cut short and left out
    (`staging::placed_in`). No released Skwir wrote the old form (it
    came after 0.9.2): it is not read.
  - Consequences: replaces the consequence above that such an entry is
    left with the name. One that has the size and time of what was
    placed (the same file copied twice into the folder) is still left,
    and so is one whose placed file is gone or moved on by the time the
    folder goes: leaving a file costs less than removing the one placed
    on a volume that lists it there.

- 2026-12-12, **every question a plan asks of a path follows a link
  into a remote.** Only whether a folder is written in place, and where
  its staging folders are noted, followed one: the rest asked the
  path's text (`fs::reach::of`). Through `~/tablet`, a link into a
  tablet's sshfs or GVfs folder, a Replace put what was there in a
  trash the volume does not keep (its step failing after the question
  said it would go to the trash), a copy's Undo was made a trash, a
  stopped plan never waited for its server, a FAT size check asked the
  server, the footprint read the remote to make a path canonical (one
  thread works out every plan's: a server not answering held them all),
  and a download through it went one file at a time.
  - Decided: each folder a plan meets is named once as the mount table
    names it (`fs::reach::Met`: a link on the way followed, a folder
    below one named already costing one look, nothing on a remote read),
    kept by the plan's context and by the footprint's `Volumes`. A
    folder's question follows its own link too
    (`StepContext::remote_of`); an entry's takes its own name as itself
    (`remote_holding`: `~/tablet` itself is this machine's, what it
    holds the tablet's). Asked so: whether a volume keeps a trash
    (`StepContext::keeps_no_trash`, `op::keeps_no_trash` reading this
    machine's folders on the way), whether a batch copies and which
    way, whether "already there" is proven by bytes, whether change
    times are the server's, the largest file a volume keeps (no remote
    asked), whether a mount sends later (asked with the folder as
    listed, what is written named so), the footprint (named as mounted,
    its channels, whether a path is a folder, the links on the way
    claimed as read so that renaming `~/tablet` waits for a copy through
    it; nothing looked at on a remote nor at or below a point mounted on
    demand, told from the table in memory) and the server a stopped plan
    waits for. A clash says whether what it replaces goes for good
    as it is met (`Clash::for_good`), the dialog reading nothing as it
    draws. A walk below a folder asks the device it opened
    (`reach::of_device`).
  - Not chosen: one cache for every plan, a link re-pointed between two
    plans then missed by the second; naming the plan's own paths as
    listed, which its review, its history and its undo would show as
    the mount's.
  - Consequences: a plugin's transfer is still asked with the plan's
    paths (none serves a folder reached through a link: Skwir's own
    copy goes through the mount; built the same afternoon: a transfer
    is handed every path as the mount table names it, its folders,
    what is set aside, what it removes from and shows, and what it lays
    out is told back as the plan names it). What a plan brings is read
    in the lane of its first step's subject, named on a worker, a link
    followed: sources on two servers are read in the first's (built the
    same afternoon: each source in its own server's lane, a move's
    other volume told through the link, a proposal's reading and its
    review's dry run queued in the lane the link leads to; the same
    evening, every caller says what its work reads and core picks the
    lane, `Scheduler::spawn_reading`, ADR-077 amended). The trash command
    told an entry of a folder its pane holds open where that folder is
    (`OpenLocation::holds`); a search's hit or an agent's path elsewhere
    went by its text (built below).

- 2026-12-12, the user's choice after review, **Move to Trash follows
  the links of any path it is given.** A search's hit in `~/tablet`, or
  an agent's path there, became a `Trash` step its check refused ("keeps
  no trash: delete it instead"), where the same file listed in a folder
  the pane holds open was deleted for good, asked.
  - Decided: the command tells where each entry's folder is before it
    chooses the trash or a deletion for good, whoever names it: a folder
    the pane holds open from memory (`Pane::held_open`,
    `OpenLocation::holds`), any other through the links on its way
    (`fs::reach::Met`, each folder once, this machine's folders read,
    nothing on a remote beyond the mount table). A path inside a link
    into a folder a program mounts is deleted for good, its question
    saying so, as a listed entry is; the mount point itself and a link
    stay `Trash` steps. Never on the window's thread: the window makes
    the plan on a worker, in its pane's lane (`shell/planning.rs`); an
    agent or a script waits where it asked.
  - Not chosen: leaving such a path to its step's refusal (safe, but
    the same file answered two ways); naming only what the pane holds
    open, which a search's hits are not.
  - Consequences: a trash of many hits reads each folder on the way to
    them once, on the worker; nothing more is read where the pane holds
    the folder open.

- 2026-12-14, after review (11f90297), **one rule for the plan and its
  checks.** The plan told an entry of a folder the pane holds open from
  memory, and a file by the device its stat named, while the `Trash`
  step's check answered by the path's text first: a file through a link
  inside a remote that leads back onto this machine
  (`~/Drive/home notes`) was a `Trash` step its own check refused.
  - Decided: the plan and every check ask one rule
    (`StepContext::keeps_no_trash_for`, `Met::holding_name`), whoever
    names the entry: its folder named through `fs::reach::Met`, once a
    plan, and on Linux the device its stat names, so a file reached
    through such a link is this machine's and put in the trash. The pane's
    held-open shortcut is gone. A mount point is no name its remote holds
    (`Remote::keeps_no_trash_at`): it stays a `Trash` step, refused as a
    mount point (eject it). What a Replace puts aside and what Undo does
    with a copy made there ask the same rule.
  - Consequences: this supersedes the 2026-12-12 entry's "from memory"
    and "nothing more is read where the pane holds the folder open": a
    folder the pane holds open is named like any other, its links on the
    way read once a plan, on a worker. Off Linux, where the table names
    no device, the text and the links on the way decide, plan and check
    alike.
