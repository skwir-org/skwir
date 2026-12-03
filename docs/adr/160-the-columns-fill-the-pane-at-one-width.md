# ADR-160: The columns fill the pane at one width

Status: accepted 2026-12-03, on the user's choices after skwir-org/skwir#26
(the room beside a column's rows). Built on Linux the same day, checked
in a window on Xvfb. Amended the same day, on the user's remarks: the
folder shown's column takes the last's room when no folder is under the
cursor, the strip draws the lines between columns, and a band; then,
on the user's choices, equal margins with the scroll bar in the end one,
a divider 3 px into the margin, a limit to the width, Reset column
widths in the palette, and a band in every column (5 to 7); then the
end held, a divider the left edge of the column after it, the first
column in view taking what is left; then, on the user's choice, back to
Finder's: the last column taking what is left and a divider the right
edge of the column before it (2, 5).

## Context

- **The columns view had fixed widths and a fixed count**: three
  folders above the one shown (`MAX_ANCESTORS`), each 240 px, the folder
  shown's 300, the folder under the cursor 240, scrolled sideways to
  their end. A pane wider than they are left empty room at the right,
  where the last column's border drew what looked like one more, empty
  column; a narrower one cut the first column in view at the left edge.
  A wider pane never showed more folders above.
- **Others**: Finder keeps the widths the user drags, a divider sizing
  the column before it, Option sizing them all (since macOS 26.1, an
  option sizes each to its longest name); its columns do not fill the
  window. AppKit's `NSBrowser` lets the developer choose: by default its
  columns are one width and "grow as window grows", the user resizing
  none; or the widths are "fixed as window grows" and the user resizes
  them. Dolphin's Columns view (November 2026) fits each column to its
  names by default, or a fixed width, a handle resizing it. ranger and
  yazi show three columns sharing the width by ratios.
- **Columns stretched alike to fill can take only a few widths**: in a
  1,010 px pane, about 238, 311 or 449 px. A width dragged between them
  would not stay where it was let go.
- **Layout is decided where the bounds are** (`AGENTS.md`): how many
  columns fit is known only in an element's prepaint.

## Decision

1. **One width for every column**, the folder shown's 1.25 times it
   (`strip::math::PANE`), 240 px at 100 % until dragged, drawn at the
   files' scale (ADR-117).
2. **Whole columns fill the pane**, as Finder's stand: the strip of
   columns (`elements::strip`), laid out in its prepaint from its real
   width, follows its end and shows as many whole columns as fit, the
   first starting at its edge; the last, the folder under the cursor,
   takes what is left to the other edge (`math::Widths::fit`), never
   less than the one width while a column above is out of view, so no
   column is cut. Near the top, where every column fits, the last takes
   all the rest. With no folder under the cursor (a file, nothing,
   several entries selected), the folder shown's column takes its room;
   the columns before it stay where they were, so only its end moves as
   the cursor goes from a folder to a file. The slot is there from the
   moment the cursor is on a folder, empty until its folder is listed,
   so a key held down over folders moves nothing. With no room for a
   column of it (a narrow pane), the folder shown's takes it too. The
   columns on the left keep their width as the folders change: only the
   last takes up what changes, as Finder's does.
3. **As many folders above are listed as fit**, three at least, as
   before (`StripState::fits`): a wider pane shows more of the path; the
   ones beyond what fits scroll into view. The strip's prepaint asks for
   one more frame when the count changes, for the view to list them.
4. **A line between two columns, none at the strip's edges**: the
   strip draws them (`Strip::lines`), so whatever column ends at the
   pane's edge (scrolled, narrow, dragged) draws none there, nor before
   a column with no width.
5. **A divider is the right edge of the column before it, and dragged
   sets the one width**, as Finder's: right widens every column, left
   narrows them. Its column keeps its start while the pointer moves
   (`Strip::anchor`), its edge under the pointer and the last column
   filling what is left; let go, the strip goes back to its end, where a
   column may come into view or leave it: the one step there is. There
   is none at the strip's edges, nor after the last column. Its handle
   is the line and 3 px before it (`strip::DIVIDER`), in the column's end
   margin, where the scroll bar stands off them (`Scrollbar::off_end`),
   so the column after keeps its whole start margin for a band. A double
   click gives back 240. The width is kept at 100 % and remembered with
   the window's shape (`Session::columns_width`), as the list's column
   widths are. The width never goes past what leaves a column on each
   side of the folder shown's (`math::widest`: the strip over 3.25),
   unless that is less than 240: the divider stops there, and a narrower
   pane narrows the columns, the width kept coming back in a wider one.
   So a divider always stands inside the strip. Reset column widths
   (`ui.columns_reset`, now in the palette) gives back 240 without one.
6. **A column keeps the list's margin at the start of its rows and, at
   their end, its scroll bar's gutter and the divider's 4 px**, 12 and
   16 px, as Finder keeps about 10 on each side: the room issue #26 asked
   for is the start's.
7. **A band in every column** (`marquee::Source::Rows`, begun in the
   start margin or under the rows). In the folder shown's it selects as
   in the list. In a column beside it, another folder, it selects
   nothing while drawn and shows what it covers there
   (`marquee::Elsewhere`); let go over entries, the pane goes to that
   folder, adopting its listing, and selects them (`navigate`, then
   `select`), as a press on a file there goes to it. Nothing moves while
   it is drawn; a press alone changes nothing.

## Consequences

- Dragging never makes the width another than where it was let go; when
  the number of columns that fit changes, the strip settles once let
  go, a column coming into view or leaving it.
- In a wide pane near the top of a drive, the last column is wide, and
  empty while the cursor is on a folder not yet listed.
- The divider has no key: as the sidebar's and the list's columns'
  edges, it is the pointer's. A double click resets it, and so does
  Reset column widths from the palette.
- A band in another column than the folder shown's leaves the pane's
  selection as it was until it is let go: Ctrl and Shift keep nothing
  there, the selection being in another folder.

## Rejected

- **Each column its own width** (Finder's): more to remember (a width
  for each folder), and a divider sizing one column leaves the others
  where they were in a strip meant to fill.
- **Every column stretched alike** (`NSBrowser`'s default): the width
  dragged cannot stay (Context).
- **The strip's end held, a divider the left edge of the column after
  it** (built, then left the same day): right narrowed, and the divider
  stayed under the pointer with nothing to settle, but only because the
  first column in view took what whole columns left, the farthest folder
  wide and changing width as folders changed, where Finder keeps the
  left still and lets the last take it.
- **Each column fitted to its longest name** (Dolphin's default):
  widths that jump as the cursor goes into a folder of longer names, and
  every name of a folder of 100,000 measured.
