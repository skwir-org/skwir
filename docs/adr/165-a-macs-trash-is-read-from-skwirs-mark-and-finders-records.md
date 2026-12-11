# ADR-165: A Mac's trash is read from Skwir's mark and Finder's records

Status: accepted 2026-12-11, the user's choices below (parity plan, step
3); amended 2026-12-12 (a restore by path alone, decision 3). Built for
macOS and compiled only (`just check-cross`, clippy for
`aarch64-apple-darwin`); what reads bytes and paths (Finder's records,
the mark, which folders are a Mac's trashes) tested on Linux. Nothing of
it has run on a Mac: `docs/HELP-WANTED.md` lists what to try.

## Context

- **The Trash place listed nothing on a Mac** (`skwir_platform::trash::
  trashes` answered no trash): files were put there (`trashItemAtURL`,
  ADR-035) and restored by Undo, but the place stayed empty, Restore and
  Empty Trash had nothing to act on.
- **A Mac's trash keeps no record of its own.** Its items lie as they
  are in `~/.Trash` (the startup volume's) and in each other volume's
  `.Trashes/<uid>`; Finder shows them together, with iCloud Drive's
  `.Trash`. `trashItemAtURL` says where an item went and records nothing
  of where it came from.
- **Finder records what it trashes itself**, in the trash's `.DS_Store`:
  for each item's name, the folder it came from (`ptbL`, from the
  volume's top) and the name it had (`ptbN`). Put Back reads them. The
  format is Finder's own and undocumented, described by those who read it
  (a buddy allocator's blocks, a B-tree of typed records).
- **The system guards the trash** (TCC): a program lists `~/.Trash` only
  once the user gives it Full Disk Access in System Settings; refused, it
  is told "Operation not permitted".
- **Emptying it.** Finder asks before deleting locked items (Get Info's
  Locked, the `uchg` flag), and asks an administrator's password for
  another user's. Other programs either delete the items themselves or
  ask Finder (Apple events), which needs the Automation permission and a
  Finder that answers.

## Decision

1. **The trashes are Finder's**: `~/.Trash`, each volume's
   `.Trashes/<uid>` the sidebar shows (no network volume's, where asking
   can hang and Finder keeps none), and iCloud Drive's `.Trash` where it
   exists (`trash::trashes`). Their items are what they hold but Finder's
   records and a volume's attribute files (`._name`):
   `mac_trash::is_item_name`. Each is watched itself (there is no `info`
   folder).
2. **Where an item came from** (the user's choice: Skwir's mark and
   Finder's):
   - Skwir writes a mark on what it puts there, an attribute
     (`org.skwir.trashed-from`: when, then the path's bytes), as
     `trashItemAtURL` returns (`sys::trash_item`), and again on what an
     Undo puts back (`ReturnPart`). It holds while the item's arrival in
     the trash (the date the folder added it,
     `NSURLAddedToDirectoryDateKey`) is within `MARK_WITHIN` (30 s) of
     the mark's time: an item taken out by hand and trashed again by
     Finder keeps a mark that no longer speaks of it. A restore removes
     it.
   - Else Finder's record, read from the trash's `.DS_Store`, never
     written (`mac_trash::Records`): every offset and count bounded,
     every block visited once, a file that does not read as expected
     saying nothing. The names are compared in one form of their accents
     (NFC). The startup volume's records name the data volume's folders
     (`System/Volumes/Data/…`), which the top shows. A record that would
     lead out of its volume (`..`) is none. iCloud Drive's records are
     not read: where its paths start is not known.
   - An item with neither is listed under its name in the trash, with no
     folder it came from, and not restored: Restore says why ("Where … came
     from is not known: drag it out of the trash to where you want it"),
     the others of a selection restored, the plan's note saying which
     stay. `trash.list` says its `original` is `null`.
   - When it was put there: the mark's time, else the date the folder
     added it.
3. **Restoring** a whole item moves it back (`Restore` naming the item,
   which a Mac's trash keeps no record for), its folder made again as
   Linux's restore does, its mark removed. A file inside a trashed folder
   is restored alone (`RestorePart`), as on Linux; `InTrash::info` is
   `None` for a Mac's item. Moving an item out of the trash by hand takes
   the name its mark says. A `Restore` naming its path alone (an agent's
   plan, a restore of what was trashed last from a path) finds the item
   by where it came from in the plan's own listing of a Mac's trashes
   (`mac_trash::Listed`, as Linux's `trash_list`): the home trash and
   iCloud Drive's, a volume's once a step names a path there; what
   nothing says the origin of is not in it. The `trash` crate's listing,
   which says not yet on a Mac, is no longer asked there.
4. **Refused, the trash says so** (the user's choice: ask for access):
   the place's listing fails as Denied, saying "Skwir needs Full Disk
   Access to show the trash…", and offers "Open Privacy Settings"
   (`trash.allow`, the Full Disk Access page of System Settings). A
   listing's failure may now offer its provider's way out
   (`ListingError::way_out`), shown before the window's own. The system
   asks a program to be opened again once given access; F5 or opening
   the trash reads it again. Nothing of the other trashes is shown
   meanwhile: the trash is not shown in part. Empty Trash and
   `trash.list` say the same.
5. **Emptying is Skwir's** (the user's choice, after asking which is
   the better practice): its own `Delete` of each item, which works
   without Automation access and without Finder, reviewed as on every
   system.
   - Locked items are said in the review ("2 items are locked: they are
     deleted too"), then unlocked as they are deleted
     (`mac_trash::unlock`: `uchg` and `uappnd` cleared, links not
     followed, what they hold too). A Delete of an item of the trash
     alone unlocks it too.
   - Another user's items stay, said in the review ("… empty the trash in
     Finder to remove them"): only Finder, given an administrator's
     password, removes them. A trash of only those is not emptied, and
     says so.
   - Finder's records of a trash whose last items Skwir deleted go too
     (`read_mac`, at the next reading): they would speak of the next
     item of a name as of the one deleted.

## Consequences

- The Trash place, Restore, Empty Trash and `trash.list` exist on a Mac
  as on Linux and Windows, with what only a Mac asks (access, locks,
  another user's items).
- Skwir reads an undocumented format of Apple's. Read only, bounded and
  forgiving: a change Apple makes loses Put Back's origins for items
  Finder trashed, never more. Skwir's own items keep theirs by the mark.
- What has not run anywhere: the access refused and given, Finder's
  records as Finder writes them (the volumes', iCloud Drive's trash), the
  date added, the mark through `trashItemAtURL`, the Dock's trash icon
  after Skwir empties it, locked and another user's items
  (`docs/HELP-WANTED.md`).
