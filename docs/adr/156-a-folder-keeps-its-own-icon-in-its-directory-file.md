# ADR-156: A folder keeps its own icon in its `.directory`

Status: accepted, 2026-11-29, on a user's answers (asked for a folder's own
icon, set from the right-click menu, shown at every size the folder is
drawn, the sidebar's rows included, chosen among the icon theme's folder
icons; asked which of the desktops' ways to keep it, they chose Dolphin's
`.directory`), and on the maintainer's in issue #22: `.directory` alone,
GIO's metadata left for later; a plugin of its own in Tags and notes; the
plugin the file's one reader, the places asking through core; a remote's
rule followed; Linux's alone for now; Undo putting the file back as it
was. Built on Linux the same day, checked in a window.

## Context

- **No freedesktop specification names a folder's icon.** Two ways are
  common. KDE's: a `.directory` file in the folder, an INI file whose
  `[Desktop Entry]` group names it by `Icon=` (Dolphin also keeps its view
  properties there, in a `[Dolphin]` group). GNOME's: GIO's metadata
  (`metadata::custom-icon`, `metadata::custom-icon-name`), kept by
  `gvfsd-metadata` in a database of the user's, by path.
- **Skwir keeps no database and talks to no daemon for a file's notes**
  (ADR-000, 3 and 4): tags, ratings and comments are read where Dolphin
  and darktable keep them. GIO's metadata would need its daemon (on the
  session bus) to write and its database format, or a program started per
  folder, to read; and it stays on the machine, at the folder's path.
- **An icon theme draws a folder at every size.** A theme's name
  (`folder-cloud`) is drawn by the theme at each size the views and the
  sidebar ask, in its own colors, and follows a change of theme. A
  picture's path is scaled.
- **An entry already may name its icon.** `keys::ICON` is the theme icon
  a place's row is drawn with (ADR-154), and the views draw an entry that
  has one with it (`Want::Place`, the theme's folder where the theme has
  none); a folder that is a place is drawn with its place's icon (the
  places' icons, issue #20). A form already asks for an icon in a grid
  filtered by what is typed (`form::Kind::Icon`, ADR-152's icons).

## Decision

1. **The icon is kept in the folder's `.directory`,** `[Desktop Entry]`
   `Icon=`, as Dolphin writes it: a theme's name, or a picture's absolute
   path. `Icon[$e]` is read too (`$HOME` and `~` expanded), never written.
   Every other line of the file is kept as it was; a file made for the icon
   alone is removed when the icon is taken away, and the lines end as the
   file's did (the plugin's `directory`: `icon_in`, `with_icon`, `read`). The file goes where the folder goes
   (a copy, a sync, another machine), and Dolphin shows the same icon.
2. **The plugin is the file's one reader; the field is `keys::ICON`.**
   Core owns only the file's name (`skwir_core::folder_icon::FILE`), which
   two owners share. The `folder-icons` plugin reads it twice over: its
   metadata provider fills `keys::ICON` for the folders of a batch (one
   small read per folder, in the providers' pass, never while drawing), so
   every view draws it as it draws a place's; a folder that is a place is
   drawn as its place before what its own `.directory` names, as the
   sidebar and the tabs draw it: a drive as the drive, a server's folder
   as the server, a folder bookmarked as the sidebar's row (amended
   2026-12-01: the views drew the folder's own icon first); and
   it answers `keys::ICON` of a `.directory` through `App::fields`
   (ADR-023), kept by that file's identity, which the places plugin asks
   for the folders the sidebar lists (Home, the user's folders, the
   bookmarks) on the worker that measures the volumes, never where the
   places are scanned (the program's start, the window's thread: a folder
   on a sleeping disk holds whoever reads it), the places published first
   with their places' icons (amended 2026-11-30); their place then carries
   the folder's own icon, drawn in the sidebar and, through the places'
   icons, in the views. With the
   plugin off nothing answers: every folder, a place's included, keeps
   the theme's or its place's icon. The places scan again when a
   provider of `keys::ICON` comes or goes (`Fields::follow`, new, by key:
   told as a plugin answering it turns on or off, never for another
   key's, which plugins register as the program starts), naming no
   plugin (amended 2026-11-30: told at first of every key's).
3. **A plugin of its own, `folder-icons`** (title Folder icons, group Tags
   and notes: kept as another application keeps it), on by default,
   writes it: `folder_icons.set` (the folders given or selected, `icon` a
   name or a path, omitted for the theme's) plans one step per folder,
   `set_folder_icon`, undoable: its inverse,
   `put_back_folder_directory`, writes back the file's bytes as the step
   found them (or removes the file it made) where the file is still as
   the step left it, and puts back the icon alone, keeping what was
   written since, where it is not. A `.directory` that is a link (to a
   file kept elsewhere, a dotfiles manager's) is left as it is, the step's
   check saying so: written in its place, the link would become a file
   Undo could not make a link again (amended 2026-11-30).
   `folder_icons.choose` asks in a form and applies the plan as the
   user's action. The context menu's Change Icon… (for folders,
   `selection dir !place`) runs it.
4. **It is chosen in the form's icon grid, opened on the folders' icons.**
   The form has an icon field (`Kind::Icon`) whose grid opens filtered by
   `folder` (`Field::filtered`, new: the text a grid's filter starts with,
   the user's to change), none chosen meaning the theme's folder; and,
   folded under More Options, a picture's path: an SVG or a PNG by its
   type (`skwir_platform::mime`; not a compressed `.svgz`, which the views
   do not draw), a regular file of at most what the views read, whose
   path a `.directory`'s UTF-8 can hold. The form reads and decodes it as
   the views do, in the picture's own lane, and comes back saying why it
   refuses one. The step's check, for an agent's or a script's, judges
   it by its type and size alone, without decoding it, and leaves alone
   a picture in another lane than the folder's: read in its own lane, it
   is drawn as the theme's folder where it cannot be (amended 2026-11-30:
   any file was taken, and what the views could not draw was a folder).
   The pair is deliberate: SVG and PNG are what the desktops that read a
   `.directory` draw, so a picture given here shows in Dolphin as in
   Skwir. The views draw any picture a `.directory` names by its content
   (a JPEG Dolphin was given included); the form offers the pair alone
   (kept 2026-12-01, the user's choice). A theme's name is kept (without
   `theme:`, as a `.directory` names it).
5. **What shows a folder whose icon changed reads it again.** The
   `.directory` is written inside the folder, which no watch of the folder
   holding it sees: the step says so (`StepContext::changed_beside`, made
   public for it), and the panes showing that folder read it again at the
   plan's end. The places plugin follows the `.directory` of the folders it
   lists (its watcher, that file's events alone), so the sidebar follows a
   change made anywhere, Dolphin's and an undo's included. A folder on a
   remote's mount is not read by the sidebar's scan.
6. **On a remote, as its thumbnails are** (docs/invariants/remote.md):
   the views' provider reads the `.directory` of a remote folder's
   subfolders only where its thumbnails are made unasked
   (`App::shows_thumbnail`, a `.directory` read being 64 KiB at most):
   elsewhere each would be a round trip per folder listed. A link is read
   where it leads, by its resolved path, only where that is in the lane
   of the folder listing it: a link onto another mount would read that
   server in this folder's lane. The form reads the folder's icon where
   the folder is, a link's where it leads (`fs::reach::as_listed`, which
   reads nothing on a remote), in that folder's lane, and waits for its
   answer on the shared pool: an open form holds none of the few jobs a
   server's lane runs at once (amended 2026-11-30: the link's rule added,
   the form's read where a link leads, and the form waited in the lane
   at first). A picture an icon names by its path is read once, in its
   own lane (a job of its own, never with the theme's icons a frame
   missed), on a remote only where its thumbnails are made unasked, and
   held drawn within the largest side an icon is drawn at; it is drawn
   from memory at every size, its file the one named, whatever its name
   says it is. A window keeps those it drew lately within a budget of
   bytes and gives back the others; one kept is not read again (a
   picture replaced meanwhile is seen once let go of), one let go of is
   read again if drawn again, and one that could not be read is asked
   again after a while, never kept as none for good (amended 2026-11-30:
   it was looked up as a theme's file by its name's stem and decoded
   whole where it was drawn; then held for the program's life).
7. **Linux's alone for now** (ADR-035). Windows (`desktop.ini`) and
   macOS (Finder's custom icons) keep a folder's icon their own way, and
   have no icon theme to choose from (`icons::names()` is empty there):
   the provider, the field and the menu item are Linux's, and elsewhere
   the commands say it is not there yet (`system::not_yet_words`). Each
   system's own way is for later.

## Consequences

- A folder in a repository gains a `.directory` file, which version
  control sees, as Dolphin's view properties do. Taking the icon away
  removes the file again where Skwir made it for the icon alone.
- GIO's metadata is neither read nor written: a folder whose icon was
  given in GNOME Files shows the theme's folder in Skwir.
- The grid offers every icon of the theme filtered by `folder`: Papirus
  ships a folder icon for every color and kind (2,082), all listed.
- Papirus' 16 px folders are drawn in one color by design: a kind chosen
  shows its mark there, a color only from 22 px on.
- Settings has no page for it, and Properties no row yet: the menu, the
  palette and agents reach it as every command.
