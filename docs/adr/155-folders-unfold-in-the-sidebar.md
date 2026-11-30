# ADR-155: Folders unfold in the sidebar

Status: accepted, 2026-11-29, on the user's answers. Once ADR-154's
Folders pane was built, the user found it hard to find (F7 and the palette
alone) and apart from the sidebar it stood in: a panel of its own, with the
files' ground, rows and scroll. Four mockups were compared: the places
unfolding, a section, a section's look, the pane as it was. The user chose
the places unfolding, and asked that a setting choose between that, a
section of its own and none at all. Shown, they unfold under the places
when first asked for, and a folded place does not follow the files. The
default was first under the places; on 2026-11-30 the user made it Not
shown, the sidebar its places until the folders are asked for. Amended
the same day after a review: F7 brings back the way last shown,
however chosen (1), a place unfolds whatever other place holds its
folder (2), the sidebar's keys stay its own (6), what is remembered
(8). Revises ADR-154: its 4 (the heading) and 9 (the pane under the
places, F7) are replaced, which roots 3 shows under the places is new,
and 8 (following) and 10 (what is remembered) are amended.

## Context

- **ADR-154's pane was a panel, not part of the sidebar.** It stood under
  the places with an edge between them, drawn as a pane: the files' ground,
  their rows and text size, a scroll of its own. F7 and the palette showed
  it, nothing on screen did. Home and the drives were listed twice, as
  places and as its roots.
- **Unfolding the places had been set aside for two reasons** (ADR-154,
  Context).
  - The rows would not be entries. That one is gone: the tree's rows are the
    Folders pane's entries wherever they are drawn.
  - The sidebar builds every row. Its places, headings, chips and tabs are
    tens of items; a tree may hold thousands of folders.
- **A child of a scrolled column knows what of it shows.** The scrolled `div`
  prepaints its children under a content mask of its own bounds
  (`window.content_mask()`), and the document reader draws only the pages
  in view this way (`elements/document.rs`). A tree's rows are all one
  height, so the rows in view of a run of them are counted, not measured.
- **The column as one `gpui::list` was weighed.** A list rebuilt
  (`ListState::reset`) goes back to its top; rows spliced in unmeasured
  count as nothing until drawn, and the scrollbar jumps. A tree changes as
  its folders are listed, so both would be constant.
- **Explorer has "Expand to open folder"**, off by default, offered in its
  navigation pane's right-click menu.
- **Explorer alone shows a tree at first.** Dolphin's Folders panel is
  hidden until F7; Thunar, Nemo, Caja and PCManFM start their side pane on
  the places, the tree a mode of it; Nautilus and Finder have none.

## Decision

1. **Three ways, chosen in one setting.** `ui.folders`, Folder tree
   (Views › Folders), is one of:
   - Under each place;
   - In its own section;
   - Off (the default).
   F7 (`ui.toggle_folders`, Toggle folder tree) turns it off and back to
   the way it was last shown, however it was chosen (F7, the menu,
   Settings), under each place when it was never on; the menu of the
   sidebar's headings offers the three in its Folder Tree submenu, off or
   not, Expand to the Folder Shown after a line, being no fourth way. The
   names (2026-11-30) say the thing, a folder tree, as Nemo, Thunar and
   PCManFM do, not "Show folders", which read "Show folders: Not shown";
   "each place", not "the places", which read as the Places section
   alone where drives and servers unfold too. Off by
   default, a window shows what it showed before them, and an update
   brings no chevron to the places of someone who never asked.
   Each window has one Folders pane, as ADR-154 built it: core's `roots:`,
   folders alone, walks, a folder open once. It is made the first time a
   place unfolds, as soon as the Folders section shows (its roots are
   listed from memory, nothing read), or when the window reopens what it
   had open. Not shown, or under the places with nothing unfolded,
   nothing is listed and no pane is made.
2. **Under the places.**
   - Every place the sidebar draws that is a folder has a chevron at the
     start of its row, and its folders unfold under it, indented, in its
     section. A folder means a path, its own location (no filter, ADR-109),
     and nothing to do before it opens: Home, Desktop and the other user
     folders, a bookmark, a mounted drive, a mounted server.
   - These places are the window's roots, in the sidebar's order
     (`Choice::given`, which the sidebar sets). Hiding a place, or putting
     its section away, takes its tree with it; a section folded hides it.
   - A place's row stands for its root: the root's own row is not drawn. A
     place still marks itself as the one shown, as today.
   - A place whose folder is open under another place (Documents under
     Home) unfolds all the same: its folder moves under it with what is
     open inside it, and the row it left folds (ADR-154, 6).
   - There is no checklist and no root added: a folder that no shown place
     holds is marked nowhere, as the sidebar marks no place for it today.
3. **In a section.**
   - "Folders" is a section of the sidebar (`Sections`), ordered, folded,
     moved and put away like the others.
   - Under its heading are the roots chosen (ADR-154, 3), each with its
     folders. The checklist goes in its heading's menu, after the
     sections; a root's own menu says Hide from Folders.
   - Putting the places away leaves the tree alone, as in Thunar.
4. **One column, its rows built where they show.**
   - Each root's folders, or the whole tree in a section, are one child of
     the sidebar's scrolled column (`elements::stretch`). It is as tall as
     its rows, and in its prepaint builds only the rows the column shows,
     and a few more.
   - Unchanged: the column, its scrollbar, the drop lines, dragging places
     and sections, the ground's holes, and the keys scrolling to a place.
   - A folder brought into view (the cursor moved, the files followed)
     scrolls the column. The stretch does it in its prepaint, where its
     bounds are known, and asks for the next frame once.
5. **The rows are the pane's entries in the sidebar's look.**
   - They are the Tree view's rows (`views::list::row`), at the sidebar's
     size (the interface's text, a place's height and icon) and on its
     ground.
   - The selection is the Folders pane's, chosen as a place shown is.
   - Menu, drag, drops, rename, copy and cut work as ADR-154 (7) says.
6. **The keys cross from places to folders.**
   - The keyboard is the sidebar's on a heading or a place, and the
     Folders pane's on a folder.
   - Up and Down:
     - Down from an unfolded place goes to its first folder.
     - Up from that folder goes back to the place.
     - Down from its last folder goes to what follows the place; where
       the sidebar draws nothing after it, the cursor stays there.
   - Right and Left:
     - Right on a place unfolds it, then goes in.
     - Left on a place folds it.
     - Left on a first-level folder goes back to the place.
   - On a folder, a pane's keys work: F2, Delete, Ctrl+C, a name typed;
     Alt+Up goes up in the files, as from them. The sidebar's own keys
     never act there (moving, renaming or hiding a place), though its
     context holds the folders'. The stretch that holds the cursor
     carries the pane's focus and keys; only one element tracks a focus
     handle in a frame. With the keyboard and no stretch drawn holding
     the cursor, the keyboard goes back to the sidebar.
   - A screen reader hears one tree: the groups, their places, the folders
     a level below their place. One part claims the active descendant: the
     one that has the keyboard.
7. **Following.**
   - Under the places, the folder the files show unfolds only under an
     unfolded place: the deepest of those holding it, or the place itself.
     A folded place stays folded.
   - **Expand to the folder shown** (`ui.folders_follow`, off; in the
     headings' menu and Views › Folders) unfolds the deepest place holding
     it, as Explorer's option does.
   - In a section, the tree follows as ADR-154 (8) says.
8. **Remembered.** With each folder it had open, the window keeps the root
   it was open under, by place key. A folder open under Home comes back
   under Home, not under the Documents place below it. A start reopens them
   as ADR-154 (10) says, `ui.folders_reopen_everywhere` included; with
   the folders off at the start, once they are shown. Each comes back
   under its own place only: one whose place shows nowhere now (hidden,
   its section put away, the folders shown another way, a drive
   unplugged) waits, folded, until that place is unfolded, and is never
   opened under another place holding it; one whose place is removed for
   good (a bookmark deleted) waits, and is remembered, for good. One that
   its place, shown, no longer holds (its folder changed) is forgotten. What the window remembers is
   the same while the folders are put away.
9. **What goes:** the pane under the places, the edge and share between
   them, the heading of its own, and F7 showing a panel.

## Consequences

- **Core:**
  - `roots::unfolds` names a folder place whether its owner marks it a
    root or not (`roots::folder_of` stays the section's).
  - `Choice::given` holds the roots under the places, by place key in the
    sidebar's order. It is not kept with the window, as the sidebar gives
    it again.
  - Walks:
    - a walk may name its root (`Walk::root`);
    - a walk that follows may go under open roots alone
      (`Walk::open_roots`);
    - `Pane::folders_open` says each folder's root.
  - `App::unfold_place` opens or closes a place's root, making the pane
    first.
- **The shell:**
  - It draws the Folders pane in the sidebar, through the new
    `elements::stretch`.
  - Gone: `render_folders`, `FoldersResize` and the session's `folders`,
    `folders_share` and `folders_folded` (a section's fold is `Sections`').
  - `folders_open` holds roots.
- **Idle memory and the first frame:** unchanged while nothing unfolds,
  since chevrons alone make no pane; a window with folders open lists them
  at its start, as ADR-154 (10) says.
- **Words:** the settings and menu items are new; the screen reader's tree
  gains a level (`docs/invariants/accessibility.md`).

Rejected:
- **A pane of its own:** ADR-154's, which this replaces.
- **The column as one `gpui::list`:** above.
- **Tree rows drawn by the sidebar as its own:** they would not be
  entries, so no rename, copy or drag of a folder, and one row would have
  two looks.
- **Under the places by default:** every place would gain a chevron at
  the update, unasked, where most file managers show no tree at first;
  the headings' menu and F7 find them in one step.
- **The folders as a plugin, off in Essentials only:** the rows, chevrons,
  keys and stretch are the shell's, which no plugin draws; only `roots:`
  could move, nothing measured in size or memory, and the plugin's switch
  would be a second Off beside the setting's, the setting saying Under
  each place while nothing shows.
- **Following everywhere by default:** the sidebar would grow at each move
  for someone who never opened a place; Explorer's option is off.
- **A setting per window:** F9 is the window's, but which way the folders
  show is a preference, like a view's columns.
