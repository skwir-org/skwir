# View invariants

Read this before changing a view (`crates/ui/src/views/`) or how entries
are drawn, selected and scrolled. Binding, like `AGENTS.md`. The window
around the views is in [shell.md](shell.md).

## One look per entry

- An entry looks the same in every view (`views/entry.rs`). What a view
  draws of it is read once under the lock (`Shell::look`): picture
  (`Look::picture`), highlight, name and tag chips. What it answers
  (press, click, drag of the selection, cut dimming, a dropped tag or
  files) is `behave`, with what a screen reader hears of it (its name,
  selection and `Seat`; [accessibility.md](accessibility.md)).
- **A name is drawn as a `DrawnName`** (`views/entry.rs`), wherever it
  is drawn on its own: a row, a tile, a card, a column, the Folder
  column, the preview's header, an archive's member, a drag's label, a
  map's, a menu's folder, a dialog's row, the bulk rename's preview (its
  marks moved with it, `DrawnName::marked`), a group's heading by folder
  or extension. Its bidirectional controls are shown as tags, never
  obeyed (ADR-139, 5; [words.md](words.md)): `Hello_` + U+202E +
  `gnp.js` reads `Hello_⟨RLO⟩gnp.js`, never as a picture. `Look::name` is
  one, made from the entry's name alone, so no view draws a name raw; a
  grid measures the name it draws. The name drawn, ordered by and typed
  to reach is `Entry::shown_name`: what Explorer or Finder shows a
  folder of the system's as (ADR-139, 16), else its name; a path, an
  edit, a copy, a rename and Properties take `Entry::name`. Where a name is words (a location's
  title, `App::location_title`: a tab, the trail, the window's title; a
  crumb, `Crumb::entry` and `address::crumbs`; a bookmark's or a user
  folder's place in the sidebar; a suggestion of the address naming a
  file), it is `Words::name_alone`. What is drawn
  never changes the name: operations, copies and searches take
  `Entry::name`.
- A row, a tile or a card draws its own shape around these, never its
  own copy of them. The columns view's parent folders and the folder
  under its cursor are not the pane's entries: they take only the
  picture (`icons::entry_picture`), the cut dimming, the tags' strip
  (their metadata asked for what is drawn of the kept listing,
  `Shell::request_hydrate_kept`) and an option's name and place in its
  column's list box.
- A dialog that lists items by path (the question before a permanent
  deletion, the names a plan found taken) draws each with the views'
  picture too: an `icons::Pictured`, read from the item's entry on a
  worker (`Pictured::of`; what a step makes and is not there yet, by its
  name, `Pictured::named`), its icon looked up in the window's
  `IconCache` and asked for once the rows are built. Never a glyph of
  its own for a folder or a link.
- **A group folded is known by `Group::kept_as`** (ADR-131, 2), in memory
  and where it is kept alike: never by its heading, its rank or its key,
  which move with the language and the day. A group whose rank is a date,
  or whose words Skwir says, is given a name where it is made
  (`Group::named`) unless its term tells it in every language. Folds go
  with the order they fold: a pane's own are set aside by `show_order` and
  `arrive_folds` alone.
- **A folder that is a place is drawn as its place** (issue #20), in
  every view and dialog, as its tab is: Downloads with its place's
  `folder-download`, Home with `user-home`, a drive's mount point as the
  drive, a server's as a server; where the theme or the system has no
  such icon, as a folder (`Want::Place`). The places say which folders:
  the window keeps their icons by folder (`icons::PlaceIcons`, read
  again only when the registry's places change,
  `IconCache::follow_places`), asked once per folder drawn; a place kept
  with a filter (ADR-109) names no folder, and a bookmark's plain folder
  counts after any other place's of that folder. A place's icon comes
  before a folder's own (its `.directory`'s, ADR-156), as the sidebar
  and the tabs draw it: a drive's root is the drive whatever it says of
  itself, a server's folder bookmarked a folder; the places give Home,
  the user's folders and this machine's bookmarks their own icons
  themselves. A link that is a place (a user folder on another disk) is
  drawn as its own, else a link to one as that, with its link's mark. A
  dialog's picture, read on a worker, looks its place up as it is drawn
  (`Pictured`), before its own icon. Never a list of folders or of icon
  names in a view: with the places plugin off, a folder is a folder.
- **A picture an icon names by its path** (a folder's own, ADR-156; an
  application's) is the file named, whatever its name says (one named
  without an extension, the file beside it with an icon's), read once
  whatever the sizes it is drawn at, in a job of its own in its path's
  lane (this machine's, a few at once; on a remote only where its
  thumbnails are made unasked, asked before its stat; a regular file of
  at most a preview's bytes), held drawn within the largest side an
  icon is drawn at, and drawn from memory at every size
  (`icons::Pic::Picture`, `read_picture`): never looked up as a theme's
  file, never read or decoded whole where it is drawn, never with the
  theme's icons a frame missed. A window keeps those it drew lately
  within a budget of bytes (`Pictures`), as files' own icons: one kept
  is not read again (a picture replaced meanwhile is seen once let go
  of); one let go of is given back, its rasters and textures
  (`let_go`), and read again if drawn again. One that could not be read
  (an error, a remote's rule, what decodes as no picture) is asked
  again as it is drawn after a while (`PICTURE_RETRY`), never kept as
  none for good; one with no file there, once let go of. A read no frame
  draws any more is dropped. Ask it by name (`IconCache::named`, `Want::Place`), never as a
  `Pic` made of the path.
- **One way to say each kind of thing about an entry**, in every view:
  - *What the file is* is a mark on its picture (`icons::marked`,
    `icons::Marks`), whatever the view: a link (leading nowhere, in the
    error color) or a tag's place on the bottom-right corner; on the
    bottom-left, hidden though its name does not say so
    (`Entry::hidden_unsaid`: the system's mark, Windows' attribute or a
    Mac's flag, or a hidden folder it was found in; a name starting with
    a dot says it already, so `.bashrc` is not marked); on the
    top-right, what its repository says of it (ADR-134: `Marks::vcs`,
    `icons::vcs_mark`, read from `keys::VCS`, which the pane sets from a
    `vcs::StatesProvider`'s answer, never a view): each state its own
    shape, so none is told by its color alone (a sign for a conflict, a
    dot for a change, a check for what is staged, a plus for what is
    new), a folder the strongest below it, what is ignored unmarked.
    Marks never fade.
    A hidden entry is also drawn as the user chose (`entry::HiddenLook`,
    `ui.hidden_look`, issue #46): by default its picture is dimmed under
    its marks (`Marks::dimmed`, `icons::HIDDEN_OPACITY`), its name and
    marks whole, so it never reads as faded whole; or every hidden one
    marked with the eye; or as before, the eye only where its name does
    not say it. What cut or chosen says comes first: a cut one fades
    whole and a selected one is drawn whole, neither dimmed as hidden.
  - *What it is to the view* is said by fading it whole, by `behave`:
    shown, but not wholly part of what the view holds. A cut entry, on
    its way out, at `CUT_OPACITY`; a folder shown only as the way to what
    a filter keeps (`Look::only_leads`, ADR-126, and a search's folders
    on the way, ADR-127) at `ONLY_LEADS_OPACITY`, as a file a dialog
    choosing folders cannot take (`Look::untaken`, ADR-144, 9), each said
    apart, unless it is cut or selected: what those say comes first. A
    hidden file shown is never faded whole: what it is, it says on its
    picture.
  - *What plays* (the program's `playing::NowPlaying`, whichever
    window plays it) is a round badge in the middle of its picture
    (`icons::Marks::plays`, `playing_badge`): a speaker while it plays,
    the pause bars while paused, in the accent on its own ground; a
    share of a tile's picture, the whole of a list's icon, whose glyph
    would be too small to read otherwise (`playing_side`). It is the one
    mark that acts: a click on it pauses or plays on (`player.request`),
    its press its own, the entry neither selected nor dragged. Static:
    it changes when what plays starts, pauses or changes, never with the
    position, and draws no frame of its own. Found by name, then by
    path (`Shell::plays`), so a row that is not it costs a comparison of
    names.
  - Muted ink is for what is said beside an entry (its details, counts),
    never its state. What a copy or a cut holds is said once, in the
    footer (`status-pending`), not on the entries copied.
  - What is drawn is heard: a screen reader hears each of these with the
    name ([accessibility.md](accessibility.md)).
  A new state takes the way that says what it is, never one that already
  says something else (cut and hidden both faded would read alike, as in
  Explorer).
- **An entry's tags are one strip** (`tags::strip`, fitted in prepaint
  by `elements/chips.rs`), wherever it is drawn: each tag a chip (its
  dot, then its own name), and as room shrinks the first ones chips and
  the rest dots, dots only, then fewer dots and "+N". A tag named after
  the color it wears ("Red") is a dot at every step. Shown with its tag
  beside its label (ADR-175), the tags give way first, all together
  (`ChipStrip::or_shorter`), before any chip becomes a dot. They stand in one
  order, so a tag is in the same place on every row and tile: those
  pinned to the sidebar first, in its order, then by name
  (`tags::entry_tags`). A tag the place shown says of every entry it
  lists is left out (`LocationProvider::tags_shown`: a tag's own, a
  search's `tag:` terms; on the board, a
  column's tag on its cards): only that tag exactly, never one within
  it. A dot, a "+N" and a chip whose tag is in a category say the whole
  name when pointed at.
- **A strip builds what it may draw** (`ChipStrip::new` takes builders):
  chips are built and measured in order until one passes its width,
  since none after it is drawn whole, and a "+N" is measured only for a
  step whose other parts fit. Its cost follows its width, never how
  many tags a file has: seventy tags a row once laid out seventy chips
  and sixty counts per row at each frame. Only a strip that asks for
  the width of every chip whole (`ChipStrip::natural`, the preview's
  header) builds them all.
- A file changed in place keeps its picture drawn until the new one is
  made (`ThumbCache::earlier`, ADR-163), never a placeholder between
  the two. One still being written (`keys::WRITING`, a download) is
  asked for no picture: each write moves its time, and a picture of
  half a file is none. It keeps what was drawn of it, else its icon,
  and is asked for once the watcher tells it written no more.
- A thumbnail is drawn by `backdrop::Picture::img`, sized and fitted by
  the view. One that lets its background through, whose ink (its
  luminance, weighted by opacity, read once when converted) would not
  read on `bg` (under WCAG's 3:1 for graphics) but reads on
  `picture_backdrop`, is drawn on that (`backdrop::behind`): a drawing's
  dark lines on the dark look. A colored icon reads as it is, and an
  opaque picture has no backdrop to fringe its edges. The preview's
  pictures follow the same rule (previews.md). The map frames its photos
  in its paper.
- How far a document was read is a bar along the foot of what stands for
  it (`entry::read_bar`): the row, the card, a tile's picture; from the
  side reading starts, in the selection's ink on its ground. It is asked
  of memory as the entry is read (`App::read_to`), and a screen reader
  hears it among the entry's marks (`read_said`).
- A file's own icon (an application's, a shortcut's, where the system
  draws its own) stays while drawn lately, at most `icons::OWN_KEPT`
  beyond what the last two frames drew; the window gives back the
  others' pictures when a frame begins (`icons::let_go`), from GPUI's
  asset cache and the atlas.

## Selection

- A listing says what changed through its versions: `version` for
  anything, `names_version` when entries come, go or are renamed,
  `shown_version` when whether a listed entry is shown may have changed
  (gone, hidden, renamed to a dot name, a companion's file), and
  `updated_since(version)` for the entries that arrived or changed in
  place since a version (`None` once it no longer keeps that far back).
  A pane says the same of the folders opened in place: `tree_version`
  for anything, `tree_members_version` for their entries. A cache of
  what is shown keys on the membership versions, and on `version` only
  when it reads metadata; the selection after a pump and a filter are
  tested again only for what `updated_since` names.
- An arrow or a click selects the item reached, and the selection then
  follows the cursor. Toggles, ranges and select all *pick*: the selection
  stays put.
- **The cursor's entry leaving the view** (trashed, deleted, moved away,
  hidden, filtered out) gives the cursor to the entry after it in the
  order last shown, or the one before at the end, as Dolphin and Nautilus
  do; a selection that emptied selects it, so Delete pressed again takes
  the next file. A folder closed in place takes the cursor that was
  inside it. One place does it, `Selection::retain_near`, from the order
  `Pane::order` last gave.
- **A name saved over never left the view.** An editor saves by writing a
  new file and renaming it onto the name (gedit, Kate, VS Code): the
  listing sends the name's old entry renamed to the new one
  (`ListingEvent::Renamed`), as it does a provisional id a stat corrects,
  so the row keeps its selection and the cursor. A file renamed onto the
  name from beside it is both renames. Renames that arrive together are
  followed in their order (`Selection::rekey`).
- **Only what is shown is selected.** `select` refuses a name the pane
  does not show (a dot file while hidden files are off, a name the filter
  leaves out) and lets go of an id it does not show (`Pane::is_shown`):
  Delete must never take what cannot be seen. Showing a hidden entry by
  name turns hidden files on first (`Pane::select_revealed`), and a
  selection asked of a folded group's files opens that group first
  (`Pane::open_folds_among`, ADR-131 amended): `select`, the way back
  down gone up from it, what is asked by name and what a plan put there.
  A rename followed into a folded group stays out (below).
- **What a view draws beside the listing is lent to the pane**
  (`Pane::lend`, ADR-116): shown while lent, so selected and acted on as
  any entry, but in no order. Select all, Invert selection, ranges,
  sweeps, the filter and every count read `Pane::order`, the listing's
  and its folders opened in place, and never see a lent entry; a range
  to one adds it. What the view stops drawing (fewer levels, a rescan,
  another view, another location) leaves the selection by the rule
  above. A lent entry is read by its path when selected, and again once
  lent again seen otherwise (`Loaned::seen`, `Pane::lent_to_read`,
  `Shell::sync_lent_hydration`, `App::read_lent`), never by a listing,
  what was read shown meanwhile; until then it is what the view knew of
  it, its kind exact (a pipe is never lent as a file) or not lent at
  all. Lending what is lent already changes nothing, and a reading never
  moves `Pane::lent_version`: a view lends again when it moves, and
  lending again may ask for a reading. A reading asked before an entry
  was lent again seen otherwise is not its. The selection follows a lent
  entry renamed, or a name another file took, as a listing's (paired by
  file, else by name). After a lent entry goes, nothing is selected in
  its place (ADR-116: the map reflows).
- **What the user puts somewhere is selected there.** What a plan the
  user asked puts in a folder a pane shows is selected there once it is
  done and listed, as Nautilus and Dolphin do: a new folder or file (and
  a folder of that name there already), what was pasted or dropped (the
  other pane's folder for Shift+F5 and a drop on it), an archive made or
  extracted, what was restored. Selected as it is listed, all of it once
  all is; in the pane it was asked from first. Not when the pane shows
  another location by then, or a selection was chosen meanwhile, even
  between two names listed: that one wins. What waits for its names is
  bound to the location the pane shows (`Pane::shown_lifetime`, which
  its tab's sleep does not end) and waits ten seconds at most, never
  acting after (`Reveal::due`); the time its tab is not shown, or its
  folder is held back whole (ADR-120), does not count, and it looks once
  the tab shows again. What it reads of the pane's UI is that pane's or
  nothing (`Shell::presented_ui`, `with_pane`: `None` for a pane not
  presented, never another's). A selection that only followed
  its entries (renamed, gone, no longer shown) was not chosen
  (`Selection::chosen`, not `revision`), nor is one a plan's end made
  (`Pane::select_made`, `Selection::select_followed`): two plans ended
  one after the other (two pastes, two quick Ctrl+Z) each select their
  own, the first's let go; a link followed or a path typed is chosen
  (`select_revealed`). Where it went is told by the
  executor (`Change::placed`), never read from the plan on the window's
  thread: a name taken settled (`photos (copy)`), and a folder merged
  into as itself, though its steps fill it (`Items::placed`). An undo or
  a redo the user asked is such a plan too: which one it takes back is
  known once its run begins (`work::Taken::Replays`, `Shell::replays`).
  The command hands the window the id each run will go by (`runs`,
  `Executor::undo`), and the window follows those alone
  (`finishing::ran`): two quick Ctrl+Z are each followed as it runs, an
  agent's or a script's undo never. Every id handed out is told an end:
  one that never begins (nothing to take back at its turn, cancelled
  before it) is told `ExecEvent::Finished` alone, unsaid, and let go.
  What it says (hidden files turned on) joins the plan's answer, whose
  Undo stays, said again whole as a toast of its own: timed for what it
  says now, and heard (`Shell::say_with`) (`Shell::made`).
- **What the user renames is followed into view.** A rename keeps its
  entry, and its selection, through the listing; where its new name
  sorts it, the view follows it, in the pane it was asked from alone
  (another showing the folder keeps its place), once listed and in the
  order drawn (`Shell::take_renamed`): its first, in the order, is
  brought into the middle unless one of what it renamed is wholly in view,
  and the cursor goes there (`PaneView::reveal_among`). A rename, a bulk
  rename, and their undo and redo alike: each entry is followed through
  the names it took on the way, never to a cycle's temporary one
  (`renamed_to`). Where no one chose since (`Selection::chosen`), what it
  renamed is the selection, as what a plan puts is, what was selected
  besides let go (the neighbour that stood in for a file a dot name hid,
  the file an earlier undo brought back): cursor and selection never
  part, so Delete never takes a file out of view
  (`Selection::select_followed`). A name that hides it turns hidden files
  on; one the filter or a folded group leaves out stays out, never
  selected unseen, and is said (`Pane::show_renamed`).
  A selection chosen meanwhile wins.
- Scheme moves say `follow` (`ui.cursor`, `step: follow`): they move a
  following selection and leave a picked one. `pick` is yazi's mark. A
  sweep (`select_sweep`) holds a range while the cursor moves (`sweep` in
  the key context). The standard keys use none of these. A view that
  knows the cursor's row passes it (`at` on `select`): a sweep or a range
  then changes only the rows each step crosses, over the order it last
  drew (`Selection::follow_at`).

## What waits for a paste

- The clipboard is the system's (ADR-062): Copy and Cut hand their files
  to the window (`Outcome::Files`), which puts them there as the system's
  file managers do (on Linux both families: GNOME's list, MATE's, the URI
  list and KDE's cut flag; Explorer's `CF_HDROP` and drop effect; Finder's
  file URLs, which say no cut: a Mac's files have none, and Move Item Here
  moves what was copied, ADR-062, 7), with the paths as
  text. Skwir's own clipboard keeps
  them by identity while they are there; once anything else is copied,
  here or in another application, the program forgets them, a window up
  or none (`on_clipboard_files_gone`, `clipboard_clear`), and once Skwir's own is
  empty (a cut all pasted) the window empties the system's of them.
- A paste with nothing in Skwir's own answers `WantsClipboard`; the window
  reads the system's off the UI thread, reads each file from the disk on a
  worker, and runs the paste again with them as `clipboard`, into the pane
  it was asked in. Only `file://` URIs are files (ADR-021); text is never
  taken for paths. An agent's paste never reads the user's clipboard.
- The clipboard's owner publishes it in `App::pending` (each entry by
  file and name, and whether pasting moves it); the shell snapshots it
  once per frame.
- Every view dims cut entries (`views::list::CUT_OPACITY`), and the last
  pane's footer shows the count, since the clipboard is invisible once the
  pane moves on. A click on the count forgets it (`clipboard_clear`).
  Escape does not: a cut waits through it, to be pasted where it leads
  (out of a search, [shell.md](shell.md)).

## Folders opened in place (ADR-025)

- The tree view opens folders under the one shown (`Pane::expanded`, the
  core `expand` command); their entries are selected and acted on like the
  listing's. What is opened is a location at the entry that leads there
  (`workspace::Opened`), so it works with places (a tag's) too.
- Read a pane's entries through `Pane::entry`, `Pane::path_of`,
  `Pane::location_of` and `Pane::order`, never `pane.listing` alone.
- **The Folders pane is the Tree view of a window's roots (ADR-154)**,
  its rows drawn in the sidebar at a place's size (ADR-155, 5:
  `RowSize::sidebar`, `views::list::sidebar_rows`), folders alone, read so (`OpenContext::folders_only`, honoured by the
  folder provider as it lists and as its watch tells; its `Admits` take
  no file besides), names alone. It never shows another location (the
  core refuses it, `App::open_in`). It walks down to a folder
  (`Pane::walk_to`, `advance_walks` at each pump): each folder on the way
  opened in place as the listing above has it, the last selected or
  opened; what it had open waits for a folder above it to be opened under
  the root it was under (`Pane::wait_for`, `Opened::root`). A location is
  open once in a pane, its listing kept once, each of its entries one
  row: opened at another entry (a folder under two roots, Home under
  `/`), it moves there with what is open inside it (`Pane::expand`,
  `reopen_at`), the entry it left folds, and a reveal (a walk to select)
  opens it under the deepest root, and a walk to a root's own folder (a
  place unfolded, a start's root reopened, `Under::Root`) takes it as the
  user's opening, while a walk reopening what was left open goes under
  its root and through a folder where it is; whether a row is open is
  asked of the row (`Pane::is_open_at`), never of its location. A handler
  drawn for a pane takes that pane, never the shell's at the time of the
  press (`disclosure`): the Folders pane is never the active one.
- **A folder that moves is shown where it went.** Its listing follows it
  and says so (`ListingEvent::Moved`); a path location is then reached at
  its new address (`Listing::address`, which `Pane::location` and `Kept`
  read): the folder shown in its step of the history, so a paste or a new
  folder goes there (`App::works_in`), a folder opened in place under its
  new name, with what is open inside it (`Pane::follow_moves`: a watch
  sees only its own folder move). Put in a trash, from outside one, by
  whoever put it there (Skwir, another application, a shell), its rows
  go, as a folder deleted's, and its pane says it was moved to the trash
  where it was shown; it is followed still, and brought back (an Undo,
  Restore; another program, where its watch tells: Linux) it is shown
  again where it came back to (`Shared::trashed`, `back_from_trash`), a
  refresh meanwhile opening its path anew. Brought back by a plan from a
  trash on another filesystem, a copy made anew, that copy is shown, as a
  folder moved to another volume is: an Undo means the same on every
  filesystem. A trash is told by its names
  on every system (`path_provider::in_a_trash`: freedesktop's, a Mac's,
  Windows'), a folder read by its path looked for in its volume's: on
  Windows its Recycle Bin, which a drive Windows calls fixed keeps (a USB
  disk; a stick, a card and a share keep none: there it was deleted),
  among its items by its identity, else by the bin's records of what was
  put there from where it was since it was shown (FAT and exFAT number a
  folder anew as it moves; `Shared::in_its_recycle_bin`). Moved within a
  trash, or out of it, it moved.
  A folder above it that moves, renamed or moved elsewhere on its volume,
  moves it: it is followed where it went wherever the system can tell, and
  where it cannot, it is said gone at the next read. A plan of Skwir's
  always tells, on every system and volume: it tells each folder listed at
  or below what it moved, swapped or put in the trash
  (`path_provider::told_moved`), however the two spell it: through a link
  or none (where the folder is shown, or where its system resolves it; as
  the plan names it, or the folder holding it resolved), and as its
  system compares names (`os_path::as_compared`: in any case on Windows
  and a Mac, in either Unicode form on a Mac); one read by its path is
  found where the plan says, by its identity. A watch tells a move as it
  is made, a plan as the step that made it lands, never once all its
  items moved (`Executor::follow_steps`, which the path provider alone
  follows): a folder gone from where it was (removed, or moved where it
  cannot be found), held or read by its path, while a step of Skwir's
  that may say where it went runs (one moving, renaming, swapping, putting
  in a trash or bringing back it or a folder above it), waits for that
  step, as long as it runs, before it is said gone, and is asked again as
  it ends, whatever it did (cancelled, failed; `Shared::waits_for_a_plan`,
  `Executor::steps_under_way`), looking at the steps under way before at
  what one said: a step says where it moved a folder before it is left
  out of them. A step that can say nothing of it (a deletion, one
  elsewhere) is not waited for, and no time ends a wait: the same gesture
  means one thing whatever its plan's size. One
  a plan moves to another volume (copied, then deleted where it was) is
  shown where it went, the folder made there, in its place in the history
  (`ListingEvent::Redirect`). What another
  program moves is told by a watch of the folders above
  (`watch::watch_above`): on Linux of each but the root, for its own move
  (inotify, an instance of their own, holding nothing); on Windows of each
  above the one holding it, the drive's root too, for the name of the
  folder below it on the way (a watcher of Skwir's own that reads folders'
  names alone, `watch/above.rs`, one thread for all), by its long name or
  its short (8.3) one, which a change's record may hold in its place (read
  as the watch starts, `win::short_path`), as the watch of the folder
  holding the one shown does. A folder above that
  may not be read goes unwatched; one the system stops letting be read
  (being deleted, its access taken away) is let go of at once, its handle
  closed, and the folder below asks where it is: read again, it would be
  refused again, and held, a folder deleted would stay where it was. A
  Mac's watch of the folder tells it (`FSEvents`' root watch). A folder
  held is found by its handle. One read by its path is found on a Mac and
  Windows by its number, which its
  volume is asked (`fsgetpath`; `OpenFileById`, NTFS) wherever it went on
  it; elsewhere, or where the volume keeps no map of its files' numbers (a
  server's, FAT and exFAT probably), below the first folder above it still
  there, by its identity, where it or a folder above it was renamed within
  its folder (`path_provider::moved_in`), or in its volume's trash, and
  moved anywhere else it is said gone: no watch says where. A server's
  folder another machine moves is told by no watch of this machine's on
  Linux or a Mac: it is said gone at the next read. Where a folder that
  moved went is not known (a server not answering, a folder that may not
  be looked in), or it is not watched there, it is asked again a while
  later, a few times (`path_provider::ASKED_AGAIN`). On a volume the user
  may let go of (`fs::volume::lets_go`: a removable drive, one Windows
  calls removable there, one mounted for the user, a remote), a folder is
  held by nothing between reads, so no unmount is refused because of it
  (ADR-149, amended): it is followed where a plan of Skwir's moved it,
  where its volume says it is (a Mac, Windows), or where it or a folder
  above it was renamed within its folder; moved elsewhere by another
  program it is gone. Its watch holds nothing on Linux (inotify) nor on
  macOS (FSEvents); Windows' (`ReadDirectoryChangesW`) keeps a handle on
  the folder and on the folders above it, so a drive there is held while a
  pane shows it, and let go of with them as it is to be removed (ADR-149,
  16): a folder above moved meanwhile is asked for once they are watched
  again.
- **A search laid out as a tree (ADR-127)** is the tree view's own
  (`PaneView::lays_found_out_as_tree`): the flat order stays the source
  (`Pane::flat_order`) and `Pane::order` reads the tree a worker made of
  it. Its folders on the way are lent (`Pane::is_way`), so what acts on a
  selection never takes one unseen: only naming one selects it (a click,
  an arrow, the end of a range). What passes over rows goes through
  `Pane::covered` (Select All, Invert, a range, a rubber band) or is
  given `Pane::ways` (a sweep, the neighbour a cursor goes to): it leaves
  them. Count what was found with
  `Pane::found_count`, never the order's length. Folding is local to the
  tree (`Pane::fold`): nothing is opened.
- Only a view that says `opens_in_place` keeps them open; the shell
  closes them under any other.
- The columns view's columns are a folder's parents or the places of a
  location's trail (`PaneView::kept_locations` is given the trail): as
  many as fit in the pane, three at least (`strip::StripState::fits`,
  the strip's prepaint asking a frame when it changes). They are one
  width, the folder shown's 1.25 times it (ADR-160), laid out in the
  strip's prepaint, never from a size measured in `render`
  (`elements::strip`), as Finder's stand: followed to its end, the
  strip shows as many whole columns as fit, the first starting at its
  edge, and the last, the folder under the cursor, takes what is left to
  the other edge, never narrower than a column while one above is out of
  view (`strip::math::Widths`). With no folder under the cursor (a file,
  nothing, several entries selected), the folder shown's takes its room,
  the columns before it where they were; with no room for a column of
  it, the folder shown's takes it too. The strip draws the lines between its columns
  (`Strip::lines`), never one at its edges nor before a column with no
  width. Wider than the pane, they scroll
  sideways, and follow their end while they are at it
  (`columns::follow_end`): a folder opened lands there, and the folder
  shown stays in view as the pane narrows. Scrolled away, they stay
  where they were put.
- A divider is the right edge of the column before its line (mirrored,
  its left), as Finder's: the line and 3 px before it, in that column's
  end margin, where its scroll bar stands off them
  (`Scrollbar::off_end`), placed by the strip (`Strip::dividers`) on
  every line inside it: none at the strip's edges, none after the last
  column. The column after keeps its whole start margin for a band.
  Dragged, it moves that column's right edge, right widening every
  column, left narrowing them, the column keeping its start meanwhile
  (`Strip::anchor`, counted back from the folder shown's, which folders
  listed above meanwhile do not move) and the last filling what is left
  to the edge; let go, the strip goes back to its end, where a column
  may come into view or leave it. The width is kept at 100 % in
  `Shell::columns_width`, remembered with the window's shape; a double
  click gives back the width the view ships with, and so does Reset
  column widths (`ui.columns_reset`, in the palette), which needs no
  divider.
- The columns are never wider than leaves a column on each side of the
  folder shown's (`strip::math::widest`, the strip a third and a quarter
  of it), unless that is narrower than the width the view ships with
  (`Strip::least`): a divider stops there, and a pane made narrower
  narrows them, the width kept coming back once it is wider. So a
  divider always stands inside the strip, where it can be dragged back.
- After the pane's column comes the folder under the cursor (yazi's
  preview of it, Finder's next column), there from the moment the cursor
  is on a folder, empty until it has rested there; on a file, or with
  several entries selected (a band, Shift, Ctrl), the folder shown's
  column takes its room (ADR-160). It
  is listed once the cursor has rested on it (`columns::SETTLE`), so a
  key held down lists none of the folders it passes, and it is a kept
  location: going into it adopts its listing. The folder just left going
  up keeps its listing for it, never listed again.
  - Right goes into it and never opens a file (Enter does); arriving from
    it (Right, Open, a double click), the first entry is selected once
    listed, unless something was meanwhile: in the window's sync, before
    the files are taken in (`PaneView::lands`), so the folder and its
    preview change together (ADR-163), never from `render`, a frame
    late. While the files of the folder left are drawn, so are the
    columns they were drawn in (`ListState::drawn_at`), the folder under
    the cursor beside them. Left is
    `up`, the folder left selected, its group opened where the pane folds
    it, so its column stays. On a heading the keys stop on, Left
    folds it and Right opens it, as in the list (ADR-131, 1).
  - A click on a folder selects it, and its column follows. A press in
    that column goes into it, the row pressed selected there (`navigate`
    with `select`). A press in a column above goes where a folder or a
    place leads; on a file it goes up to that column's folder, the file
    selected there, as in Finder: the preview shows only the pane's
    selection, so a file pressed anywhere becomes the pane's.
- A hydration is remembered by the listing that holds the entry
  (`Pane::listing_of`), so an entry moved between opened folders is asked
  for again.
- **The board** (`views/board.rs`) opens every folder or place of the one
  shown, at most `MAX_COLUMNS`, as columns of cards after a column for
  what the place holds itself. A card is an entry (`views::entry`); one
  dragged to another column is dropped on that folder or place
  (`Shell::drop_on_place`, told where it came from, so a tag's drop takes
  the old tag). An emptied column stays, to take cards back. Its keys move
  in the pane's order (`PaneView::nav_delta`), so Shift extends.
  It asks for its columns once for each state of what is open
  (`Pane::expanded_version`): another view closes them (`Shell::sync`,
  the tree's Left), and coming back the board asks again.
  Grouped (ADR-131, 3), its columns are the pane's groups in their
  order, each its entries in the sort's (`BoardView::group_columns`, made
  again only when the order or its spans change), every group's cards
  there, a folded one's too (the board draws no heading to open it
  again, so nothing is folded away under it), at most `MAX_COLUMNS`:
  past them, the last column
  holds the cards of every group left, in order, and says how many
  groups it holds ("15 more groups"), so no card goes unseen and no frame
  lays out thousands of columns (a search grouped by Folder). A card
  dragged to another column does nothing (a group is what a file is, not
  where), and the folders it had opened in place are closed once, their
  files being in no group. What arrives is placed among each column's
  cards once per placement (`ListState::rows`' key, the columns drawn),
  in one pass over it, never per frame; Left and Right go past a column
  with neither a card nor an entry.

## Rubber band

- `elements/marquee.rs` sits over a view's scroll area: it reads its
  bounds in prepaint, converts the pointer to content coordinates with the
  scroll offset, and asks pure, tested geometry (a view's `Geometry`)
  which entries a rectangle covers.
- Its release listener is registered every frame: a quick click releases
  before the repaint that would register it.
- Ctrl toggles, Shift adds (`marquee::BandMode`), read as the band is
  pressed, never while it is drawn. With no key, what the band covers
  is the selection; with Shift alone it is added to what was selected;
  with Ctrl (Cmd on a Mac), Shift held too or not, it is toggled, as
  Ctrl+click toggles one entry: what was selected is taken out while
  the band covers it, the rest selected, as Dolphin's, Qt's and
  Windows' bands do. What the band leaves goes back to what it was
  before it. The cursor goes to the last entry covered, taken out or
  not (`select`'s `cursor`), and stays where it is while the band
  covers none.
- A band being drawn sends what changed since its last move (`select`
  with mode `change`: `ids` added, `removed` taken out, typed through
  `Shell::run_args`), never the whole selection again; what was
  selected before it began is taken out only by a band that toggles,
  and only the ids added are checked against what the pane shows. The
  release settles it once, what is kept of what was selected first,
  then what the band selected, in the order shown (`band_change`,
  `band_settled`).
- **Every view keeps room that is the folder's**, however full it is
  (issue #26): a band begins there, a right press opens the folder's own
  menu (New Folder, Paste: the way to them "in sight", `shell.md`) and a
  drop lands in the folder. The grid has its gutters and margins
  (`Slots`); the list has a margin at each side of its rows
  (`views::list::margins`: at their end past the scroll bar's gutter,
  which a long folder always holds), inside which stand its rows, their
  headings, the heading pinned over them and the header's columns. Its
  rows are hit only across what they hold (`Geometry::Rows::across`), and
  a band begun beside them selects them once it reaches them. The columns
  view keeps the list's margin at the start of each column's rows and,
  at their end, its scroll bar's gutter and the divider before it
  (`columns::END`), about as much room on each side as Finder keeps. In every column a band begins in that margin or under
  the rows. In the folder shown's it selects as the list's does, a right
  press there opens its menu and a drop lands in it. A column beside it
  is another folder: a band there selects nothing while drawn, only
  shows what it covers (`marquee::Elsewhere`), and let go over entries,
  the pane goes to that folder (its listing adopted as it stands) and
  selects them, as a press on a file there goes to it; let go over
  nothing, or a press alone, changes nothing. A right press there opens
  nothing (not the menu of the folder shown, which would act elsewhere),
  on a row or beside them, and a drop lands in that column's folder. The
  Folders pane, the sidebar's tree, keeps none.

## Grid

- A tile is what the pointer can hit: the picture standing on the bottom
  of its box, the name right under it, up to three lines.
- An icon fills its box like a square thumbnail (`GridView::icon`). A
  thumbnail is given its fitted size (`grid::fitted`), never `max_w` and
  `max_h` alone: gpui keeps the aspect ratio over `max_h`, and a portrait
  overlapped the name above.
- Tiles sit in slots (`elements/uniform_grid.rs::math::Slots`): tile plus
  least gutter; spare width widens gutters up to a cap, the rest becomes
  margins. The grid and the rubber band use the same `Slots`, so a press in
  a gutter or under a short name starts a band.
- Columns are uniform; a row is as tall as its longest name needs. A tile
  keeps its own height in a taller row, hanging from the top, so its
  highlight and hit area hug it.
- `GridView::measure` counts each name's lines with the text system's
  line wrapper when the order drawn changes (its identity: arrivals count
  once placed in it, and a name changed in place sorts again), or the
  zoom, the font or the files' text size; never per frame, per batch of arrivals or per batch
  of metadata. The label is clamped to that count, so a disagreement
  costs an ellipsis, not an overlap.
- A tile's height is its name's and the captions chosen, never what its
  metadata holds: an entry's tags or details arriving never move a row.
  Its tags are a strip over the picture's top edge, as wide as the
  picture (`tags::StripOn::Picture`), its chips opaque so they read on
  any picture; names from the 128 px step (`tags::NAMED_FROM`), dots
  below.
- **Captions** (`grid::CAPTIONS`, `ui.grid_caption_*`, off until chosen
  in Settings or the View menu's Under names, a submenu beside its row,
  as Sort by's, listing them in the sort's order and groups): a line
  under every name
  for each one chosen that applies here (`Shell::caption_applies`, as
  the list's columns apply), said or blank, the same lines on every
  tile; `GridView::tile_height` counts them, `measure` still counts only
  names. The tags as a caption leave the picture to itself. A detail is
  read as the list reads its rows (`Shell::rows_showing`).
- Fill thumbnails (`ui.grid_fill`) crops pictures to the box.
- A folder's tile shows its cover (ADR-177), asked as a file's picture
  is (`Shell::thumb_or_cover`) and made by the thumbnails plugin, never
  by the grid: a folder with an icon of its own keeps it, and one whose
  cover is on its way, or has none, its icon, never a placeholder. A
  cover is framed, smaller by the frame (`grid::COVER_FRAME`), the
  folder's icon small at its corner, so it is never taken for a picture
  file. The list, the columns and the board ask `Shell::thumb`, which
  makes no cover.

## Names and zoom

- A name too long keeps both ends (`text_ellipsis_middle`), in every view:
  the extension tells files apart. A grid label clamped to several lines
  keeps its first lines whole and its end on the last (vendored patch 0037).
- **A name on several lines breaks where it reads best**
  (`name_lines::broken`), in the grid and under a drag's icon alike: as
  many lines as gpui's wrapper gives it (`GridView::measure` counts them,
  and the rows keep their heights), balanced, each break costing what it
  reads like (nothing at a space or before the extension, little after a
  separator, any punctuation or symbol as Dolphin has them, or at a
  change from letters to digits or into a capital, more in the middle of
  a word, most before a separator or an apostrophe, which holds `l'été`
  together), the extension never split; a line ends only between two
  grapheme clusters, each priced by what it starts with, so an accent
  typed apart, a virama or a Hangul jamo goes with what it follows;
  drawn with those breaks as newlines. Widths are the
  wrapper's own (`layout_width`, kept per font and size) less a pixel,
  so gpui wraps nothing more; a name broken is kept, and a frame looks
  it up. One its lines cannot hold, or holding a newline of its own, is
  left to gpui. The search stays linear in the name times a line's
  length (it stops at a line too wide).
- Ctrl+wheel, and a pinch by steps (`PinchTurn`), zoom through a
  capture-phase listener
  (`elements::zoom_wheel`, `Zoomed::View`: grid, list, columns and Usage;
  previews.md for the panel), keeping the first visible item in place;
  zoom keys keep the cursor in view (a scroll they ask survives the
  anchor). `Zoomed::View` names the pane it was drawn for: the wheel
  zooms the view under the pointer, active or not. The grid's tiles are
  one size, the rows of the list, the tree and the columns another they
  share, Usage's levels a third. Keys come from `keymap::ZOOM_KEYS`.
- A wheel listener asks `Hitbox::should_handle_scroll`, not `is_hovered`.
- An absolute overlay states its `top` and `left`, or it is laid out after
  its siblings, below the area it should cover.

## Text size (ADR-117)

- A pane's view is drawn in the files' rem (`elements::rem`, from
  `Theme::sizes`, the Files text size), where the named sizes
  (`sizes::TextSizes`) are the files': a name is Body in every view (the
  list's rows, the grid's labels, the board's cards), a detail, a
  column's header and a caption Small. A grid label is a name: never
  smaller than the list's. Text a view's element paints itself (Usage's
  map) takes the same sizes from the rem in force (`sizes::painted`),
  and the lengths around it grow with it.
- A length that holds text is written at 100 % and drawn at the files'
  scale, in whole pixels (`sizes::Scale`): a row (`list::row_height`),
  a grid label's line and least width, a caption's line, a column's and
  a card's size, the gaps between details. Read from the theme in
  `render` (`list::files_scale`), from the rem in an element.
- Pictures and icons keep the zoom's size: a row is its text's height or
  its icon's and margin, whichever is taller; a grid label is the
  picture's width or the least a name needs at its size.
- A column's width is kept at 100 % (`Session::column_widths`), dragged
  at any size: a width dragged is divided by the scale.

## List columns

- One table (`views::list::COLUMNS`: setting, label, sort, width,
  alignment) feeds the header, rows, the header's menu, the View menu's
  sorts and Settings. A column that applies only somewhere says where
  (`Shell::column_applies`).
- **What sorts, shows** (ADR-130, amended 2026-11-12): every criterion the
  pane sorts by is a column and a caption under the grid's names, but the
  name and its extension, and the tags, which a row shows by the name.
  A new `SortKey` gets its `Detail`. A row says each detail it is asked
  for once (`RowData::said`, built by `Shell::rows_showing`), read by the
  list's cells and the grid's captions alike. What is read on demand
  (Taken, Dimensions, Duration: `keys::READ_ON_DEMAND`) is read for the
  pane's files while its view shows it (`Shell::fields_shown`,
  `App::show_fields`), as a sort by it reads it, and shown only while a
  plugin reads it. A type's kind is read with its name, on a worker
  (`TypeNames::kind`); an owner by name from the system's table, by
  number where it has none. The Git column (`Detail::Vcs`, ADR-134) is
  offered wherever a version control provider is, in a folder, not only
  once a repository answered: a column that came as the answer did
  would move the others a moment after the folder showed. It says a
  file's state ("Changed"), and of a folder what it holds ("Holds
  changes"), as a screen reader hears the entry and the grid's caption
  writes it.
- Name and detail columns sit in one wrapping flex line one row tall
  (`views/list.rs::line`, shared by header and rows): columns drop whole,
  last first, and the name, the only child that grows, takes the room.
- The tags' strip takes what the name leaves; the name never gives way
  to it.
- Where files come from many folders (a search, a tag, the shelf,
  Recent), the Folder column comes first among details and goes last, its
  full path in the tooltip. Show in Folder (`show_in_folder`, Ctrl+Alt+O)
  goes there with the file selected. Where a search says its hits note
  where they matched (`Trail::matches`, ADR-178), or one of them did
  (`Listing::says_matches`, ADR-186), the Matched column
  comes next ("Page 87 · 2 more", said by `fields::Matched::words` in
  the list, the grid's captions and anywhere else alike) and sorts and
  groups by the part (`SortKey::Matched`, not among `SortKey::ALL`: no
  other place offers it).
- Columns are chosen in the header's menu (`Shell::open_column_menu`),
  through `settings.apply`, so it never disagrees with Settings.
- **Folders first and where hidden files go** (`location::Arranged`:
  `SortSpec::folders_first`, `SortSpec::hidden_place`, issue #45) are a
  folder's where it remembers its order (ADR-132, 10), else never a
  pane's: the user's settings (`location::FOLDERS_FIRST`,
  `location::HIDDEN_PLACE`) in their windows, the dialogs' own in the
  windows answering other programs' dialogs (ADR-145). They are fields
  of `SortSpec`, so every order, cache and sort job keys on them; the
  workspace gives each pane the arrangement it is given
  (`Pane::set_arranged`, from `Workspace::push_pane` and
  `set_arranged`), which the pane shows unless the folder shown says
  otherwise (`Pane::sort_with`). The View menu's rows run `sort` with
  `folders_first` or `hidden_place`, which sets what the folder
  remembers where it remembers its order, else the settings
  (`settings.apply`) in a window of the user's and the dialogs' own in
  a dialog's. Where hidden files go is compared before the value, after
  whether it is a folder (`SortKeyOf::tier`): first or last whatever the
  sort and its direction, within folders and within files while folders
  come first, a name the system hides with the dot names
  (`Entry::is_hidden`). Off, folders and
  files are sorted together. A key a folder has none of
  (`SortKey::applies_to`: its size, which is not its files') sorts it as
  none, below every value, and nothing waits for it to be read. Orders
  that are no pane's sort (the address's completions, an archive's tree,
  Usage) keep folders first.
- **Dialogs list files their own way** (ADR-145): a dialog's window
  opens marked so (`App::open_dialog_window`), in the order the last
  dialog was left in (`Workspace::dialog_order`, `core.chooser_order`:
  the sort, the groups, hidden files, folders first; until one was, the
  user's window used last's), and what a folder remembers there is the
  dialogs' (`core.chooser_orders`), apart from what it remembers in the
  user's windows (`Workspace::orders(dialogs)`, `orders_for`, every
  lookup by the pane it is for). Both follow what a plan moves.
- **A window Skwir opens itself starts in the last order** (ADR-130,
  11, amended): the one the workspace starts with (`orders::register`,
  `Workspace::start_in`, before anything is listed), one for a folder
  another program opens (`App::open_window`, ADR-122) and the one taking
  the place of the last dialog or viewer (`App::close_window_apart`)
  start in the own order of the pane last changed in one of the user's
  windows (`Workspace::window_order`, `core.window_order`: the sort, the
  groups, hidden files), its folders first the user's, while
  `core.new_windows_keep_order` holds; off, a new pane's. What the user
  chooses of a pane's order is noted for the next window of its kind
  where it changed the pane's own (`start_order_anew`, its own read
  before, `own_order`: a dialog's for the dialogs, one of the user's for
  theirs), by the commands that choose it alone (`sort`, `group`,
  `toggle_hidden`, `show_companions`): never a change a folder that
  remembers its order, or a location that asks its own, takes (the
  pane's own set aside), nor the Folders pane's, nor hidden files turned
  on by themselves to show what was made or renamed under a hidden name
  (`show_hidden_among`, `show_renamed`), which shows them in that pane
  alone. A window opened from a pane (`App::new_window`: New Window,
  Open in New Window) takes that pane's own order whatever the switch
  says, and the windows left, reopened, each their own.
- **A folder that remembers its order** (ADR-132) is shown in it in every
  pane: `Pane::sort` is what is shown, the pane's own set aside in
  `Pane::own` meanwhile (`show_order`, from `App::open_in` alone), and
  what is kept of a pane (its tab, a tab opened from it) is
  `Pane::own_sort`, never `sort`; the pane's own keeps no arrangement
  (`Order::sorted`), which it takes as given when it comes back. A
  change of the sort, the groups, folders first or where hidden files go
  made where it remembers is the folder's (`Workspace::remember_order`,
  every pane showing it told). Its record is looked up in memory before
  the folder opens, so it is read for that order from the first listing.
  Each column beside the pane is in its own folder's order
  (`Pane::kept_sorting`: the one it remembers, else the pane's own),
  never the pane's `sort`, with keys of its own where the pane's do not
  answer it. The view it remembers (a list or a grid,
  `ViewSpec::remembered`) is the shell's to show (`PaneUi::own_view`),
  only while the pane's own is one of those: a pane in the columns, the
  tree or a lens is never moved out of it by a folder. A lens is shown
  over the pane's own, never in its place (`PaneUi::own_under_lens`):
  the list or grid left for it is still the pane's own when a view is
  chosen from it, as it would be from that view.
- **A location may ask an order where nothing remembers one**
  (`LocationProvider::order`: a search by meaning's, by `SortKey::Score`,
  best first). It is shown as a remembered order is, from the first
  listing (`App::open_in`, `Pane::show_located`), the pane's own set
  aside, but never remembered (`keeps_order` is false): a sort chosen
  there is the pane's while it shows it and is written nowhere, and the
  pane's own comes back once the pane goes elsewhere. `SortKey::Score`
  is not among `ALL`: Sort by offers it only where the shown location
  asks it (`Shell::sort_keys`), and Group by never does.
- **A folder comes read for an order that reads it** (ADR-120,
  amended): a pane sorted or grouped by what a stat or the metadata
  providers say (`SortSpec::needs`: what a stat gives, or the providers'
  pass too, `location::Needs`) opens its locations saying so
  (`OpenContext::reads`, from `App::open_in` and `open_for`), and the
  folder provider reads every entry that far (a stat alone, or
  `hydrate`, its names all known) before its listing completes: the folder appears in its order
  and its groups at once, never every file in one group, then moved. A
  provider that cannot leaves it to the reading the listing asks once
  whole, as an order chosen while a folder is shown does (ADR-121,
  amended: `Listing::reading_wanted`, asked by `Pane::jobs_wanted`): the
  order before stays shown, what moves in it is left where it was, and
  once everything is read the order is made whole on a worker, never
  placed batch by batch; the footer says "Reading… N of M" past 200 ms.
  The shell asks no reading of a whole pane.
- **The sort and the groups take one list of criteria** (ADR-130,
  `SortKey::ALL`), offered where they apply (`Shell::sort_keys`,
  `group_keys`: Rating while ratings are kept, Deleted in the trash,
  Folder where files come from many folders, what only the sorter reads
  while there is one, Group by only then; Taken, Dimensions and
  Duration while a provider reads their field, ADR-131). By Folder, the
  sort asks the pane's location where each entry is
  (`grouping::Folders`, made by `Pane::sorting` from
  `OpenLocation::path_of`, which answers from memory), only while it
  sorts or groups by it, and keys are asked with
  it (`grouping::Of`); a file of the trash is where it was put there
  from, as the column says. A
  criterion chosen starts in its natural direction
  (`SortKey::starts_ascending`), the header's click included; chosen again,
  it turns. A direction reverses its criterion, never the names: ties
  are A to Z either way. What has none (a date, a rating, tags, an
  extension, a folder's size) is the lowest.
- **A criterion read on demand** (ADR-131, 4: `SortKey::field`, Taken,
  Dimensions, Duration) is a field (`App::fields`), never read for
  every listing: sorted or grouped by one, the pump asks it of the
  entries the pane's order holds that may have it, its own listing's and
  those of the folders it opened in place (`Pane::fields_to_read`: each
  listing once whole, then what came or changed since
  (`Listing::updated_since`), every entry again only when the fields, a
  file (`fields_version`) or the providers changed; never per row), read
  on a worker in their lane, in batches, and the answers, a value or the
  none the file says, are the listing's (`Pane::take_fields`,
  `Listing::set_fields`), placed as they come, each only while its file
  is the one read (its identity). An answer not given (no provider, a
  read that failed: `Fields::answer_all`) leaves the field unknown, asked
  again once the providers change: never a none kept for good. What is
  not read yet waits after the rest
  (`SortKey::waits`). The listing keeps what was read while the entry's
  size and modification time are the same (`keys::READ_ON_DEMAND`), so a
  hydration does not drop it. No view reads a file to sort it.
- **The group comes first in the order** (`SortSpec::group`), so each is
  one run of it; folders first acts within each group, and a group of
  only folders comes first while it is on, whatever the groups' direction.
  Same as sort is the sort criterion's groups in its direction. Where
  each group starts is the listing's (`Listing::spans_shown`, from the
  order's ranks) mapped onto what the pane shows (`Pane::groups`): never
  asked of the keys again per row.
- **A heading is a row, never an entry** (ADR-130, 9): a view that draws
  groups keeps one map from its rows to positions in the order
  (`views::groups::RowMap`, made with `ListState::sorted` from
  `Pane::groups`, a search among the groups for every question, never a
  walk of the rows). Drawing, scrolling and the pointer work in rows; the
  cursor, ranges, Select All, the rubber band's selection and a screen
  reader's position and count in positions, as when nothing is grouped.
  A view asked to scroll to a position turns it into a row where it
  draws (`ListView::asked`), with the rows as they are then. A heading
  is a row as tall as an entry, a chevron at its start, its label Body
  and semibold as the names it heads (their lines, 1.2 times the text),
  its count beside it Small and muted, a line above it but the first;
  the one at the top is
  pinned (`groups::Pinned`, a decoration of the list, computed after it
  scrolled), on the files' ground it paints over what scrolls under it,
  and lit under the pointer on that ground (`groups::acting` given it:
  `ground.blend(hover)`), never by the translucent `hover` alone, which
  would let through what is under it; pushed up by the next, and a row
  brought into view from above stops below it; a group no file is in
  yet's is pinned as theirs are (`RowMap::drawn_at`,
  `groups::pinned_fresh`). Where its own row is
  not drawn, the pinned heading is the one a screen reader hears, and
  the keyboard's menu hangs from it while the keys are on it. The tree
  groups its top level: a folder opened
  in place keeps its entries under it, in its group, whose heading
  counts its own (`Span::count`). The columns view (ADR-131, amended
  2026-12-06) draws them in every column: the folder shown's is the
  pane's rows as the list draws, scrolls and keys them
  (`views::list::PaneRows`, which the list and the tree are too, so none
  lacks what another has), drawn compact; each column beside it heads
  its own folder's groups, in its own order (`Listing::spans_shown` for
  `Pane::kept_sorting`), the one at its top pinned
  (`groups::Acts::Beside`), with no chevron and no key stop: a press
  there takes the pane to that folder with the group selected, as a band
  let go over its files does (`groups::going`, `Shell::go_selecting`),
  and the right button opens nothing. Usage and the map draw no
  headings; the board, grouped, makes each group a column (above).
- **Small groups may share a line** in the grid grouped by folder, where
  the user turns it on (`ui.grid_pack_folders`, #70): groups that fit
  beside one another, in order, each under its own heading, which says
  the folder's own name (`Group::short`, from the group, never taken
  apart from what its heading says). A group takes the columns of what
  it draws, a folded one those of what it holds (`RowMap::tile_widths`),
  so a fold or an unfold moves no heading of its line; one wider than
  what is left, or holding nothing yet, ends the line. A tile there is
  placed, found under a point and stepped to by its column in its group
  (`Slots::column_of`, `tile_in`, `nearest_in`), never by its place
  among the line's tiles. The keys keep to the lines drawn: Down from a
  group's last row, or from a folded heading of the line, stops on the
  heading under that column; Up from a heading of the line goes to what
  is drawn over it (`Slots::over_heading`).
- **What arrives is a row, never an entry** (ADR-135): what plans bring
  into the pane's folder and has not landed (`ListState::arriving`,
  from `Executor::arriving_in` at each sync, once it lasted
  `work::SHOWN_AFTER`) is placed in the same map, where it will land
  (`Pane::stands`, then `RowMap::arriving`: before the entry it goes
  before, in its group), and so is never a position: the cursor, ranges,
  Select All, the rubber band and a screen reader's count pass it over,
  and the arrows go past it (`heading_nav`, `GridView::tile_step`). A
  grid's tiles are its entries and what arrives (`RowMap::at_tile`,
  `tile_of`, `tile_lens`); what the grid is asked in positions (scroll
  to, an anchor, the band, Up and Down) it turns into tiles with the
  rows it last drew (`GridView::drawn`). What arrives is placed again
  only when the order, its groups or what arrives change, never because
  the listing's version moved (metadata read): each item is keyed once
  for how the pane shows it (`Pane::keying`, `Pane::keyed`,
  `ListState::arriving_keys`), then placed by a search among the order's
  ranks (`Listing::stand`), no key made again; one gone (landed,
  cancelled) leaves its row, the others where they were. Otherwise a
  sync takes how far each has come, the executor telling each plan's
  items under its meter's locks, nothing copied
  (`Executor::arriving_in`, `Meter::steps_read`). What landed is drawn
  whole until its folder lists it (`Arrives::Landed`), `LANDED_SHOWN` at
  most, its plan ended meanwhile or not: its row and its entry's follow
  each other with no gap; listed, nothing of it is drawn. It is drawn by `views::arriving`
  (dimmed at `OPACITY`, its tint stopping `SHORT` of the end, its pill)
  and answers its own press (Activity, never a selection). What arrives
  in a folder opened in place is placed among that folder's entries, a
  level deeper, in its group (`ListState::arriving_depth`). The board
  keeps a `RowMap` for each column, its cards and what arrives among them
  (in the folder's column, or its group's); the columns view the pane's
  own for the folder shown's column, and one for each column beside it,
  placed in its folder's own order and groups (`side_arriving`), in the
  group it will be in or under a heading of its own, as the pane places
  its own (`groups::place_in_group`). An entry already listed under its name
  (`ListState::arriving_on`) is drawn as itself with the tint and the
  pill; one another program writes (`Look::writing`, `keys::WRITING`) with
  a "writing" pill, in every view (a board's cards, the columns beside the
  pane's too), and heard (`entry::writing_said`).
- **A pill says where it is drawn** (`arriving::PillOn`), as a tag's
  strip does. Beside a name (`Row`: a row, a card, a column's row) it is
  outlined on the row's ground, one of the theme's, in the muted ink, or
  the selection's ink where chosen. At a tile's corner (`Picture`), where
  a picture may lie whatever the tile shows (a thumbnail of any kind, a
  mosaic, an icon drawn as large as the tile), it stands on a ground of
  its own, `Theme::over_picture`, in `text`: `bg` as see-through as lets
  `text` read at its ratio over black and over white alike, so over any
  picture; never no ground, whose ink reads only on the theme's. What
  else is drawn over a picture is opaque (a tag's chip, a mark).
- **A group no file is in yet** (ADR-135, amended) is a heading of its
  own (`Row::Fresh`, `RowMap::fresh`), placed where the group stands
  among the pane's (`Pane::fresh_before`), what arrives in it under it:
  never one of the pane's groups, so a heading's number is always the
  core's (`group_fold`, `ui.select_group`), never a key stop, nothing to
  fold or select, dimmed, "arriving" where a count is. A grid's lines are
  its groups in the order drawn (`RowMap::drawn`, `Drawn`), which the
  grid's heading maker turns back into one of the pane's or a fresh one.
- **A heading is a key stop** (ADR-131, 1; `list::HeadingStop`, the
  window's, never the core's): Up from a group's first entry and Down
  from the group before's last stop on its heading, drawn with the
  cursor's ring (`groups::ring`), the cursor left where it was and its
  ring not drawn; Up and Down from it go on to the entries, Shift and
  Ctrl with the arrows go from entry to entry as before. On it, Enter
  and Space select its group, Left folds it, Right unfolds it, the Menu
  key and Shift+F10 open its menu (`Shell::heading_command`, before
  the keymap's command). The stop knows its group by its place and by
  itself, found again as the order changes, and lets go as soon as the
  core's cursor moves any other way (a press, a command, a name typed):
  each sync compares it with the cursor the stop was made at. A command
  run from the heading (its group selected, folded) keeps it.
- **A group folds** (ADR-131, 2; `group_fold`, `Pane::fold_groups`):
  its entries leave the pane's order (`Pane::is_shown`, as a closed
  folder's in the tree), so the keys, Select All, a range and what
  commands act on pass them over, and what was selected of them is let
  go; its span holds no entry (`len` 0) and keeps its count, so its
  heading stays. Folds are the pane's, keyed by the group's rank and key
  (`FoldKey`), kept while it is grouped by the same criterion in either
  direction, forgotten when it is grouped by another; a fold bumps the
  pane's order (`folds_version`), and every map from rows to positions
  (`RowMap`, the grid's lines) holds a heading with no entries. Folds
  take files out only under a view that draws the headings, the way
  back to them (`PaneView::draws_headings`: the list, the tree, the
  grid, the columns; told by the shell's sync, `App::set_folds_drawn`):
  under the board, Usage or the map every file stays shown, the folds
  kept for when headings are drawn again. The footer counts what folded
  groups hold among the items, as their headings count them, and says
  how many are folded ("40 folded", `ListState::listed`,
  `Pane::order_unfolded`); what the files weigh weighs them too. Every
  group folded, the view draws their headings alone, the way back to the
  files: never an empty folder's placeholder (`placeholder::of` asks
  `RowMap::grouped`), and Up and Down, with no entry to be on, stop on the
  first heading or the last. A page that lands below the last entry (a
  folded group's heading, what arrives after every entry) goes to the last
  (`RowMap::entry_near`). A fold or an unfold, wherever it is asked (a
  heading, its menu, the palette), keeps the view on what was at its very
  top, the line drawn there under the pinned heading or not: a heading by
  its group, at the top; an entry where it is now, as far into its row
  or, one folded away, its group's heading at the top (`RowMap::kept_row`,
  `GridView::keep_top` with `Slots::top`), never what slid under the
  same pixels or took the same tile's number. A folded group's heading
  has no entry, and is followed by the next heading: never tell a
  heading by the entry after it where its rows change, and where they do
  not (a tab come back, a grid reflowed), tell it by that entry and a
  distance counting every row between (`RowMap::anchor`,
  `Slots::anchor`), so a view at the first of several stays there.
- **A heading acts** (ADR-130, 12, `groups::acting`): lit where the
  pointer is; a press selects what it counts (`ui.select_group`, its own
  entries in the tree; with Ctrl, beside what is selected), from the first
  to the last as a band would, the view left where it is; the right button
  opens its menu (`Shell::open_group_menu`): Select these (not while
  folded), Show only these where a query term keeps the group's files,
  the filter narrowed by it (`query.filter`'s `also`: the reader of the
  filter's words keeps the term besides them, each part still holding;
  the shell writes no query text), Fold or Unfold, Fold the others, and
  Unfold
  all while one is folded. Its chevron folds and unfolds; a press beside
  it selects, then stops the keys on the heading. The pinned heading
  does the same, and its pane is made the active one as an entry's press
  makes it. `ui.select_group` without a group
  selects the cursor's: the palette's way to it.
- **The grid is lines** (`uniform_grid::math::Slots`): rows of tiles and,
  where groups are drawn, each group's heading before its rows, a group
  starting a row of its own; a tile's line is found by a search. The
  element draws the headings as wide as the grid and the one at the top
  pinned, in its prepaint (`GridGroups`, `Slots::pinned_at`); a heading's
  words begin where the first column's pictures do. Up and Down go to
  the tile drawn over or under (`Slots::above`, `below`): its column in
  the next row, or the last of a shorter row, stopping on a heading
  between as the list does, and a heading the keys stop on, folded or
  not, is brought into view (`UniformGridScrollHandle::scroll_to_heading`,
  `Slots::offset_for_heading`; the list's `Asked::Row`); a page from a
  heading goes from the tile under it, or the one before it. What a
  reflow keeps (`Slots::anchor`) is the tile under the pinned heading,
  so a grid at its top stays there when it is grouped. The rubber band
  hit-tests the same lines, and begins on no heading, the pinned one
  included (`Geometry::Cells::pinned`).
- **What changed is placed, never merged rank by rank**
  (`Listing::place`): a hydrated batch in a big folder is a thousand
  entries among a hundred thousand, a hundred times while it is read.
  What moved keeps what it was placed by (`Moved`) and is found by a
  search; what is placed gallops back from the end (`gallop_back`); then
  every rank moves once, with those beside it in a block (`shift`). What
  went is told by its id in one pass, most ranks by a bit (`Taken`), as
  going costs the listing a pass anyway. Comparisons grow with the batch
  and the log of the gaps; what grows with the order is bulk copying. A
  rank stays a plain value (`Copy`): what an entry is grouped or sorted
  by in words lives beside the ranks (`Extras`), each rank's freed as it
  is taken out, so no rank is counted, cloned or dropped one by one. The
  ids are written over the order before last once no one holds it
  (`ids_of`): a list made anew per batch cost a third of hydrating in
  pages faulted in again. Code that tells two orders apart by their
  pointer holds the one it compares with (`Arc::ptr_eq`), never an
  address alone: a list no one holds is written over.
- **What core cannot read, the sorter's keys answer** (`grouping::Keys`,
  `registry::Sorter`, the query plugin's): a kind, a type's name, an
  owner's name, each entry's group. Keys answer from memory, never
  blocking; what they must read they read on a worker and say so
  (`Keys::changed`), and the order is made again. A pane's keys are made
  at each pump where its sort wants others (`Pane::keys_wanted`, whatever
  path changed the sort, a sorter turned on or off) and again when they
  say they change (midnight). Every listing a pane shows is sorted with
  `Pane::sorting` (its spec and keys), never its spec alone, which would
  lose the groups and every criterion only the sorter reads.
- **A sort asked anew** (a header clicked, the direction, hidden files,
  Folders first, a group, keys made again) is made on a worker (ADR-121):
  the header says it at once, the rows keep the order before
  (`Listing::order_shown`, kept current) until the new one is back, and
  what acts on the order (the arrows, ranges, Select all) acts on the one
  drawn. A view reads a listing's order through `order_shown` with the
  pane's sorting, never `sorted`.

## Scrolling

- **An entry brought into view:** a key moving the cursor scrolls the
  least (`PaneView::scroll_to`: nothing when the entry is wholly in view,
  else it stops at the edge it came in by), so a step past an edge moves
  the view by that step, never by a page. A jump (a name typed) brings it
  to the middle unless it is wholly in view (`scroll_to_middle`), as near
  the middle as the order's ends let it be, so what is around it shows.
  A view that cannot falls back on `scroll_to`.
- **What the keys are on keeps its place as a view changes size**
  (`elements::kept`): a split opened or closed, a panel beside or under
  the files, the window resized. The cursor, or, where it is not in
  view, the first entry selected that is, stays as far down the view as
  it was (along it, for a board's row of columns), wholly in view, but
  for a view at its very top, which stays there where it is wholly in
  view all the same (below); a view
  scrolled away from both keeps what was at its top. Where it had to
  move to be wholly in view, how far it was meant to be is remembered
  while the view stays where it was put (`kept::Memory`), so a split
  opened and closed again gives back the view it had. What keeps its
  place is asked only on a frame whose size changed, among what the last
  frame drew: the grid in its element's prepaint (`UniformGrid::keeps`),
  a `uniform_list` (the list, the tree, the columns' own column, a
  board's column) through a canvas drawn before it (`kept::rows`), a
  board's columns through `kept::across`. Whether it was wholly in view is
  judged where the last frame drew it (its row or tile then, the rows'
  height then: a sort or files come in the same frame, the text's size
  changing the rows with the view), and it is put where it is now; a
  grid's tile is its row's band with its gutter, as a key reads it
  (`Slots::shows_whole`). A board's row keeps every column holding the
  cursor, then those showing a card selected, put where this frame lays
  them out, side by side, each as wide as a column (`COLUMN_W` at the
  files' scale); columns changed in that frame, nothing is kept there. A
  scroll asked in the same frame wins: a key's, and a place the view sets
  itself as it renders (a tab come back, the top row a zoom keeps,
  `kept::Memory::placed_by_view`). A zoom keeps what it says above.
- **A view at its very top stays there** (`kept::at_top`): what
  arrives above what was first (a day's new group in a folder grouped by
  date, a file sorted first) is shown, never pushed out of view by
  keeping the first row in place. The grid's lines rebuilt, a view
  changing size (unless what the keys are on would leave the view), a
  tab shown again (`LeftAt::Top`, `PaneView::at_very_top`): each
  keeps the top where the view was at it.
- **What a rename moved** (`PaneView::reveal_among`) is placed as the
  view draws, its entries found in the order as it is then
  (`Among::placed`: entries, never indices taken before), and decided in
  the view's prepaint; a view reset (another location) lets it go: nothing
  moves while one of them is wholly in view, else the first comes to the
  middle and the cursor follows in the next frame (`view::Then`). Over a
  `uniform_list` (the list, the columns' last column), a canvas drawn
  before the list makes the check with the list's bounds and asks the
  scroll the list carries out in the same frame (`list::reveal_rows`);
  the grid asks its own element (`Deferred::Among`). The board brings the
  first into the middle.
- Every scrolling view has a scrollbar (`elements/scrollbar.rs`) on its
  right edge, and on its bottom edge when it scrolls sideways
  (`scrollbar::horizontal`). The view hands it the handle it scrolls with;
  the thumb is placed in prepaint. Where an area scrolls both ways, each
  bar leaves the corner to the other while it shows (`Scrollbar::across`
  when the two drive different handles: a board's columns and its row).
- **The wheel scrolls along its own axis** (vendored patch 0022): alone,
  up and down; with Shift, which every platform reports sideways, across.
  Scrollers take the wheel together, from the innermost out, so one that
  lent the other axis's turn to its own would move with a turn meant for
  another: a board's column with Shift, its row of columns without it.
  Only a strip of one line that nothing scrolls around takes either
  (`restrict_scroll_to_axis = Some(false)`, the search's narrowing pills).
  An element with a wheel handler of its own moves each axis by its own
  delta (`elements/rows.rs`, `Shell::reader_wheel`): the platform has
  already turned Shift's turn sideways.
- A `gpui::list` measures only what it renders: give it a height estimate
  (`ListState::reset_with_uniform_height`), or the bar
  describes only the rows on screen.
- A `gpui::list` as tall as its rows (`ListSizingBehavior::Infer`, a
  popup's) sets its width, so rows that wrap count as tall as they are
  drawn (gpui 0052): one it says (`w(sized(..))`, the History's
  `history::WIDTH`) from the first frame; its parent's (`w_full()`, the
  address card's) once drawn at it, so keep its `ListState` from one
  showing to the next (`PaneUi::card_rows`): only a first showing, or the
  first at a new width, takes one frame more. One whose width is its rows'
  measures them unwrapped, and a row that wraps is cut under a scrollbar.
- The gutter takes the pointer only while it holds a bar.
- Wrapping a scrolling element to overlay a bar must keep its flex
  context (a body that grew in a column needs a column), or it silently
  stops scrolling.

## Plugin views

- Plugin views register owner-tagged `ViewSpec::named` descriptors; their
  renderers implement `PaneView` in `skwir-ui`, resolved in
  `views::named_renderer`. Never hard-code one in the toolbar or palette.
- A view shows the pane's entries; what is no file is a place among them
  (ADR-032), never a selection of the view's own. A view never opens a
  location itself (`PaneView::kept_locations` asks the pane). Entries it
  draws that no listing holds (Usage's inside folders) it lends to the
  pane (ADR-116), never selects on its own.
- Reconcile registration identity, including disable and re-enable
  between frames; fall back to List when the active view disappears.
- Publish data, advance the descriptor revision, then wake; never query
  plugin data per frame.
- A view says what F5 does (`PaneView::refresh`) and whether it draws its
  own empty state (`draws_empty`).
- The Map view's scan (`geo.scan`) runs one at a time per pane: a listing
  that changes while it runs waits for it to finish, then is scanned on
  from what was looked at (`Scans::again`); a scan is cancelled only by
  another location or the pane's lifetime. While a folder is still
  listed, the view asks again at most every `map_view::RESCAN_GAP`
  (500 ms), one timer bringing what came during the gap; another
  location, or the listing complete, asks at once.

## Games (ADR-184)

- The view draws what a row says (`skwir_core::games::Game`) and names no
  launcher. A game is a place: its look is drawn without where it leads
  (`look.place`, `look.path`), so nothing dropped on it lands in its
  folder.
- What depends on the width is `elements::covers`' (`math::Plan`): the
  columns, a cover's width, how many games the recent row holds. The keys
  read the last plan, never a width.
- The recent row shows games the grid shows too. One cursor: `zone` says
  which of the two draws it, and every way to an index
  (`PaneView::scroll_to`) gives it back to the grid.
- Covers go through `GameArt` alone, asked by the frame that draws them:
  never decoded on the window's thread, never kept once no frame draws
  one. One that could not be read is not asked for again until its file
  changes or the place is read again.
- The games played are told anew when the listing or its order moved
  (`Told`), never per frame.

## What is no file (ADR-184)

- An entry without a path is shown in the preview and Properties by what
  its row says (`Target::Row`, `properties::row_groups`): nothing is read
  of it, and neither is left blank.

## Usage (ADR-007)

- **Every block drawn is an entry** (ADR-116): the folder's own are the
  pane's, those drawn inside them are lent to it (`Pane::lend`, from
  `usage::lent_of`, by the rules the blocks are built by: `drawn`,
  `opens`, `Node::lent_id`), lent again when what is drawn changes (the
  plugin's answer for this pane, `UsageState::answer`, never the
  plugin's revision, which any pane's scan moves; the levels, hidden
  files; `LentFrom`) or the pane let go of them (`Pane::lent_version`).
  Lent in `Shell::sync_usage`, never in `render`: a wake applies it,
  drawn or not. Each is lent with what the scan saw of it
  (`Node::seen`), so one seen as before keeps its reading; the scan
  gives each its kind (`Node::entry_kind`). A click selects the block
  under the pointer, an open folder by its header, and is the whole
  press (nothing on the map is dragged): a plain click in a selection of
  several makes it that one. The arrows move among the blocks beside the
  cursor's in its folder where they were last laid out, out to that
  folder's neighbours at its edge (`UsageView::beside`), from the
  nearest laid block that holds the cursor's when that one is not laid
  (too small to open); on the folder's own entries they move as before.
  The footer weighs the selection by its blocks (`usage::weigh`): what
  lies in a folder selected counts with it once. Leaving the view lets
  go of what it lent.
- **A package** (ADR-158) is one block weighing all it holds
  (`Node::drawn_as_folder`, by its name): what it holds is never drawn
  inside it nor lent, and it is drawn as a file's block; its bytes and
  files are all it holds.
- Its toolbar holds the zoom's steps (`ui.zoom`, in the View menu's
  words: `usage::STEPS`) around the count of levels, which goes first
  when the pane is narrow (`elements::adaptive::AdaptiveRow`). The
  summary asks for no room: it takes what the tools leave.
- The cancellable scanner installs non-recursive watches as it visits
  each directory, before reading it. Never hand a recursive walk to a
  watcher API: it cannot see our cancellation.
- Cache only completed breakdowns; invalidate data gathered without
  reliable watch coverage. Scope invalidation and deadlines to the
  affected subscriptions: eviction is not a content change, and an
  unrelated event never rescans every pane.
- **From a names index where it sums the folder live** (ADR-150, 16):
  where an index follows the folder measured with its sizes and times
  live (`names::Session::totals`, skwird's), each breakdown is its
  totals (`worker/indexed.rs`), the folders `nest` opens summed too;
  what it does not count on the folder's own device (a folder it keeps
  out, a private one, one unread) is scanned, watched, and added in, so
  nothing goes missing; what caches and trashes hold is found by name
  through it (a signed `CACHEDIR.TAG`, a trash) and each one's room
  summed. What each answer says it did not count is scanned; a cache
  inside a cache is one too, and what is scanned inside one counts as
  room given back with it. A file of several names says how many; an
  answer whose counts of names are not all known is not used. A
  breakdown from an index is kept only with the journal that keeps it
  current (`Cache::insert_journaled`), whichever pane or scan reuses it.
  That journal is asked every `REVALIDATE` while a pane shows what it
  keeps and someone looks (`App::looked_at`), and when a pane is shown
  (`admit`): a change drops the breakdowns holding it and counts again
  every pane showing them; a folder newly not covered is counted whole;
  a journal not every change since drops all it kept; its mark never
  moves past what a kept breakdown counted. A disk scan never counts
  with a breakdown from an index (`Cache::counted`). Only the root and
  what is scanned are watched; a breakdown whose scanned folders are not
  all watched is not kept. Elsewhere the disk is read as below, and a
  figure means the same either way (checked field by field, at every
  level the map opens, against a real engine: `just skwird-check`).
- **A change is counted at once; changes that keep coming wait.** A
  change that comes within `REVALIDATE_DUTY` (4) times the duration of
  the last recount a change asked for waits until then, remembered
  (`Active::changed`, `counts_changes_at`), and the worker wakes for it:
  a folder written into without pause (a copy) is counted again at most
  a fifth of the time, as a revalidation is. A request's first scan
  holds nothing back: it reads the whole tree, a change only its folder
  and those above it.
- Keep queued/running state apart from visible progress, so a quick cache
  hit never flashes a busy indicator.
- Progressive snapshots are lower bounds, marked incomplete, kept out of
  the completed cache, bounded, with entry identity kept as blocks
  reorder.
- **A folder counted shows the same whatever order its entries came in.**
  What it keeps is `trim`'s rule applied to the whole folder (its
  entries, those already among its other items counted, all its files).
  While it is counted, `keep` lets go only of what the rule can never
  keep: an entry outside the heaviest and outside the most crowded among
  the rest so far, lists that only get harder to enter. Whether a folder
  is crowded enough asks the folder's files, so it is asked once all
  are counted, never of a total still growing. The folder shown counts
  its folders in name order; those waiting are shown as not counted, the
  next by name first, which are the only ones a map could show.
- A finished scan's chart stays through refreshes and is replaced
  atomically; it may still be incomplete (read errors). Revalidation never
  brings back unknown blocks or busy flashes.
- A block's hue follows its entry, never its rank by size or its place
  (`usage::Hues`): the map reflows as a scan goes on. An entry of the
  folder shown is given a hue once, when first drawn, and keeps it while
  it is drawn, however others come and go (a count trims the smallest
  into the rest, hidden files shown); another folder shown begins again.
  Its fills and what is written on them are the theme's (`Theme::block`,
  `block_age`, `block_kind`, `block_text`), and a test holds that text
  at the ratio the desktop's contrast asks of text (4.5:1, 7:1 where it
  asks for more) on every fill of both looks: a fill added is added to
  it.
