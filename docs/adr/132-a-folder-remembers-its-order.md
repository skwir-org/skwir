# ADR-132: A folder remembers its order when asked

Status: accepted, 2026-11-12, on the user's answers (asked in the session
that built it). Built the same day and run on Linux. Settles what
ADR-130 left "for an ADR of its own" (decision 11). Amended the same day
(see Amendments: the view too, each column its own order), and by
ADR-145 (2026-11-21: what a folder remembers in a dialog's window is the
dialogs', apart from the user's windows'), and on 2026-12-16 (issue #45:
folders first and where hidden files go are remembered too, 10).

## Context

- **The order is the pane's** (ADR-130, 11): a pane keeps its sort and
  its groups as it goes from folder to folder, and its tab keeps them for
  the next start. Folders first is the user's, in every pane (never a
  folder's; the dialogs keep their own since ADR-145). A folder
  that wants an order of its own (Downloads newest first, pictures by
  month) was sorted again by hand each time.
- **What other file managers do**, researched 2026-11-12:

  | Program | Where | When it writes one |
  |---|---|---|
  | Dolphin (since 24.12) | an attribute on the folder, `user.kde.fm.viewproperties#1`, INI text (`SortRole`, `SortOrder`, `GroupedSorting`, `ViewMode`…); `.directory` files before | each folder whose view is changed, when it remembers views per folder |
  | GNOME Files | GVfs metadata, `nautilus-icon-view-sort-by`, `-sort-reversed` | every folder whose sort is changed: it has no window-wide sort |
  | Thunar | GVfs metadata, `thunar-sort-column`, `thunar-sort-order` | only with its per-folder option on |
  | Finder | `.DS_Store`, undocumented, `sortColumn` in a plist | folders it showed |
  | Explorer | the registry's bags, binary, keyed by item ID lists, no API | every folder visited |

## Decision

1. **A folder remembers its order when the user asks it to**: View's
   "Remember for this folder", under Sort by and Group by and above
   Folders first, and the command `remember_order` (`on`, toggled when
   omitted; `pane`). It remembers the sort and the groups, each with its
   direction (`orders::Order`); hidden files stay the pane's, and
   folders first is never a folder's own (the user's in their windows,
   the dialogs' own in theirs, ADR-145). (Amended 2026-12-16: the row
   is the last of the order's, and folders first is remembered too, 10.)
2. **Shown so wherever it is shown**: every pane that shows it, in
   every window of the user's own (a dialog's window shows the dialogs'
   own, ADR-145, 2). A change of its sort or groups made there (a
   header, Sort by, Group by) changes what it remembers, and every pane
   showing it follows. Folders opened in place take the order the pane
   shows.
   (Amended: each column is in its own folder's order, 9.)
3. **The pane's own order is set aside, never overwritten**
   (`Pane::own`): leaving the folder for one that remembers none shows
   the pane's own again, as it was. Turned off, the folder shows the
   pane's own at once (the user's choice: the view changes visibly, and
   the pane's order is not lost). A tab keeps its pane's own
   (`Pane::own_sort`), as does a tab opened from it.
4. **Any place but a search**: the trash, Recent, a tag's place, a
   remote folder. A search is what its terms say; the row is greyed
   there, and the command refuses.
5. **Kept with what the user makes** (ADR-057): the data setting
   `core.orders` in `data.toml`, one record a place (`at`, the
   location; `key`, `ascending`, `group`, `group_ascending`). Read once,
   held as a map (`orders::Orders`): a navigation looks it up in memory
   before opening (`App::open_in`), so the folder is listed and sorted
   once, by the order it remembers (`OpenContext::reads_metadata`, `reads` since 2026-11-24, from
   it). Saved on a worker; a change made by another skwir is taken in as
   it happens, as every data setting is. A record that does not read (a
   later skwir's criterion, a hand edit) is kept as written; a setting
   that is no list is never written over.
6. **It follows what Skwir sees move**: a plan that renames or moves a
   folder (an undo's and a redo's too) takes along what it and the
   folders below it remember (`Orders::follow`, from the executor's
   observer), two names swapped exchange theirs, a folder deleted for
   good forgets them, a folder trashed keeps them for its restore, said
   trashed (`Remembered::trashed`, written with them), which the restore
   undoes. Once the trash no longer holds it (emptied, its item deleted
   for good) and no folder is back there, they go: a look at the trash
   on a worker at the start and after a plan that deleted something
   (`orders::emptied`, Linux; elsewhere they stay until the folder is
   deleted for good). A folder not trashed is never forgotten for being
   absent: a drive unplugged, a server not mounted are not gone
   (amended 2026-11-13: records of folders trashed and emptied stayed for
   good, and a new folder there took their order). A
   folder shown that moves, whatever moved it, takes them along too
   (`PumpReport::orders_moved`). The folders at or below one are found in
   the time of what is there (a path-ordered index), never by a walk of
   every record.
7. **Not read from other file managers** (the user's choice: a niche,
   and their stores' formats would cost the most): Dolphin's attribute
   and GVfs's metadata would be readable (a stable format, a record that
   says a choice); Finder's and Explorer's are not (undocumented; a
   record for every folder shown, a sort chosen not told apart from one
   inherited). Reading them would need, each, to be read only where its
   own program heeds it, one answer per folder in a fixed order, and the
   menu saying where an order comes from.

## Amendments

2026-11-12, the user's go, on their question whether a view remembered
would not change under the pointer in the columns:

8. **A folder remembers the view it is shown in** too, where that is
   one a folder may remember (`ViewSpec::remembered`: the list and the
   grid): the row's press remembers the one shown, and another of them
   chosen there is the folder's (`App::remember_view`). It is shown only
   while the pane's own view is one of those, the pane's own set aside
   in the shell (`PaneUi::own_view`, `Shell::sync_place_views`) as the
   order is in the core, and back once the pane leaves. **A pane in the
   columns, the tree or a lens stays there**: going from folder to
   folder never changes the view, as Finder keeps a window in column
   view. Chosen there, a view of the pane's (the columns) is the pane's,
   and one a folder may remember is the folder's and, from the columns,
   the pane's too. A lens (Usage, the map) is shown over the pane's own
   and never takes its place (`PaneUi::own_under_lens`, amended
   2026-11-13): a view chosen from it is chosen as from the list or grid
   left for it. The window, a tab and a pane made from another keep
   the pane's own (`PaneUi::own_view()`).
9. **Each column is in its own folder's order**: the one it remembers,
   else the pane's own (`Pane::kept_sorting`, `Kept::order`), so no
   column moves as the pane goes from one to the next; the folder shown
   in its own. A column whose order wants keys the pane's do not answer
   (by kind, type, owner, tags) has its own, made with the pane's
   (`Pane::column_keys_wanted`). The tree keeps one order, its root's.

2026-12-16, the user's answers (issue #45, where hidden files go):

10. **A folder remembers the View menu's order whole**: the sort, the
    groups, folders first and where hidden files go
    (`location::HiddenPlace`: among the others, first or last, within
    folders and within files while folders come first). The menu's
    order part is Sort by, Group by, Folders first, Where hidden files
    go (while hidden files are shown), then Remember for this folder,
    last, as it keeps all of those above it. Whether hidden files are
    shown is what is listed, not the order, and stays the pane's.
    - The user's settings (`core.folders_first`, `core.hidden_place`)
      arrange every pane of their windows where the folder shown says
      nothing of it, the dialogs' own in theirs (`location::Arranged`,
      `Pane::arranged`, given by `Workspace::set_arranged`). A record
      written before says nothing of them (`Order::folders_first`,
      `hidden_place` are `None`), so such a folder follows the settings
      until a change made there records them, as one remembered from now
      on records them at once (`Order::of`).
    - Changed in a folder that remembers its order (the View menu, the
      `sort` command's `folders_first` and `hidden_place`), they are the
      folder's, the settings untouched; elsewhere they change the
      settings, in every pane without its own, as before. A pane's own
      order, set aside while such a folder shows, keeps no arrangement
      (`Order::sorted`): it takes the settings as they are when it comes
      back.
    - Why: the menu reads "Remember for this folder" as keeping the order
      above it, and Folders first stood among those rows unremembered.
      What other programs do is split (Dolphin remembers folders first
      and hidden files last per folder; Finder's "Keep folders on top" is
      one setting), so the menu decided it. The cost: a folder that
      remembers its order keeps its own after the setting is changed, as
      it keeps its sort; Forget takes the settings back.

## Consequences

- A folder moved by another program while no pane shows it loses what
  it remembers until it is moved back, or remembers again: the record
  is keyed by place, not by the file.
- Nothing is written in the user's folders: read-only folders
  (`/nix/store`), volumes without attributes, phones and remotes
  remember alike, on every system.
- A record costs some 100 bytes in memory and in the data file, one for
  each place the user asked to remember.

## Rejected

- **An attribute on the folder** (Dolphin's way): it follows the folder
  anywhere, but needs a folder one may write and a volume that keeps
  attributes (not FAT, nor most remotes, nor Windows through
  `fs::xattr`), changes the folder for backups and sync tools, and is a
  read for every folder opened before its order is known.
- **Every folder remembering what was last done in it** (GNOME Files'
  way): with a sort that is the pane's, a change made anywhere would mark
  a folder; remembering is asked for.
- **The order shown kept as the pane's when the folder forgets**:
  nothing would move, but the folder's order would leak into every folder
  shown after.
