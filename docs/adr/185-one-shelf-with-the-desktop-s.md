# ADR-185: One shelf with the desktop's

Status: proposed 2026-12-31 by a contributor (Mandara's shelf and Skwir's
to be one), with what builds it.

## Context

- **Skwir's shelf is its own**: files gathered from anywhere, in memory,
  gone with the program, each running Skwir with another.
- **A desktop may have one too.** Mandara's floating shelves take files
  dropped from any application, stay on screen and outlive a restart.
  Two shelves, side by side on one screen, that do not know each other
  are one too many.
- Nothing standard names such a shelf on the bus.

## Decision

1. **The desktop serves its shelf, Skwir follows it.** The interface,
   `org.mandara.Shelf1`, is written down in
   [docs/shelf-service.md](../shelf-service.md) for any desktop to serve.
   Skwir serves none: it is started and ended all day, and two of them
   run at once. Two Skwirs share a shelf through the desktop's.
2. **Files only, by their paths.** What a desktop's shelf holds besides
   (a text, a link) has no row in Skwir and is not told to it.
3. **What differs is computed, not recorded.** Beside each shelf's items
   Skwir keeps what the desktop held when last read
   (`desktop::Mirror`). Shelved, taken off, renamed here: each is a
   difference between the two, found when it is to be told. So an echo
   cannot be: what is read from the desktop is laid over both under one
   lock and differs from nothing. A change made while the desktop does
   not answer, or is away, waits as a difference and needs no queue.
   After a call that failed, the desktop is read before it is told
   anything: the call may have been done. The service does calls in the
   order they come, so what became of one is known once a later list is
   answered, and not before.
4. **Of two programs' shelves, the union.** A service known by another
   unique name is another shelf: the two are joined, a path on both
   once, and nothing on either is dropped. Only from the program last
   read is an item's absence a removal.
5. **A move here stands, a move there is followed.** Skwir's plans know
   where a file went. A service that does not follow one is told the old
   name off and the new one on.
6. **A file not found is not taken off the desktop's shelf.** Skwir's
   own shelf drops what a read finds gone. A drive unplugged is no
   user's gesture, and the desktop's shelf outlives it. It is not shown,
   and is looked for again as the shelf is opened or refreshed. What a
   plan of Skwir's trashes or deletes is taken off both. What it trashed
   is shelved again once put back from there, by Undo or by Restore, while
   the same Skwir runs (the last 1,000 are remembered).
7. **Nothing waits for the desktop.** One thread of the shelf's listens
   (`bus::keep`, on the shared connection); one that ends once nothing
   is left to say asks, on a connection of its own whose calls time out
   after 5 seconds. A call that fails is made again after 1, 2, 4, 8 and
   16 seconds, then once something changes. A list of more than 50,000
   files is not taken. A service that takes changes and never shows them
   is left after eight rounds.
8. **On by default, one setting** (`shelf.desktop`, General › Shelf,
   on Linux). Turned off, or the plugin with it, each shelf
   keeps what it holds, and nothing is taken off the desktop's.
9. **Elsewhere nothing changes.** macOS and Windows have no such shelf,
   and a desktop without the service has Skwir's own, as before.

## Alternatives

- **A file both read** (in the runtime folder): two programs writing one
  file, no word of who holds it, and nothing where the sandbox of one
  hides it.
- **Skwir's shelf written to disk**, without the desktop: it would
  outlive the program, and still be another shelf than the one on
  screen.
- **A queue of changes to send**: it must be pruned as they cancel out,
  kept across a restart of the service, and told from what the service
  says of them.

## Consequences

- Where the desktop serves it, Skwir's shelf has its files as it starts,
  and closing Skwir loses none.
- The shelf plugin depends on the platform crate on Linux.
- A service on the session bus learns which files are shelved. Every
  program on that bus could read the desktop's shelf already.
- A folder renamed outside Skwir is followed by neither: its items are
  not found, as before.
