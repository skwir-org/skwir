# ADR-131: Headings the keys reach, groups folded, a board by group, and criteria read on demand

Status: accepted, 2026-11-11, on the user's answers to four questions
asked after ADR-130's phase 4 (headings pointer-only; phase 5 left).
Built on 2026-11-11 and run on Linux. Amends ADR-130, decisions 9 and
12, and its phase 5. Amended 2026-12-06 on the user's three answers: the
columns view draws the headings (below); and 2026-12-07, in the review
before 0.9.2: a selection asked of a folded group's files opens it
(below).

## Context

- ADR-130 kept the cursor on entries alone (9): a heading acted on the
  pointer only, and the palette's "Select the group" on the cursor's.
- Its phase 5 left collapsing, a Board with a column per group, and
  criteria read on demand ("the day a picture was taken").
- **Read on demand** are what a stat and the metadata providers do not
  read, as too costly for every listing (ADR-023, `App::fields`): the
  camera's clock (`keys::TAKEN`, the geo plugin's, from EXIF and an MP4's
  boxes) is one. A picture's size in pixels and a sound's or a film's
  length are shown in Properties from the preview (the decoded picture,
  the player), not read for a folder.

## Decision

1. **A heading is a key stop** (amends ADR-130, 9), as in Windows
   Explorer. Up from a group's first entry, and Down from the group
   before's last, stop on its heading, drawn with the cursor's ring; the
   arrows go on from it to the entries. On a heading, Space or Enter
   selects its group, Left folds it, Right unfolds it, the Menu key (and
   Shift+F10) opens its menu; a screen reader hears it focused, folded
   or not. With Shift or Ctrl the arrows go from entry to entry, as
   before. A heading is never selected nor acted on as a file: the
   selection and the commands are as ADR-130 says, and the stop is the
   window's, left as soon as the cursor moves by any other way (a press,
   a command, a name typed).
2. **A group folds** by a chevron at its heading's start (a press
   elsewhere on the heading still selects), Left and Right on its heading,
   and its menu's Fold the others and Unfold all. A folded group's
   entries leave the pane's order, as a closed folder's do in the tree:
   not drawn, passed over by the keys, left out of Select All, of a range
   and of what commands act on; its heading stays, with its count.
   Folding is a command (`group_fold`), per pane, kept while the pane is
   grouped by the same criterion, its direction changed included,
   forgotten when it is grouped by another and on restart. (Amended
   2026-11-13: a fold takes files out only under a view that draws the
   headings, the way back to them, the list, the tree and the grid; under
   the columns, the board, Usage or the map every file stays shown, the
   folds kept. The footer counts a folded group's files among the items
   and says how many are folded. Amended 2026-12-06, below: the columns
   draw the headings, and a fold takes files out under them too. Amended
   2027-01-02, below: folds are kept on restart, with the order they
   fold.)
3. **Grouped, the Board's columns are the groups** (amends ADR-130's
   phase 5), in their order, each column's cards its entries in the
   sort's order, in place of the folder's folders or a tag's tags; a card
   dragged to another column does nothing, a group being what a file is,
   not where. Not grouped, the Board is as before. Grouped, it closes
   once the folders it had opened in place, their files being in no
   group of the pane's. (Amended 2026-11-13: as many columns as a folder's
   folders get, `MAX_COLUMNS`; past them the last column holds the cards
   of the groups left, in order, saying how many, so a search grouped by
   Folder lays out a dozen columns, not thousands, and no card goes
   unseen.)
4. **Criteria read on demand**: Taken (the camera's clock of pictures and
   films), Dimensions (a picture's size in pixels: by its area, then its
   width) and Duration (how long a sound or a film lasts), each a
   `SortKey` with a field (`SortKey::field`), offered while a provider
   reads that field (`Fields::knows`). Sorted or grouped by one, the pane
   asks the field of every entry it holds that may have it (a file, not
   a folder: `SortKey::applies_to`), read on a worker in the entry's lane
   (`App::fields`, kept by the file's identity in memory and the cache),
   and what comes is the entry's, a value or none
   (`Listing::set_fields`); what is not read yet sorts after the rest, as
   a size before its stat, and is placed as it comes. The entries of the
   folders opened in place are asked alike, as they are in the pane's
   order; an answer not given (no provider, a read that failed) leaves
   the field unknown, asked again once the providers change (amended
   2026-11-13: a none was kept for good). What was read stays
   the entry's while its size and its modification time do
   (`keys::READ_ON_DEMAND`). Taken groups as Modified does, by the
   camera's clock, which has no zone (the user's days, read as if in
   their zone); Dimensions by classes (under 1, 1 to 4, 4 to 12, 12 to 24,
   over 24 megapixels); Duration by lengths (under a minute, 1 to 5 and 5
   to 20 minutes, 20 minutes to an hour, over an hour). What has none is
   a group of its own (No date, No dimensions, No duration). No filter
   term keeps these groups, a filter not reading files: their menus
   offer no Show only these.
5. **The readers**: Taken the geo plugin's, as now: a picture's EXIF, a
   film's Apple keys (`com.apple.quicktime.creationdate`); a movie
   header's creation time is UTC, often 0, and no camera's clock.
   Dimensions from a picture's header (`imagesize`, already in the tree
   for the print helper: no picture decoded). Duration from an MP4's or
   a QuickTime's own movie header (`skwir_platform::mp4::duration`),
   else from ffprobe where it is installed, run sandboxed as the video
   preview runs it (ADR-000, 4: the environment's tools first), given 10
   seconds; without it, a sound's duration is none. Both are the query
   plugin's provider (`groups::Facts`, `skwir_platform::facts`), offered
   while that plugin is on.

## Consequences

- A second kind of cursor, the window's alone: every way the cursor
  moves leaves it, which the shell checks at each sync (the core's cursor
  having moved).
- A folded group's span holds none of the order's entries (`len` 0) and
  keeps its count; every map from rows to positions (`RowMap`, the grid's
  lines) holds headings with no entries.
- Sorting a folder of films by duration the first time runs ffprobe once
  a film it cannot read itself; the answers are kept, and the order fills
  in as they come.
- AccessKit's AT-SPI adapter (0.19) says of no element whether it is
  expanded: on Linux a reader hears a group folded as its entries gone,
  its heading and count kept.

## Amended 2026-12-06: headings in the columns

The user: in the columns view the files were grouped, in their groups'
order, but no heading said where each group began. Asked three
questions, they chose the first answer of each.

- **Every column draws its folder's groups**, as Finder's columns do
  with groups on: the folder shown's column the pane's (`Pane::groups`),
  and each column beside it, the folders above and the folder under the
  cursor, its own, in its own folder's order (ADR-132:
  `Listing::spans_shown` for `Pane::kept_sorting`). The one at the top
  of each column is pinned and pushed up by the next, as in the list.
  What arrives in a column beside it is placed in the group it will be
  in, or under a heading of its own, as in the pane (ADR-135,
  `groups::place_in_group`).
- **The folder shown's headings do all the list's do** (1, 2; ADR-130,
  12): its chevron folds, a press selects the group, the right button
  opens its menu, the plain arrows stop on it, and on it Left folds and
  Right opens, as in the list and the grid, where elsewhere in that
  column Left goes up and Right into the folder under the cursor
  (ADR-160). So the columns draw the headings, the way back to a folded
  group's files, and folds take files out under them too (2, amended:
  the list, the tree, the grid and the columns; under the board, Usage
  or the map every file stays shown).
- **A heading beside it** has no chevron (folds are the pane's, of its
  own folder) and no key stop: a press takes the pane to that column's
  folder and selects the group there, as a band let go over its files
  does (ADR-160, 7: `Shell::go_selecting`); the right button opens
  nothing there, as anywhere in that column.

The folder shown's column is the list's rows drawn compact: the list,
the tree and it share how the rows are drawn, scrolled and keyed
(`views::list::PaneRows`: a scroll asked by position, a fold keeping
the top, the keys on headings), so none of them can lack what another
has.

Rejected: headings in the folder shown's column alone (the columns beside
it grouped with nothing to say so, which is what the user saw), and
headings that only label (a folded group, from the list, shown whole
under the columns with a heading that cannot fold it).

## Amended 2026-12-07: a selection opens its group

Folds are the pane's, kept from folder to folder (2), and under the
columns Left and Right are how one moves: gone up from a folder whose
group was folded above, the folder left was neither shown nor selected,
and its column went with it; a heading pressed in a column beside the
pane's, or a band let go over its files there, took the pane to that
folder with nothing selected, the group being folded there.

- **A selection asked of a folded group's files opens that group
  first**, as one asked of a hidden file by its name turns hidden files
  on (`Pane::open_folds_among`): the way back down gone up from it
  (`App::select_way_down`, which still turns no hidden files on), the
  `select` command (a heading or a band beside the pane's, a script's
  ids or names), what is asked by its name (`Pane::select_revealed`: a
  path typed, a link followed, a file pressed in a column beside) and
  what a plan put there (`Pane::select_made`). Only the groups holding
  them open; a rename followed into a folded group stays out of it, and
  is said (`Pane::show_renamed`).
- **The columns beside the folder shown draw their groups whole**, a
  heading's files under it whatever the pane folds: the folds are of the
  folder shown, and a column beside is another folder.

Left open: going Right into the folder under the cursor, a group the
pane keeps folded, drawn whole in that column, folds as the pane arrives.
The columns beside could fold as the pane would there instead, each
showing what the pane will once there; their headings have no chevron
(the folds are the pane's), so a folded group's files would be reached
only by going there and opening it.

## Amended 2027-01-02: folds are kept with their order (#88, #93)

Asked by HibernalGlow, who built it first: groups folded again at each
start, and in each folder, are work done twice. No preset of folds of its
own: a fold means something only beside the grouping it folds, so each
goes where that grouping is kept.

- **Three places keep folds**, each its own: a tab, the pane's own folds
  with the pane's own order (a tab closed and opened again too); a folder
  that remembers its order (ADR-132), what was folded there, when it began
  to remember and since; a saved search, what it folded when it was saved,
  shown in a pane that groups by the same criterion.
- **The pane's own are set aside with its order** while it shows a place
  with folds or an order of its own, whatever either groups by, and are
  back once it leaves (`Pane::arrive_folds`): a fold never follows from a
  folder that remembers to the next one. Between folders that remember
  nothing they stay, as before.
- **A group is kept by what it is** (`Group::kept_as`), not by the words or
  the days that order it: Images by `kind:image` in every language, Today
  by `today`, not by the day it was folded, a letter, a tag, an owner or a
  folder by its name. The same name tells a folded group in memory, so
  Today stays folded past midnight.
- **Nothing is written of an encrypted volume's folds** (ADR-172, 4): they
  may be named after its tags and folders. Its tabs, its folders that
  remember and the searches saved in it leave them out; a folder that
  remembers keeps them until Skwir quits.
- What does not read (a criterion another version has) folds nothing, and
  what it is kept with still reads.

A group opened to show a file asked for in it (amended 2026-12-06) is not
a fold changed: the folder that remembers folds it again at the next
visit.
