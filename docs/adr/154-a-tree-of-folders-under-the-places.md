# ADR-154: A tree of folders under the places

Status: accepted, 2026-11-29, on the user's answers (issue #17 asked for
Explorer's tree of folders beside the files and the preview; the user
chose a pane of its own stacked under the places, Home, the drives and the
servers side by side by default with a checklist on the heading, the
arrows showing each folder, the expanded folders kept across sessions with
other disks and servers coming back collapsed unless a setting says
otherwise; then agreed that the system's root is a root by default, that
what is not mounted is no root, that hidden folders follow the files and
that what is asked from any pane names it). Mockups: the five frames
attached to the issue. Built on Linux the same night, checked in a
window on Xvfb; Windows and macOS compiled. What differs from what is
decided here, and what is left, is in `docs/PLAN.md`. Amended the same
day, after a review: what is asked from the tree is carried out where a
rule says rather than kept out by `!folders` bindings (2), and the
folders waiting for the next start are released by a folder on their own
volume alone (10). Amended again, on the user's answer to the review: a
folder under two roots (Home under `/`) is open once, where it was
opened last, with what is open inside it (6).
Revised by ADR-155 the same day: the folders unfold in the sidebar, under
the places by default or in a section of their own, as a setting chooses;
its 4 and 9 are replaced, 8 and 10 amended.

## Context

- **Explorer, Dolphin, Thunar, Nemo, Caja and PCManFM have one; Nautilus
  and Finder do not.** Someone moving from Windows works with a tree of
  folders on the left, the files in detail beside it and a preview at the
  right. Skwir had the files and the preview; its sidebar holds places,
  and the Tree view opens folders in place within a pane (ADR-025).
- **Unfolding the sidebar's places was weighed and set aside.** The
  sidebar is a plain scrolled column that builds every row
  (`sidebar::render`): a folder of 100,000 subfolders unfolded there needs
  it virtualized first, rows of varying heights (wrapped tag chips, group
  headings, tabs). Its rows are places, not entries: renaming, trashing,
  copying a folder from them would need commands with a target of their
  own.
- **A pane already has everything a tree of folders needs** (ADR-025):
  folders opened in place (`Pane::expanded`, `expand`, kept listings,
  watched, reopened when their volume comes back, ADR-149), entries with
  their selection, menu, drag, keys and look, rows drawn by a
  `uniform_list`, a screen reader's tree.
- **Every pane was a tab's** (`Workspace`: "every pane in exactly one
  tab"), and the window draws, pumps for, wakes and puts to sleep the
  shown tab's panes alone.
- **Commands find their pane by `App::pane_or_active`**: the `pane` they
  are given, else the active pane (`Tab::active`). About 144 of the 235
  typed commands take a `pane` (counted by their argument types); a toolbar button already names its own
  (`toolbar::invoke`), a key or a menu item names none and relies on the
  active pane.
- **Explorer keeps the tree's expanded folders between sessions and
  restores them all** (its NavPane state in the registry). Users report it
  waking sleeping drives; nothing from Microsoft documents it either way.

## Decision

1. **The Folders pane is a pane of the window, outside its tabs**
   (`WindowTabs::folders`, made when first shown). The workspace's rule
   becomes: every pane is in exactly one tab, or is the Folders pane of
   exactly one window. `place_of` and `window_of` answer for it, so its
   wakes, questions and plans reach its window (`finishing`), and it closes
   with the window. It is never a tab's active pane: `set_active` never
   makes it so and `active_id` never answers it, so splitting, the other
   pane, a new tab or window made from the active one and the folder kept
   for the next start never take it. While it is hidden it sleeps
   (`Pane::suspend`): nothing is listed or watched for it.
2. **What is asked from a pane names it.** The shell knows which part has
   the keyboard (`Shell::keys_in`: a tab's pane, or the Folders pane) and
   gives what a key, a menu item or a button runs there that pane, as a
   toolbar button does today: a command that takes a `pane` and names none
   is given it, a `ui.*` command runs in `with_pane`. This holds for every
   pane, a split's included; `active_id` stays the fallback for scripts and
   agents that name none, and never reaches the Folders pane. What is asked
   from the tree is carried out where it means something (one rule,
   `Shell::from_folders`; amended, in place of bindings that would say
   `!folders`): where to go, the tabs, windows and split, hidden files,
   the views and the address field with its bars (a search, a filter)
   are the files'; what takes its entries from the selection (Open in New
   Tab, in New Window) and everything else is the tree's. `folders` is a
   flag of a pane's keys and menus, true in the Folders pane: what means
   nothing there says `!folders` (Show in Folder), what is the tree's own
   says `folders` (its Paste and New Folder); the split's keys are not
   offered there (no `split`).
3. **It shows the window's roots** (`roots:`, a location core provides).
   A root is a place its owner marks so (`Place::root`) that is a folder at
   a path (no `activate`, a `Location::path`): Home and every mounted
   volume, the system's root among them (the places plugin), every
   mounted server (the remote plugin). A volume not mounted or a server not
   connected is no root: the tree never mounts or connects. Each is a row
   of its own (`EntryId::place`), titled and drawn as its place (the
   user's names, `Registry::user_title`), in the sidebar's order of those
   places, leading to its folder (`OpenLocation::location_of`). A root's
   menu is its place's (Eject, Disconnect…), with Open in New Tab and New
   Window, Properties and Hide from Folders; a root is not renamed, moved
   or trashed from the tree. Which roots show is the window's choice,
   by place key: by default those the sidebar shows (on Linux the
   system's root, `/`, is one, as Explorer shows C:). While the folder the
   files show is in none of them, the deepest root holding it is added at
   the end, muted, with Keep in Folders in its menu, and goes when the
   files leave it. A root that comes, goes or
   is chosen is told as entries added or removed, never a navigation: no
   folder folds.
4. **The heading is a sidebar group's heading.** "Folders", a chevron;
   a click folds the pane to its heading, a right-click or the Menu key
   opens its menu: the "Show in Folders" checklist of the roots, then Fold
   All. No button of its own (a second ⋯ under the window's More was read
   as the same menu). A root's menu offers the same checklist.
5. **It lists folders alone, and reads so.** What it opens is opened with
   `OpenContext::folders_only` (`App::open_for`, from the pane, as `reads`
   is): the folder provider drops what is no folder as it lists and as its
   watch tells (`Shared::send`; an entry whose kind changes is told
   removed or added). A link to a folder is a folder. A provider that
   cannot leaves it to the pane's `Admits`, which takes no file there. A
   folder of 100,000 files unfolded holds its folders alone. Hidden
   folders show as the window's files pane shows hidden files; the
   folders on the way to the one shown show whatever that says, dimmed.
6. **It is the Tree view without columns.** The list view's tree mode,
   the name alone, no header, one look per entry: icon, tags, Git marks,
   cut entries dimmed as in the files. It is not one of the view buttons'
   views. Its rows' disclosure, Right and Left open and close folders as
   the Tree view's. A folder is open once in the tree, its listing kept
   once, each of its folders one row (an entry is one row, ADR-049):
   opened under another root that holds it too (Home under `/`, a drive
   mounted below `/`), it moves there with what is open inside it, and
   the row it left folds; closing that row leaves it open where it is. A
   reveal (8) opens it under the deepest root holding it, moving it there;
   a walk reopening what was left open (10), at a start or released by an
   opening, goes through it where it is open, so the row the user just
   opened stays open.
7. **What its rows do.** A click or Enter shows the folder in the window's
   files pane (the active tab pane, named when the click is taken); the
   middle button and Ctrl+Enter a background tab. A move of the arrows
   that leaves one folder selected shows it there too, as Explorer and
   Dolphin do; moves following one another in the tree are one step of
   that pane's history (the first pushes, the next replace it), a click or
   Enter its own. Ctrl+arrows, Ctrl+click and Space select without
   showing. F2, Delete, Copy, Cut and Properties act on the tree's
   selection; Paste and New Folder (and New File, a terminal here, a
   custom action of the folder's background) act in the folder under the
   cursor (`App::works_in`, from `Pane::works_in`; amended: `pane_dir`,
   what reads the folder shown, answers none there, and `work_dir`, where
   a command on the selection runs, the selection's parent). A
   right-click rings the row it acts on, puts the cursor there (the
   selection as it is) and shows nothing.
   Rows take drops and are dragged as the files' rows are.
8. **It follows the files** (`folders.reveal`: a pane, a path, a core
   command). When the window's files pane shows another folder, by any
   way (the address, Back, a tab, a link, a plan), the tree expands each
   folder on the way as its listing completes, puts its cursor and
   selection on the folder and scrolls it into view; it folds nothing.
   The root is the chosen root holding the path, deepest first, else the
   added one (3). A selection set so shows nothing. A location that is no
   folder (a search, a tag, the trash) marks nothing. On a server, only
   the folders on the way are read, in its lane.
9. **It sits under the places.** The sidebar's column holds the places
   and the Folders pane, an edge between them (`edge::share`, as
   Properties over the preview), the share remembered. F9 shows and hides
   the places, F7 (`ui.toggle_folders`) the Folders pane; the column draws
   when either shows and fits, so the places hidden leave the tree alone.
   F6 goes round the places, the folders, the files, the timeline, the
   preview.
10. **The window remembers it** (its shape, `Session`): whether it shows,
    its share, its heading folded, the roots chosen, and each root's
    expanded folders, by path and the identity Skwir keeps for a file
    between runs (`FileId::kept_as`), so a folder another took the place
    of is not expanded for it. At the start it expands, after the first
    frame, only the folders on the mounts startup reads anyway: the one
    holding Home and the one holding the folder shown (`reach::volume_of`,
    from the table in memory, nothing read). The others come back folded
    and expand as they were left when their root, or a folder above them
    on their volume, is expanded (amended: `/` opened releases no other
    drive's folders, nor a server's). **Reopen folders on other drives and servers**
    (`ui.folders_reopen_everywhere`, off; Views, a section Folders) expands
    those too at the start, and a drive's as it is plugged in, on servers
    already mounted alone: it never mounts, connects or asks for a
    password.

## Consequences

- `WindowTabs` holds the Folders pane: closing, putting to sleep and
  waking a window's panes (`close_window`, `suspend_panes`,
  `resume_shown`, `apply_tabs_sleep`) and the windows kept for the next
  start take it; finishing's map of windows includes it.
- The shell keeps a second kind of pane UI (`Shell::folders`), drawn in
  the sidebar's column, synced with the tab panes each frame; `with_pane`
  and `presented_ui` accept it; `sync_tabs` leaves it alone.
- Commands asked from a pane name it, for every pane: what relied on the
  active pane being the focused one no longer does.
- A folder shown in the files and expanded in the tree is listed twice,
  once whole and once folders alone, as two panes of a split each list
  their folder.
- Core gains the `roots:` scheme (the plugin toggle test's list of
  schemes), `Place::root`, `OpenContext::folders_only`, `folders.reveal`;
  the places and remote plugins mark their roots.
- Words, the `folders` flag of a pane's keys and menus (not a place of
  `keymap::PLACES`: the tree is a pane), F7, the F6
  order, the palette and the agents' list of what shows are updated, and
  the area rules: the sidebar (`shell.md`), the Tree view (`views.md`),
  the roots location (`locations.md`), commands naming their pane
  (`commands.md`, `AGENTS.md`).
- Off by default, idle memory and the first frame are unchanged; shown, a
  start lists Home's expanded folders, and `just startup-order` lays out
  what it runs.
- Windows and macOS: the roots are the volumes the places plugin lists
  there (drive letters, `/Volumes`); `reach::volume_of` answers a drive
  letter by its form and macOS from its table.

Rejected: places unfolded in the sidebar (above); a mode of the sidebar
switching places for a tree (the two toggles give both, and either
alone); one root at a time with a menu to switch it (the reporter's
Explorer shows all; choosing none of the roots in the checklist gives it
back, the root following the place); `active_id` answering the Folders pane
while it has the keyboard (`set_active` refuses a pane outside a tab, and
the new tab, new window, split and startup paths would take it for the
files); a `folders:` location wrapping the folders' (the trash's way):
the tree's folders would no longer be the files' locations, which
following, reopening a volume's folders and Back compare; rows keyed by
where they are in the tree (the row above and the entry), so that a
folder under two roots opens under both, as Explorer's pane does (the
selection, the cursor, renames followed, reveals and the screen reader's
tree key on the entry: a rework of the Tree view of its own, 6); a root
inside another root shown not offered (it hides the folder opened once,
and `/` chosen brings it back).
