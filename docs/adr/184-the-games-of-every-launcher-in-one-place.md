# ADR-184: The games of every launcher in one place

Status: accepted 2026-12-31, proposed with what builds it by a
contributor; built on Linux, compiled only on Windows and macOS.

## Context

- **Games are installed by several programs.** Steam, Heroic (Epic, GOG
  and Amazon), Lutris, Bottles and RetroArch each show their own. What is
  installed, and what was played last, is told by none of them for the
  others.
- **A game is no file.** Its folder holds thousands, none of which is the
  game to a person. Shown as its folder, Delete, Rename and Cut would
  reach what a launcher installed.
- **Every launcher keeps its library in files of its own**: Valve's
  KeyValues, as text and in binary, JSON, SQLite, YAML; none is a format
  anybody promised, and all of them change while the launcher runs. Some
  keep a login beside them.
- **Launchers show games by their covers**, in portrait, two wide by three
  tall. The grid's tiles are square, its pictures those of files, and its
  order one list.

## Decision

1. **A place, `games:`**, of a plugin of its own (`games`, in Power
   tools), lists the games installed by all the launchers found, and
   `games:/<launcher>` one launcher's. It is in the sidebar only while a
   launcher with a library is on the computer, looked for as Skwir starts
   and when its window is come back to. The plugin starts off, in
   Settings › Plugins: it reads what other programs keep for themselves,
   and not everyone plays. Off, it is offered once, in a toast, where a
   game the place would list is installed (ADR-153, 11; the user's
   choice): the libraries are read by their parts until one is found,
   and nothing of it is kept.
2. **A game is a place among entries** (ADR-032), `EntryId::place`, with
   no path: it leads to its folder, and no gesture on files reaches what is
   installed. Its row says what it is in fields core names
   (`skwir_core::games`): its launcher, its cover and wide picture (a path
   and when it changed), and, in the fields files have, when it was last
   played, how long in all and its size, so every view and every sort
   shows them.
3. **Libraries are read, never written**, on workers in the lanes of
   where they are, each file within a limit, each place a launcher may
   be in, each of Steam's folders, Heroic's stores and RetroArch's
   playlists by itself: one on a drive that does not answer leaves out
   its own games alone (those known before stay), and after 10 s what was
   found is the list until the rest comes. A folder is looked at once at
   a time, however often the place is read again or opened, so that such
   a drive holds one worker for each folder on it, two at the most where
   the drive is not the home's. A picture outside its launcher's folder,
   which may be on any drive, is looked for apart, its game listed
   meanwhile. A library damaged, or met half written, keeps what it last
   said and stays watched, and the error is said until it is read well or
   the place is read again; of a file that says one game (Steam's and
   Epic's), that game alone stays as it was. Only regular files are
   opened. SQLite is opened read-only and immutable, taking no lock, so
   that Lutris is never kept waiting; only real tables are asked, each
   cell cut to a length.
   Nothing is asked of the network: a game without a picture on the disk
   is drawn without one. The files that keep a login are not opened, but
   for one, Steam's `userdata/<account>/config/localconfig.vdf`, which
   may hold a key among the client's settings: Steam writes when a game
   was last played, and how long, and which added games are hidden,
   nowhere else. Of it two values are taken: `Software/Valve/Steam/apps`,
   each game's `LastPlayed` and `Playtime`, and
   `WebStorage/user-collections`, of which the collection `hidden`; the
   parser passes over every other section without building it, and
   nothing else of the file is kept, logged or shown.

   **A game hidden in its launcher is not listed**, where the launcher
   lets one be hidden and says so in a file:
   - Steam's own games by the collection `hidden` in
     `userdata/<account>/config/cloudstorage/cloud-storage-namespace-1.json`,
     where Steam has kept its collections on the disk since 2025; where
     that file is not there, by each game's `Hidden` in
     `7/remote/sharedconfig.vdf`, as before 2019. Between the two they
     were in the database of the browser Steam draws itself with, which
     is not read.
   - Games added to Steam by the collection `hidden` in
     `localconfig.vdf`, or by `IsHidden` in `shortcuts.vdf`, as before.
   - Heroic's by `games.hidden` in its `store/config.json`; of the rest of
     that file, its settings and the name of the account, nothing is kept.
   - Lutris' by its own category of hidden games.

   Of Bottles, RetroArch and Epic's launcher no such file is known: what
   they have installed is listed. While a file that says which are hidden
   is cut short, the list stays as it was; whole but in a form not known,
   it hides none.
4. **Followed only while shown.** The files read are watched while a pane
   shows the place and read again once they settle, 5 s apart at the
   least; nothing polls, and nothing is watched once it closes.
5. **Playing is the launcher's**, by the address it documents
   (`steam://rungameid/…`, `heroic://launch/…`, `lutris:rungameid/…`,
   Epic's) or its program's arguments (Bottles, RetroArch), each made
   from ids checked to be plain, given to the system as an argument and
   never through a shell. The game's folder is looked for first: on a
   drive not there, it says so rather than have a launcher install the
   game again; but for a game added to its launcher by hand, whose folder
   is what the user once wrote. A game RetroArch has no core chosen for is listed; Play
   says to choose one there.
6. **A place may ask for a view of its own** (`LocationProvider::view`):
   one registered `ViewRole::Place`, offered where a location names it
   and nowhere else, set over the pane's view, which is back as the pane
   goes on. The shell still names no plugin.
7. **A place may word its sorts** (`LocationProvider::criteria`): "Last
   played" is the access time's order, "Play time" the duration's, and
   the menus offer those alone. The sort chosen stays between the
   launchers' lists, as they ask one order; it goes with the place.
8. **A place may say what opening means** (`Verbs::open`): Enter and a
   double click play. What a middle click or the address does stays.
   Cut, Copy and Rename are not offered there, nor taken by their keys
   (the `opens` token of menus and keys), and their commands refuse with
   the clipboard as it was: they are of files. Properties and the preview
   show what the row says, no file being there to read.
9. **The Games view** (`games_view.rs`) is the shell's, drawn from what a
   row says: the game played last on a strip with Play, a row of those
   played recently, then every game by its cover. Its covers are read at
   about the size they are drawn (`game_art.rs`), in lanes of their own,
   one a drive, kept within 64 MiB while drawn and given back once no frame draws
   them. No launcher's logo is shipped: a cover is marked with the icon
   the desktop's own theme has of the launcher, else its name.

## Left out

- **itch**: its database holds the account's key, and its covers are not
  on the disk.
- **GOG Galaxy and Ubisoft Connect** on Windows: what they installed is
  in the registry and in files of a binary form nobody describes.
- **Steam installed outside Program Files** on Windows, which the
  registry names. Games added later on any drive are found.
- Tags, notes and collections of a launcher, but for the one of the games
  hidden.
- **What a Steam between 2019 and 2025 hid**: in a browser's database.
  Steam moves it to its file as it updates itself.

## Consequences

- Other places may ask for a view, their sorts' words and what opening
  means, with no branch in the shell.
- A launcher that changes its files shows fewer games, or none, until its
  reader follows; each reader is a file of its own with made-up libraries
  as its tests.
- A sort by when a file was last read, by its length or its size is the
  same criterion there. The one chosen for `games:` is not remembered, as
  in any location that asks an order (ADR-132).
