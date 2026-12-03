# ADR-160: The columns fill the pane at one width

Status: accepted 2026-12-03, on the user's choices after skwir-org/skwir#26
(the room beside a column's rows). Built on Linux the same day, checked
in a window on Xvfb. Amended the same day, on the user's remarks: the
folder shown's column takes the last's room when no folder is under the
cursor, the strip draws the lines between columns, a column keeps only
its start margin, and the folder shown's column has a band (6).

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
2. **Whole columns fill the pane**: the strip of columns
   (`elements::strip`), laid out in its prepaint from its real width,
   shows as many whole columns as fit before the folder shown's, and the
   last, the folder under the cursor, takes what is left to the edge
   (`math::Widths::fit`): never less than the one width while a column
   above shows, so followed to its end no column is cut. Near the top,
   where every column fits, the last takes all the rest. With no folder
   under the cursor (a file, nothing), or no room for a whole column of
   it (a narrow pane), the folder shown's column takes that room; the
   columns before it stay where they were, so only its end moves as the
   cursor goes from a folder to a file. The slot is there from the moment
   the cursor is on a folder, empty until its folder is listed, so a
   key held down over folders moves nothing.
3. **As many folders above are listed as fit**, three at least, as
   before (`StripState::fits`): a wider pane shows more of the path; the
   ones beyond what fits scroll into view. The strip's prepaint asks for
   one more frame when the count changes, for the view to list them.
4. **A line between two columns, none at the strip's edges**: the
   strip draws them (`Strip::lines`), so whatever column ends at the
   pane's edge (scrolled, narrow, dragged) draws none there, nor before
   a column with no width.
5. **A divider dragged sets the one width**: every column takes the
   width that puts the divider under the pointer, the column before it
   keeping its start (`Strip::anchor`); let go, the strip goes back to
   its end, as many whole columns as now fit. A double click gives back
   240. The width is kept at 100 % and remembered with the window's shape
   (`Session::columns_width`), as the list's column widths are. Its
   handle is in the start margin of the column after it, clear of the
   scroll bar at the end of the one before.
6. **A column keeps the list's margin at the start of its rows, none at
   their end**, where its scroll bar stands over them: the room issue
   #26 asked for is the start's. In the folder shown's column a band
   begins there or under the rows, as in the list (`marquee::Source::Rows`,
   the start margin alone); never in a column beside it, another
   folder.

## Consequences

- Dragging never makes the width another than where it was let go;
  what moves on release is which columns are in view.
- In a wide pane near the top of a drive, the last column, or the
  folder shown's, is wide.
- The folder shown's column narrows as the cursor goes onto a folder and
  widens as it leaves: its rows' names are cut, or not, accordingly.
- The divider has no key: as the sidebar's and the list's columns'
  edges, it is the pointer's. A double click resets it.

## Rejected

- **Each column its own width** (Finder's): more to remember (a width
  for each folder), and a divider sizing one column leaves the others
  where they were in a strip meant to fill.
- **Every column stretched alike** (`NSBrowser`'s default): the width
  dragged cannot stay (Context).
- **Each column fitted to its longest name** (Dolphin's default):
  widths that jump as the cursor goes into a folder of longer names, and
  every name of a folder of 100,000 measured.
