# ADR-163: A window changes in one frame

Status: accepted 2026-12-06, on the user's ask: flashes left after the
preview held its file left (the same day, `preview::Showing`) when going
Back and Forward after a link, following a README's link to a file, and
entering a folder whose README was shown already (a flash, and the same
README read again), with "avoid once and for all the flashes in these
situations (changing folders, previews, links…), and not fix them one by
one". The user chose that the pane and the preview change together (the
pane waiting up to the hold for the preview), and that the last four
previews, of any kind, be kept sixty seconds for Back and Forward (5,
built 2026-12-09). Built on Linux and checked there on Xvfb
(`just frames-check`); no code of one system. Amends ADR-120 (the files
of the folder left are drawn until the window changes, not until the
folder gone to is filled) and the held preview of 2026-12-06
(`docs/invariants/previews.md`).

## Context

- **Three holds, each its own.** A tab left was drawn while the tab shown
  got ready (`Shell::presented`, its timer), the files of a folder left
  while the one gone to was filled (`ListState::holds_left`, its timer),
  the preview's file left while the next one's preview was made
  (`Pending`, its timer). Each ended on its own: the pane drew the folder
  gone to a frame or more before its preview changed.
- **The preview's hold covered one path.** Only a step from one file to
  another began it. What the preview was to show was found at each sync
  from the pane as it stood, and while the pane moved (a folder gone to
  not read yet, a listing filling, a link's file waiting for its folder
  to be listed, Back's cursor put back once listed) it found nothing,
  and nothing let go of what was drawn at once (`cancel_preview`): a
  frame with an empty body, then the next file. Every path that did not
  go through the switch's two calls in order flashed.
- **The same folder reached two ways was two previews.** Selected in its
  parent, a folder's version held its size and the grammars' generation;
  entered, neither: the README standing for it was read again.
- **Past the hold, an empty body.** The wait was said 200 ms after a
  request (`BUSY_AFTER`), the hold lasted 150 ms: a preview slower than
  the hold (a debug build, a long document) drew 50 ms of nothing.
- **Icons arrived after their rows.** A folder gone to drew each row with
  a stand-in square while its type's icon was looked up on a worker, then
  nothing while its pixels were read, then the icon: three looks in a
  second, in the reporter's video of issue #35 too.
- **What a frame draws could not be checked.** The window checks read
  what the window says (AT-SPI) or its pixels once settled, never the
  frames between.

## Decision

1. **What one action changes changes in one frame** (`hold.rs`). The
   window has one hold (`Shell::hold_until`): begun by the first part
   that waits (a tab shown, a folder gone to, a file switched to, a pane
   moved to what is not known yet), it lasts `tabs::HOLD` (150 ms, the
   user's bound) from then; actions quicker than it keep it counting.
   No part changes what it draws on its own: `Shell::settle`, at the end
   of each sync, changes all that wait together once each is ready (the
   tab shown placed, each folder gone to filled and its first rows'
   icons readable, the next file's preview whole), or all of them as
   they stand once the hold is due. Its wake settles it drawn or not.
   What streams (a search's results, the Trash) is filled once it
   ended or shows the first rows whose icons are waited for (7), never
   as soon as it is opened (`list::filled_for_the_hold`; amended
   2026-12-07: where its walk began after the window's sync, on
   GitHub's runner and once in a release build here, a search was
   drawn with none of its results, which came a frame later without
   their icons).
2. **"Not known yet" is not "nothing"** (`preview::Target`). What the
   preview is to show is an entry, nothing (a search with nothing
   selected, a volume let go of), or not known yet: a link's or a plan's
   file about to be selected (`Shell::selects_soon`), the cursor's entry
   not listed yet while the listing fills, nothing selected while the
   folder fills, the folder gone to not read yet. Not known yet keeps
   what is drawn untouched, for the hold's time once per listing; past
   it, the folder as it fills, else nothing. Only "nothing" lets go at
   once.
3. **The same thing is the same preview.** A folder's version is the
   same however it is reached (no size, no grammars); the same key is no
   switch, nothing read again, its name said as reached
   (`Info::here`: the location's title or the entry's name).
4. **Past the hold, the wait is said at once.** A switch made at the
   hold's end with the next file not whole shows "Loading…" (or the
   desktop's thumbnail standing for it) from that frame: it lasted the
   hold already. An empty body is never drawn between two files. A
   switch from that wait, the file known since, goes on from it: made at
   once, nothing drawn to keep, it begins no hold of its own, and the
   next file's wait stays said until it is whole; a hold whose parts let
   go by their own time (the folder left no longer drawable, the file not
   known past it) ended past it too (`Shell::settle`). Amended
   2026-12-09, after a race the slow pass found: the folder gone to not
   read by the hold's end, the switch to it began a hold of its own, and
   its wait was drawn as a step within it.
5. **Recently shown previews kept** (the user's choice: four, of any
   kind, each let go sixty seconds unseen), so that Back and Forward show
   at once. Built 2026-12-09 (`kept_preview::Recent`, `preview::Kept`):
   a file left whole, as a switch is made or as nothing is to be shown,
   is kept as it was drawn (its `Showing`, and what asked for it,
   `Back`), resting: nothing of it goes on or wakes the window (its
   pictures and pages out of the atlas, their pixels kept; what was on
   its way given up; a film or a track paused and its player let go; a
   document's helper idle, its pages kept). Coming back to it unchanged
   (Back, Forward, the file selected again) shows it whole in the step's
   first frame, with the files, nothing read again but a film's or a
   track's player, opened again where it stood; changed since (its
   time, its size, the colors or grammars of its code), a folder stood
   for otherwise or looked at another way, it is read again. Bounded by
   what it holds too (128 MiB of pixels, pages, text and meshes as
   counted when kept: past it the oldest go). One timer that draws
   nothing lets go of what is a minute unseen; Skwir has no hook for
   memory pressure. It takes the place of ADR-146, 7's two pictures
   kept.
6. **The files of the folder left stay drawable until the window draws
   the folder gone to** (`Pane::drawn_entry`): the window says which
   listing it draws (`App::drawn`, as its list adopts one), and the core
   keeps that one drawable whatever the pane does meanwhile, filled or
   not: where the pane keeps it (waiting to be kept, a column above) or,
   let go of, its listing alone with those of the folders opened in place
   in it, their locations closed, 300 ms at most whatever the window does
   (`LEFT_DRAWN`: twice the hold, which begins after the pane moved). Two
   steps within the hold keep the first drawn. The window holds only rows
   the core can draw (`Pane::can_draw`), never blank ones; a folder left
   with no row drawn (empty, or emptied by a filter) is held all the same,
   its placeholder drawn meanwhile (`ListState::placeholder_drawn`).
   Its rows keep the marks the last frame drew them with, selected and
   the cursor's (`ListState::marks`, read by `Shell::look` in every
   view): the step has already made the selection the folder gone to's.
   So do rows drawn in a frame the pane went on during (a script's
   command runs on a thread of its own, between the frame's sync and
   its rows), which the next sync holds
   (amended 2026-12-07, after a review: a folder left that became a
   column, and two quick steps, drew blank rows; an empty folder left
   was not held; the selected row of the folder left lost its mark).
7. **A folder's icons before its rows.** A view says the size it looks
   its icons up at and draws them at (`PaneView::icon_sizes`); a folder
   gone to is ready once the icons of its first 96 rows are known and
   their pixels read in the ink each row draws them in, a chosen row's
   too (`Shell::next_icons_ready`), those not read drawn out of sight so
   that they are, and wake the window; they belong to the hold, and go
   with it however it ends. An icon the theme has none for is known: its
   row's stand-in is what it is drawn as, for good (`icons::Found`:
   a picture, none, or not known yet; amended 2026-12-07: GitHub's
   runner, with no icon theme, waited every hold out and counted every
   row unknown).
8. **Frames are checked** (`just frames-check`, `tools/test/frames.py`).
   With `RUST_LOG=skwir_ui::frames=trace`, the window says what each
   frame draws as it paints (`frames.rs`: the look, the tab held, each
   pane's rows and first row, the preview's file, header and body, the
   icons drawn unknown or unread), and when a preview is asked for. The
   check drives a window on a display of its own through `skwir cmd`
   and fails a step whose frames draw anything but what was drawn before
   it and what is drawn after, whose pane and preview change in
   different frames, which reads again a file shown before and after, or
   which draws a folder's rows without their icons. The look at a start
   is checked against a settings portal of its own (ADR-071 amended
   2026-12-06). Each step is checked twice, the second time with every
   job of the workers made late (`SKWIR_SLOW_WORKERS`; amended
   2026-12-07), so that a race a fast machine wins is lost every time.
   Its window has the `skwird` plugin off, so that its searches walk on
   every machine (amended 2026-12-10): a window's first search started
   the skwird a machine has and waited for it (ADR-150, 3), past the
   hold where the engine was up just after its client's fourth look for
   its socket (72 ms), and a search with nothing selected, drawn at once
   where no engine is started, failed one run in ten or fifteen here and
   never on GitHub's runner, which has none. A search an engine answers,
   its start included, is `just skwird-check`'s (ADR-150, 11).
   A step starts once the window answered the check's last action with a
   frame and went quiet (amended 2026-12-10): a window that stops drawing
   while it takes commands (seen once under heavy load, for seconds) is
   quiet too, and a step from there started from a state never drawn; it
   now fails the pass, "no frame since …". A step coming back to a file
   kept starts once that file was drawn whole, as a preview is kept only
   so. A file come back to and read again says why (`frames::again`:
   left not whole, never drawn, none kept, not kept, not current), which
   a failure of the check repeats.

## Consequences

- No flash in the steps checked: a file to the next, a document's link
  to a file beside it and to another folder, Back and Forward, a folder
  entered whose README was shown, a README's link, Up, a folder of many
  kinds of files. Back, Forward and a file selected again show a file
  left within the minute from memory, read nowhere again: a text, a long
  text read where it is shown, Markdown, a picture, a PDF are checked.
  Up to 150 ms more before a folder ready sooner shows, where its
  preview is slower (the user's choice).
- A command still ends the hold first (`Shell::admit_here`): what it
  acts on is what is gone to, drawn as it stands. A row picked by its
  place (a key's move) is the folder gone to's, its rows adopted first
  (`Shell::rows_acted_on`; amended 2026-12-07: the rows of the folder
  left were read, and an id they alone list was selected: nothing).
- A tab shown and its preview change in two steps: the preview follows
  the tab drawn (`drawn_pane`), so its switch begins once the tab is
  shown, and holds the file left beside the new tab up to the hold. No
  frame of neither; left for later.
- The first frame of a window draws its sidebar and files without the
  icons not read yet: nothing was drawn before it to hold.

## Checked

See STATUS-LOG.md, 2026-12-06.
