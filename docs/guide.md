# Using Skwir

This guide is for Skwir on Linux. Every action is also a command in the
palette (`Ctrl+Shift+P`), which shows its keys. `F1` lists the keys that
work where the keyboard is, by topic.

## The window

- **Sidebar** (`F9` shows or hides it). Places in groups: your folders,
  the places you kept (bookmarks, Saved, tags), Recent, the Trash and
  the drives. Click a group's header to fold it, drag it to move it; the
  sidebar's menu shows or hides each group. A place can be renamed
  (`F2`), moved or hidden; renaming a place never renames its folder.
  Drop a folder beside the rows to bookmark it.
- **Panels over the files.** More › Sidebar over the files and Preview
  over the files let a panel open over them, rather than take their room;
  the pin at its top puts it back beside them. `F6` reaches it, and
  `Escape` closes it, as a click on the files does the sidebar. A window
  too narrow for the sidebar hides it, and `F9` opens it over the files.
- **Sidebar keys.** `F6` goes round the sidebar, the files, the
  timeline and the preview. In the sidebar the arrows walk it, into the
  folders a place unfolds and out again (`Right` unfolds a place, `Left`
  folds it), `Enter` opens a place, `Ctrl+Enter` opens it in a tab,
  `Alt+Up`/`Alt+Down` move it, `Delete` removes or hides it, `Escape`
  goes back to the files.
- **Folders in the sidebar.** Press `F7`, or right-click a heading and
  choose Folder Tree › Under Each Place: each place that is a folder
  (Home, Documents, a bookmark, a drive, a server) gains a chevron that
  unfolds its folders under it, as in Explorer. They are not shown until
  you ask. A click, `Enter` or the arrows
  show a folder in the files, and a place you unfolded follows the files
  as they go; `Ctrl`+arrows, `Ctrl`+click and `Space` select without
  showing, `Ctrl+Enter` or the middle button open a tab. Paste
  (`Ctrl+V`) and New Folder (`Ctrl+Shift+N`) act in the folder under the
  cursor. Right-click a heading, Folder Tree: Under Each Place, In Its
  Own Section (a Folders section holding Home, the drives and the
  servers, a right-click on its heading choosing which), or Off; `F7`
  puts it away and back. Expand to the Folder Shown unfolds a folded place
  down to the folder the files show. The folders left open come back at
  the next start on the drives of Home and of the folder shown; Folders
  and views › Reopen folders on other drives and servers brings back the
  others too (which may wake a sleeping drive).
- **Panes.** Each pane has its own row: Back, Forward, the address, and
  the view buttons. Right-click them (or `Menu` on one, or View ›
  Buttons…) to choose which views have one, to put them all away behind
  one button that opens the View menu (the switch in their heading), or
  to add Up after Forward (Navigation buttons › Up; both also in General
  › Address). `F3` (or `Ctrl+Shift+D`) splits the window, the new pane
  taking the keys, or joins it, `Shift+F3` splits the other way, `Tab`
  switches pane. Drag the line between the panes to give either more
  room: brought near the middle, it stays there, and a double click
  shares evenly again. Closing the split closes the pane you are in;
  General can close the other one, or always the right one, instead.
- **Tabs.** `Ctrl+T` opens one, `Ctrl+W` closes it, `Ctrl+Shift+T`
  reopens the last closed. `Ctrl+Tab` and `Ctrl+Shift+Tab` (or
  `Ctrl+PageDown`, `Ctrl+PageUp`) switch tabs, `Ctrl+Shift+PageDown` and
  `Ctrl+Shift+PageUp` move one, `Alt+1`…`Alt+8` go to a tab and `Alt+9`
  to the last. A split tab is named by both its panes, the one without
  the keys dimmer. General › Tabs lists them in the sidebar instead,
  above the places; they come back above the files while the sidebar is
  hidden.
- **Windows.** `Ctrl+N` (or More › New window) opens a window on the
  folder shown, looking as this one does; a folder's or a place's menu
  has Open in New Window, a tab's Move to New Window. Each window has its
  own tabs, split and panels. What you do in a window shows its result there,
  and `Ctrl+Z` in any window undoes the last thing you did anywhere: one
  History, one queue for all of them. One plays at a time: playing in a
  window pauses what another plays, which goes on from there when you
  play it again. `Ctrl+Shift+W` closes a
  window (`Ctrl+W` on its last tab too);
  `Ctrl+Shift+T` brings it back with its tabs, where it was. Windows come
  back as big as they were, and where they were except on Wayland, where
  the desktop places them. Quit closes them all, and
  with General › At startup set to come back, every window comes back as
  it was, each pane sorted and grouped as you left it, hidden files shown
  or not; a window you closed yourself does not. Skwir started again (a
  launcher, `skwir ~/Documents`, a browser's Show in Folder) opens a
  window in the Skwir already running, or a tab with General › Open
  folders from other programs in; `skwir --new-instance` starts one of its
  own.
- **More** (the sidebar's button, or the pane's row when the sidebar is
  hidden) holds what has no button, and Layout: where the split and the
  preview go, or Automatic, which follows the window's shape. Undo and
  Redo there say what they would take back, beside the Undo history.
  About Skwir shows the version, system, display and graphics, and
  copies them for a report; Quit comes last.
- **Footer.** Each pane's footer shows how many items it lists, what is
  selected and what it weighs. The last pane's footer also shows Undo,
  what waits for a paste, the shelf, plans waiting for review, the
  player, and what runs: how far the whole queue has come ("2 of 3 · 47 %
  · 1 waiting"), each operation counting one. An operation that lasts more
  than a moment is said there as it starts, on a tint for two seconds:
  getting ready, how far it went, or waiting its turn and for what. Its
  Pause and Cancel act on what it shows: one operation alone, or the whole
  queue (Pause all, Cancel all) when there are several. One an error
  stopped stays there in red until it is retried or dismissed.
- **Activity** (a click on what runs, or `Ctrl+Shift+J`) floats above
  the footer, over the files' lower right, and shows each operation's card:
  how much of how much, and under the bar how fast it goes and how long
  it has left (`2.0 MB/s · about 3 min left`), once a few seconds of it
  tell, with Pause and Cancel; Cancel all over the whole queue; what
  waits its turn, each with Cancel; and, folded at its foot until you
  unfold it, Earlier with how many it holds ("Earlier (3)"): what
  failed, was cancelled or cannot be undone this session, with Retry,
  and the messages toasts gave (what was done is in the Undo history).
  It stays open when you click elsewhere, and leaves the keyboard where
  it is: `Ctrl+Shift+J` takes the keyboard there, and again folds it;
  Escape gives the keyboard back and leaves it open. An operation you asked
  that lasts (1.5 s, Open Activity after in General's More settings)
  opens it by itself. Opened while something runs, it goes once nothing
  is left to show; opened with nothing under way, it stays until you
  fold it. Its chevron folds it
  into the footer's strip until what runs has ended; the next long
  operation opens it again, unless Open Activity by itself is off. Onto a server that
  takes what is copied after (rclone's caches), a copy first says "then
  sent to the server", then the sending's own speed and time left.
  Cancel stops an operation within a second or two, even in the
  middle of a large file from a slow server; meanwhile its card says
  "Stopping…" while it takes back what it left half done.
  `skwir cmd running` says the same of what runs, `skwir cmd arriving`
  what it brings into the folder shown.
- **Where a copy lands.** What a copy, a move to another drive, an
  extraction or a restore brings into the folder shown appears there
  before it lands, where it will be in the folder's order and groups:
  dimmed, a tint behind it growing as it comes, and a pill saying how far
  ("42 %", "waiting", "copying", "paused"). Pointing at it says where it
  comes from and how long is left; a click opens its operation in Activity.
  It is never selected, and the keys go past it; once it lands, its real
  row takes its place. A folder merged into one already there shows the
  same tint and pill on its own row; grouped, an item of a kind the
  folder has none of yet comes under a dimmed heading of its own. In
  every view, folders opened in the tree and the board's columns too.
  A file another program is writing (a download, a copy in a terminal)
  says "writing" beside its growing size. An operation's card names the
  folder it goes to; pointing at its title gives the whole path.
- **Toasts** say what was done ("Moved “a.txt” to Trash"), one at a
  time, with Undo; a long operation says how much it moved in how long
  ("30.0 MB in 17 s").
- **Closing the window** stops nothing: Skwir finishes what runs without
  it, an icon in the tray (or a notification that stays) showing how far
  it went, then ends by itself; starting Skwir again opens its window on
  what runs. Quit (`Ctrl+Q`) asks while something runs: Finish in the
  background, Stop and quit, or Keep the window. A long operation that ends
  while you are in another window is a desktop notification, and the
  computer stays awake while something runs (Settings › General ›
  Activity).

## Moving around

| Keys | Action |
| --- | --- |
| `Enter` | Open |
| `Alt+Up`, `Backspace` | Parent folder |
| `Alt+Left`, `Alt+Right` | Back, forward (hold or right-click Back or Forward for the history) |
| `Alt+Home` | Home folder |
| `Ctrl+L` | Type a path |
| `Ctrl+J` | Jump: the address, places first |
| `Ctrl+Enter`, middle click | Open in a new tab behind this one |
| `F5`, `Ctrl+R` | Refresh |
| `Ctrl+D` | Keep the place shown in the sidebar, with its filters |

- **The address** shows where you are as a trail. Click a segment to go
  there, the folder you came from selected, as `Alt+Up` does; each `›`
  lists the folders inside the segment before it. The
  trail starts at the deepest sidebar place that holds the folder, under
  its sidebar name; General › Show the full path starts it at `/`.
  Click beside the trail, or press `Ctrl+L`, to type.
- **Typing in the address.** The rows offer what the text can do: a
  path's names (`Tab` completes, the first is what `Enter` does), places
  you go to, tags, other tabs, where the pane was, saved and recent
  searches, commands with their keys. `>` hands the rest to the palette;
  `?` alone, or `F1` (or the `?` inside the field) while you type,
  lists what the address takes: every search term with examples, how
  terms go together (`OR`, `NOT`, `-`, quotes), values, wildcards and a
  regex's signs; `Enter` writes one where the cursor is.
- **Finding: this folder, or its subfolders too.** `Ctrl+Shift+F` looks
  in the folder shown alone, `Ctrl+F` in it and its subfolders; while
  you type, each key switches to its side and keeps the words, as the
  switch at the top of the list does. Either way the files show what the
  words keep as you type: the folder filtered at once, or, below it, the
  search after a short pause (one that reads the files, `content:`,
  looks below a folder on a server, or over the whole disk where no
  index answers it at once, waits for `Enter`). `Enter` keeps
  it and gives the files the keys (type a name to reach it); `Escape`
  goes back to how it was. Words typed after `Ctrl+L` filter the folder
  shown.
- **Where words look.** The folder stands before the text as a token, a
  funnel on it for the folder alone, a magnifier below it. Click the
  token, press `Alt+Down`, or type `@` first to search somewhere else
  (the folder above, home, the whole disk, a sidebar folder, a tag,
  Recent); `Backspace` at the start takes it away. With a folder or a
  place highlighted, `Ctrl+F` searches in it.
- **What words keep stays after the trail**, as pills: first how deep
  they look (a funnel, or a magnifier; pressed, it switches), then each
  part ("Kind: Images"), as a Quick filter does: pressed, it offers its
  other values, and `+ Filter` adds another, each with its facet's icon.
  `Escape` with nothing selected shows the folder whole, from a search
  too, and so does removing the last pill. `Alt+Enter` searches the home
  folder.
- **What a file is stays as you go**: a kind, an extension, a tag, a
  date, a size or a rating you filter by is kept as you open other
  folders, searches, the Trash or a tag, until you take its pill off;
  the words that find names stay with the folder they were typed in.
  Under such a filter, a folder shows when something below it matches,
  dimmed if it does not match itself, and folders arrive as they are
  found while the footer says "Looking in folders…"; a folder Skwir
  cannot look into (on a server, a link, one you cannot read) stays. A
  name you typed, or a pattern such as `*.md`, looks in this folder only:
  press the funnel pill for its subfolders, or use `ext:md`. A
  pill that stays says so in its tooltip, the footer counts what is
  shown ("12 of 340 items"), and a folder it hides everything in says
  "Hidden by filters", with a button that shows everything. A tab or a
  split opened from a pane keeps its filters too.
- **Back and Forward show each place as you left it**, its filters with
  it: a folder filtered when you went on is filtered again, and one you
  had not filtered yet is shown whole.
- **`Ctrl+D` keeps what is shown** in the sidebar: a folder as a
  bookmark, and a folder (or a tag, the Trash) shown with a filter under
  **Saved**, with its filter, beside the saved searches. A saved one
  opens just as it was kept, whatever filters you have on; a bookmark
  keeps them.
- **Type the first letters of a name** in the file list to go to it.
- **Jump** (`Ctrl+J`) is the address with nothing typed: the folders you
  go to most, from zoxide's list and the desktop's recent files, then
  those whose paths hold every word you type, their own names first.
- **Recent** (in the sidebar, or `recent:`) lists the files the desktop
  says you used recently.

## Views

`Ctrl+1`, `Ctrl+2` and `Ctrl+3` show the folder as a list, a grid or
columns. The View menu, at the end of the pane's row, has every view,
the sort, Folders first, hidden files (`Ctrl+H` or `Alt+.`) and the zoom
(`Ctrl++`, `Ctrl+-`, `Ctrl+0`, or `Ctrl+wheel`). Sort by says how the
files are sorted ("Name, A to Z"); beside it, its direction comes first,
then what to sort by: name, kind, type, extension, size, dimensions (a
picture's size in pixels), duration (how long a sound or a film lasts),
the dates, taken (when a camera took the picture), rating, tags,
Git state or owner. Dimensions, duration and taken are read from the files
themselves, in the background, so the order fills in as they come;
duration asks ffprobe, where it is installed, of what is not an MP4 or a
QuickTime film. Each starts where you look first (names A to Z, the
largest, the newest, the best rated), and its column's header, clicked
again, turns it round; files that tie are listed A to Z either way.
Group by, under it, puts the files under headings, said and chosen the
same way: by the sort itself (Same as sort) or by any of those, its
groups in a direction of their own (by date: Today, Yesterday, Earlier
this week, Last week, Earlier this month, Last month, Earlier this year,
then each year). The heading of the group at the top stays there as you
scroll.
`Up` and `Down` stop on a heading on the way, as Windows' Explorer does:
there `Enter` or `Space` selects its files, `Left` folds the group and
`Right` opens it again, and the Menu key opens its menu; a heading is
never selected, and `Shift` with the arrows, like Select All, passes
over it. A folded group keeps its heading and its count; its files are
passed over by the keys, Select All and what you do to the selection,
until you open it, or group the folder by something else. The chevron
at a heading's start folds it too. In the tree, a folder opened keeps
its files under it, in its own group; in the grid, each group starts a
row of its own, and Up and Down go to the picture drawn above or below.
In the columns, each column draws its own folder's groups. In the folder
shown's, headings do all of this, and elsewhere in it `Left` and `Right`
go up and into the folder under the cursor as before; a heading in
another column takes you to its folder with its files selected. Files
you go to or select in a folded group open it: going up selects the
folder you left, its group opened, so its column stays.
A click on a heading selects its files (Ctrl+click adds them to what is
selected); its menu offers Select these, Show only these, which filters
the folder to the group, Fold, Fold the others and Unfold all. What you
fold stays folded in your tabs, in a folder that remembers its order and
in a saved search, but on encrypted drives, where nothing is kept of it.
The Board, grouped, has a column for each group.
Where files come from many folders (a search, a tag, the shelf), Folder
sorts and groups them by the folder each is in, as the Folder column's
header does. Folders first, on
unless you turn it off (there or in Settings › Folders and views; in
another program's dialog, its View menu turns the dialogs' own), lists
folders before files; off, they are sorted together, so by date the
newest comes first whatever it is. A folder's own date changes when
something directly in it is added, removed or renamed, not when a file
in it is edited in place. By size a folder, which is not weighed (the
Usage view weighs it), sorts as having none. A window Skwir opens
itself, when it starts or opens a folder for another program, lists files
in the order you last chose in a window: sorted and grouped alike, hidden
files shown or not, unless you turn off Settings › Folders and views ›
Windows Skwir opens keep the last order. A window you open from a pane
(`Ctrl+N`, Open in New Window) takes that pane's order. The zoom sizes pictures and icons;
names and details have a text size of their own, from 80 to 200 %
(Settings › Appearance › Files text size, or "Files text: larger" and
"smaller" in the palette), and rows and labels grow with it.

On a touchscreen (Linux and Windows), a tap clicks and two open, a
finger drawn along scrolls, and a long press opens the menu a right
click would.

In a folder kept in a Git repository, each file's picture is marked, on
its top-right corner, with what Git says of it: a dot for a file changed
since it was staged or committed, a check for one staged, a plus for one
Git does not keep yet, a sign for one in conflict; a folder takes the
mark of the most pressing thing it holds. What Git ignores is not
marked. The list's Git column (from its header's menu) says it in words,
ignored included, and the files sort and group by it. A commit, a
`git add` or a checkout made elsewhere shows at once; a change deeper in
the folder shows when you come back to the window, or press `F5`.
Settings › Folders and views › Git turns it off. Nothing a repository's
configuration names is run, and nothing is written to it.

- **List.** The header's menu chooses the columns; click a header to sort
  by it. Where files from many folders are listed (a search, a tag, the
  shelf, Recent), the Folder column shows where each one is, and Show in
  Folder (`Ctrl+Alt+O`) goes there.
- **Grid.** Thumbnails and names; View › Fill thumbnails crops pictures
  to their tiles. A folder's icon shows pictures from inside it, laid on
  its front: its cover (`cover.jpg`, `folder.png`, any name Settings ›
  Views › Previews lists) in front of its first pictures, else its first
  folder's; a folder with an icon of its own keeps it. Settings › Views ›
  Thumbnails › Folders shows covers only, or icons alone, and Pictures on
  folders lays three as a pile (the default) or a fan, or one alone; a
  folder with fewer than three shows one.
- **Columns.** The folders above, side by side, and what the folder under
  the cursor holds after them. `→` goes into it, `←` back up (on a
  group's heading, they open and fold it); a click on a folder shows what
  it holds. `Shift` and the wheel scroll to the columns
  that do not fit.
- **Tree** opens folders in place, and lays a search out under its
  folders, those only on the way dimmed. **Board** shows the folders of the one
  shown as columns of cards you can drag between.
- **Usage** (`Ctrl+4`) draws what takes the room in a folder, counted as
  you look; its − and + (or the zoom: `Ctrl` and the wheel, `Ctrl+=`,
  `Ctrl+-`) draw more or fewer levels.
  - Click a block to select it, a file or folder inside a folder too
    (an open folder by its name at the top), `Ctrl`+click to add or take
    one out; act on what is selected as anywhere (Delete, the menu,
    Properties). Double-click one inside a folder to go there. The
    arrows move between the blocks beside the selected one, out of its
    folder at its edge; `F5` or `Ctrl+R` counts again.
  - Its buttons size blocks by room or by number of files, and color them
    by age or by kind of file.
  - A dashed outline marks a cache or a trash: room you can reclaim
    without losing anything you keep.
  - Where a folder's files also have names elsewhere (hard links), it
    says what deleting the folder would actually free. Moving files to
    the Trash frees nothing until it is emptied.
- **Map** (`Ctrl+5`) places a folder's pictures and videos, and tracks
  and flight plans, where they were taken or go. Its default background
  is drawn offline from data Skwir carries; a background that downloads
  tiles (OpenStreetMap, a server you add) is used only once you choose it
  in Settings › Pictures and media › Maps.
- **Timeline** (View › Timeline, `Ctrl+Shift+L`) shows when a pane's files
  changed, under them, one bar per period: the finest that shows every
  date, labelled where there is room, each bar's count above it when there
  is room for all. Each pane has its own, so a split compares two places.
  Pick day, week, month or year for this place; when there are too many
  bars for the strip, a part of them shows, and the wheel over the bars or
  the arrows move along. Click a bar to show only its files, or drag across
  bars to show them all: in a folder, that filters it as Quick filters' year
  does, the filter kept as you go until taken off with its ×, and a bar
  again shows another period instead; over the folders inside (**subtree**)
  or by when pictures were taken, it lists them as a search, where a bar
  narrows it further (a year, then a day) and Back goes back up. A
  folder's bars count its files: the folders inside show whatever the
  filter keeps. A few files dated far from all the others (a camera's
  clock set wrong) are counted aside rather than stretching the bars.
  - **files** or **size**: bars as tall as their number of files, or as
    what they weigh, to see when the space went.
  - The time menu counts files by when they were modified, created, last
    opened, or **taken**: a picture's or a video's own clock, read from
    each file (once; later visits are quick), so photos copied last week
    still fall in the summer they were taken.
  - The files selected show at the foot of their bars, and today's bar
    is underlined.
  - With the keyboard: `F6` reaches the strip; `Left` and `Right` go from
    bar to bar, `Shift` extends, `Home` and `End` go to the ends,
    `PageUp` and `PageDown` move a window of bars, `Enter` lists the bars
    chosen, `Escape` goes back to the files. A screen reader hears each
    bar's period and what it holds.

## Selecting and acting

- **Select.** A click or an arrow selects; `Shift` extends;
  `Ctrl+click` adds or removes one (or `Ctrl+arrows` to move, then
  `Ctrl+Space`); `Ctrl+A` selects all, `Ctrl+Shift+I` inverts, `Escape`
  clears. Drag from an empty spot for a rectangle: with `Shift` it adds
  to what is selected, with `Ctrl` it toggles what it covers (what was
  selected there is deselected). The Menu key or
  `Shift+F10` opens the context menu.
- **Copy, cut, paste:** `Ctrl+C`, `Ctrl+X`, `Ctrl+V`. On a Mac, as in
  Finder, files have no Cut: `Command+C`, then `Option+Command+V` (Move
  Item Here, also in the context menu) moves what was copied, in Skwir or
  in Finder, either way; `Command+V` copies. What waits for a
  paste is dimmed and counted in the footer; a click on the count
  forgets it. On Linux the clipboard is the desktop's: files copied or
  cut in Skwir paste in other file managers (GNOME's, Thunar, Dolphin…)
  and as their paths where text goes, and files copied there paste in
  Skwir. Copying anything else forgets a cut. With two panes, `Shift+F5` copies the selection to
  the other pane and `Shift+F6` moves it there; `Shift+F7` asks, as a
  drop does (and offers to extract an archive there).
- **Drag and drop.** Files dropped on a folder ask whether to move, copy
  or link them; hold `Shift` to move, `Ctrl` to copy or `Ctrl+Shift` to
  link without asking (on a Mac, as in Finder: `Command` to move,
  `Option` to copy, both to link; General can turn the question off). An archive
  dropped can be extracted instead. Files dropped on a sidebar place go
  where they would if dropped in that place: into a folder, into the
  Trash, onto a tag. On Wayland, files also drag into other
  applications. Several files dragged show as a fan of their pictures;
  General › Dragged files lays them out as a pile, a mosaic or the
  one you took alone instead.
- **Copies.** A copy onto a USB drive runs at the drive's pace, so its
  progress is what is really written, and it ends once the files are on
  the drive. A copy that needs more room than its destination has asks
  before it starts. Hard links stay links; each name of a file is its
  own row, and the footer counts the file once.
- **Names already taken.** A copy, a move or a link onto names already
  in the destination first asks, once, about all of them: keep both (the
  new one is named `name (copy).ext`, a link `name (link).ext`), replace
  (what was there goes to the Trash), replace if newer, or skip; a folder
  onto a folder is merged by default (a link is never merged). Choose
  for all files and all folders, or row by row (`↑` `↓` a row, `←` `→`
  its choice); `Enter` goes on, `Escape` cancels and nothing is done. A
  copy into its own folder makes `name (copy).ext` without asking, and
  Undo takes all of it back.
- **Rename** with `F2`. With several files selected, `F2` (or `Ctrl+F2`)
  renames them together from a template, a regex and case rules, with a
  preview of every new name, what the regex matched and what it put
  there tinted (`Tab` moves between fields). The case is a row of its
  choices, each written as it leaves a name (lowercase, UPPERCASE, Title
  Case…): click one, or step them with the arrows; `Ctrl+K` gives the
  next from any field. It starts from `{full}`, the names as they are.
  As you type `{` in the
  template, `\` in the regex or `$` in the replacement, the field lists
  what can go on from there: `Tab` takes the first, `↑` `↓` choose
  another (then `Tab` or `Enter`), `Escape` puts the list away. The `?`
  inside the template, the regex and the replacement, or `F1` in one,
  lists under it what it takes: the placeholders with what each gives
  the first file (`{name}`, `{.ext}`, `{n:03}`, `{date:%Y%m%d}`…),
  recipes for what names often need (spaces to underscores, what is in
  brackets taken away, two parts swapped), a pattern's signs and a
  replacement's (`${1}` before a letter). Choose one with `↑` `↓` then
  `Tab` or `Enter`, or a click: a placeholder or a sign is written where
  the cursor is, a recipe fills the regex and the replacement both
  (`Ctrl+Z` in either takes back what was written in both). While nothing
  is chosen, `Tab` still moves between fields. Where a new name sorts a
  file elsewhere, the view follows it: unless one of the renamed files
  is still in view, the first comes to the middle with the cursor on it,
  and so does what Undo renames back; what was renamed is selected. A
  name starting with a dot shows hidden files, the file still selected;
  one the filter leaves out is said, the filter kept.
- **Run a command** on the selection: Open With › Run Command…. What you
  type runs in a terminal, in the folder holding the files, with their
  paths after it, each one argument, or only where it names them
  (`"$@"`, `$1`…, `$argv` in fish); the line under the field shows what
  will run as you type, and `?` or `F1` lists examples. On the folder's
  background, Open Folder With › Run Command… runs it in the folder,
  with no paths. On Linux and macOS (not yet on Windows, which has no
  such shell).
- **Custom actions** are commands of your own in the menus: Open With ›
  Add Custom Action… starts one for what is selected, its types filled
  in; Settings › Custom actions lists them, Add action. Each has a
  name, a command, what it shows for (files, folders, both, or the
  folder shown, on its background), how many, which types (kinds such
  as `image`, types such as `application/pdf` or `image/*`, extensions
  such as `.gpx`, after commas), how it runs, where in the menu and in
  which submenu; each menu group is followed by its first items,
  "Opening (Open, Open With, …)". Under the command, what it runs is said
  as you type, or why it cannot ("ffmpeg is not installed"). It runs in
  the background (a program with its own window, an editor), as an
  operation (shown in Activity until it ends, with Cancel: a conversion),
  in a terminal, or with what it writes copied
  (shown in Activity too). Submenu offers your own submenus and the
  menu's (Open With, Compress…). An action has no icon unless you give
  it one: the button at the start of Name opens a grid of Skwir's icons
  and your icon theme's, which typing filters; the one at the start of
  Submenu, while it names one of yours, gives the submenu its icon, the
  same for every action in it. In a terminal, When it ends
  closes the terminal
  with the program (`vim %F`: quit Vim, the terminal goes) or keeps it
  open on your shell, to read what it wrote. The command is a program and its arguments, as
  a desktop file writes them: `%F` gives every chosen path, `%f` runs it
  once for each, `%u` and `%U` give them as addresses, `%%` is a percent
  sign (`code %F`, `gimp %f`). No shell reads it, so a name, whatever it
  holds, is one argument and never a command; to run a shell, write
  `sh -c "…" sh %F`. The row's tick turns one off. Each is in the
  palette too, as Run “its name”, and takes a key on the Keyboard page;
  an agent is asked first. The actions Dolphin, Nemo, Thunar,
  Nautilus, PCManFM-Qt and Caja keep for you are offered too, named in
  your language where their files say it, listed under yours by file
  manager, each with its tick, or why it is left out (a shell's syntax,
  a code of its own, a condition); the palette names their file manager,
  Run “its name” (Thunar). What an action does is the program's:
  Undo does not take it back.
- **Edit as text.** `Ctrl+E` opens the folder's names in your editor
  (`$VISUAL` or `$EDITOR`). What you rename, move or delete there comes
  back as a plan.
- **New folder:** `Ctrl+Shift+N`.
- **Open with** another application: `Shift+Enter`. In the list, `Alt+A`
  switches Always use for… to make the choice the default.
- **Copy Path:** `Ctrl+Shift+C` or `Ctrl+Alt+C`, or in the context menu:
  the selected paths as text, one per line; on the folder's background,
  the folder's. **Copy paths for a shell**, in the palette, quotes them
  for a command line (give it a key in Keyboard settings). **Run
  Command…** in the context menu runs a shell command on the selection
  in a terminal.
- **Extract Here**, in an archive's menu, extracts it beside it (its one
  folder or file as it is, several in a folder named after it), asking
  a ZIP's password when it has one. **Compress to
  ZIP** and **Compress…** (the name's ending picks the format: `.7z`,
  `.tar.zst`…) make an archive of the selection beside it.
- **Find Similar**, in the context menu, searches for files of the same
  kind, day, size or tags, and, while the index of meaning is on, of
  the same meaning (`like:`).
- **Delete** moves to the Trash. `Shift+Delete` deletes for good after
  asking, since it cannot be undone (and says what stays on disk when a
  file has other names). Settings › General › Deleting turns the question
  off, for `Shift+Delete`, `Delete` in the Trash and Empty Trash; `Delete`
  in a network folder, which keeps no trash, still asks.
- **Undo and Redo:** `Ctrl+Z`, `Ctrl+Shift+Z` (or `Ctrl+Y`), for every
  change Skwir made, in order. The history lasts while Skwir runs.
  The arrow beside Undo in the footer (or a right click on Undo,
  `Ctrl+Alt+Z`) opens it: each action with its own Undo, an undone one
  with its own Redo. An action is undone on its own unless one done after
  it touched the same files; then its row names that one, which a click
  on the name shows, and "Undo both" takes the two back together, the
  later first.
- **Plans.** A change to many files, and anything an agent or a plugin
  proposes, is shown as steps to review first. `Enter` applies it,
  `Escape` dismisses it.
- **Cleaners**, in the palette, look through a folder and everything
  below it (the pane's; for old downloads, the Downloads folder), and
  propose what they find for the Trash, as a plan to review: **Find
  duplicates to trash** (the same contents: the oldest copy is kept),
  **Find similar pictures to trash** (pictures that look alike, as
  copies resized, saved again or lightly edited do: of each group, the
  one with the most pixels is kept, and each other one starts unchecked,
  for `Space` to check what goes), **Find empty folders to trash** and
  **Find old downloads to trash**. Each runs in Activity, where it can
  be stopped. A file with several names is one file. Duplicates and
  similar pictures are told by what the Index plugin reads.

## Other places

- **The Trash** lists what every trash holds, with where each file came
  from and when it was deleted. Restore puts a file back where it was; a
  file dragged or pasted out of it is restored where you drop it.
  `Delete` there deletes for good; Empty Trash is in its row.
- **The shelf** (`Ctrl+Shift+B` adds the selection) gathers files from
  anywhere to move, copy or trash them together later. `Delete` there
  takes files off the shelf; its buttons move or copy them to the other
  pane. A file you trash leaves the shelf, and comes back on it when you
  undo that or restore the file. Where your desktop has a shelf of its
  own that Skwir knows how to share (Mandara's floating shelves), the
  two are one: files put on either, or taken off it, are so on both, and
  a file you rename or move in Skwir stays on them. Files on an
  encrypted drive stay on Skwir's shelf alone. Closing a shelf on the
  desktop takes its files off Skwir's too, and restoring it brings them
  back. "Share the shelf with the desktop" (Settings › General) keeps
  Skwir's to itself.
- **Games** shows every game your launchers installed, by their covers.
  It starts off: Skwir offers it once where it finds a game installed,
  and it is in Settings › Plugins. It lists the games of Steam, Heroic,
  Lutris, Bottles and RetroArch on Linux, of Steam, Heroic and Epic on
  Windows and a Mac. It is in the sidebar while one of them has a
  library here. On top is the game you played last, with Play; then
  those you played recently, then all of them. `Enter`, a double click
  or the button on a cover plays, through the launcher that installed
  the game; its menu also shows its files, or the game in its launcher,
  and its Properties when it was last played, for how long and where it
  is. The buttons above show one launcher's games, and the last of them
  sorts by name, last played, play time or size; type to go to a game,
  or filter as in any folder. `Ctrl` and the wheel, or the zoom keys,
  size the covers. Skwir only reads what the launchers keep on this
  computer: it never signs in, downloads nothing, and leaves their files
  alone. A game you hid in its launcher is not listed. A game whose
  launcher keeps no cover shows its icon and name.
- **Applications** lists the applications on this computer. `Enter`
  starts one. On Linux, drop or paste an application's file there, or
  choose Install… in the file's menu: an AppImage, a Flatpak, or an
  archive holding a program. Skwir runs nothing to look at it, and shows
  first, for each file, what it is, which application it replaces and
  what it would open. It is installed for you alone, without a password,
  and Undo takes it away again; a Flatpak you had already is updated, and
  that stays. On Debian, Fedora, Arch and the systems made from them, your
  distribution's own packages (`.deb`, `.rpm`, `.pkg.tar.zst`) are
  installed for everyone by apt, dnf or pacman, once the system asked for
  an administrator's password. The review says what else would be
  installed, updated or removed with one, whether it is older than what
  you have, and whether anybody signed it. One that cannot be installed,
  for want of another or because another is in the way, says so at once.
  Settings you changed stay as they are. This needs Skwir installed by
  your distribution's package too, and a program of your desktop's that
  asks for the password: most start one, and on Hyprland or Sway you may
  have to install a polkit agent.
  Where your desktop has an installer of its own (Mandara's), any other
  file opens in it, and each uninstalls what the other installed. `Delete`
  uninstalls: what is yours alone, to the trash or by Flatpak; what a
  package brought, by the package manager, with the password again, and
  Undo does not bring that back. It first says which other applications
  the package brought, or what still needs it. Your settings and
  documents stay. On a Mac it moves the
  application to the Trash; on Windows, uninstall in Windows' Settings.
- **Drives** are listed mounted or not. Click one to mount it;
  middle-click to open it in a new tab. A locked one asks for its
  passphrase, and Remember in the keyring keeps it there for the next time
  (anyone who can open your keyring can then unlock the drive); Forget
  Passphrase in its menu removes it, once you answer Forget (Skwir cannot
  bring it back). A passphrase Nautilus remembered is used too, never
  removed. On Windows, a drive BitLocker locked opens Windows' own
  dialog, whose "Automatically unlock on this PC" is Windows' to keep. A
  drive mounted for you has an eject button, which writes out what is
  pending and unmounts it; while a copy of Skwir's is still under way
  there, Eject names it and unmounts nothing.
- **What an encrypted drive or vault leaves here.** Skwir
  keeps thumbnails and previews of its files as it does of any, encrypted,
  so that they are there at once the next time and nobody reads them
  while the drive is locked. Their key is a small hidden file on the
  drive (`.skwir-cache-key`). For a drive that is somebody else's, choose
  Key in my keyring, which writes nothing on it, or Not kept: in Settings,
  Previews of encrypted drives, for every drive, or in one drive's menu,
  Cached Previews. Forget Cached Previews there deletes the key and what
  it protects. Not protected keeps them as any file's: pictures and names
  can then be read here while the drive is locked. A tab left on such a
  drive is kept for the next start by the drive's name alone. Its files
  are in no index and shown to no agent, and it has no Index Its Names.
  Thumbnails an earlier Skwir left in the desktop's cache are deleted as
  the drive is first opened; deleting is not erasing, and a backup of
  your home folder may still hold them. Other programs keep their own.
  Files encrypted one by one (an fscrypt folder on Linux, EFS on
  Windows) have their previews kept in memory alone, unless the setting
  says Not protected. On macOS and Windows this is new and less tried:
  a drive is known encrypted as `diskutil` and `hdiutil` (a Mac) or
  Explorer (BitLocker's padlock) and VeraCrypt say.
- **Encrypted files** (with age or GnuPG installed; the Encryption
  plugin, among Tools). A file encrypted with age (`.age`) or OpenPGP
  (`.gpg`, `.pgp`, `.asc`) says in its preview for whom it is
  encrypted, and whether a key here opens it; open its row to see what
  it holds, asked its passphrase if one opens it. It is written out in
  memory on Linux; on macOS and Windows a readable copy is on the system
  disk, in your own temporary folder, while it is shown or edited (as
  what you open inside an archive on an encrypted drive is). Encrypt, in a file's menu, makes an
  encrypted copy beside it: With a Passphrase…, or For Me (the age
  identity chosen in Settings, Privacy, else your GnuPG key); age is
  used unless Settings says GnuPG or age is missing. Decrypt Here
  writes a readable copy beside it; Undo puts that copy in the Trash,
  where it stays readable until emptied. Edit Contents opens what an
  encrypted file holds in its usual application, and each time you
  save there, the file is encrypted again as it was; Done, in the
  notice that stays meanwhile, ends it and removes the readable copy,
  as quitting Skwir does (closed, Edit Contents brings the notice
  back). If the encrypted file was changed by another program meanwhile,
  or cannot be written, your changes are kept and a notice shows them,
  at the next start too. A file that could not be encrypted again for
  everyone who opens it cannot be edited: one for several age keys, as
  age does not say whose they are, one for a key that is not in your
  keyring, or one GnuPG made for a passphrase. Use Decrypt Here, then
  Encrypt. Quitting Skwir, or closing its last window, while you edit
  such a file asks first: save and close it in its application, then
  choose Finish editing. If Skwir is stopped before your last save was
  encrypted, the readable copy is kept and offered at each start: on
  Linux until you log out, on macOS and Windows until you move or delete
  it, readable on the system disk meanwhile. The original of a file you
  encrypt stays readable where it was. Move Original to Trash, beside
  Undo once it is encrypted, moves it there, unless it changed since or
  its encrypted copy is gone; it can be read in the Trash until you empty
  it, and a deleted file can sometimes still be recovered.
  Agents and scripts can encrypt (a plan, reviewed). An agent cannot
  decrypt or edit unless you turn on Let agents ask to decrypt files, in
  Settings, Privacy: it then asks each time, you allow each request and
  type any passphrase, and once a file is decrypted in a folder the agent
  can read it. It never sees the copy you edit. The switch covers agents
  connected to Skwir, not scripts or programs run on this computer, which
  can decrypt with your keys as you can. Folders cannot be encrypted yet.
- **Signatures.** A file with a signature beside it (`.sig`, `.asc`)
  says in Properties whether GnuPG finds it signed, by whom, and
  whether the file changed since; only keys already in your keyring
  are used, none is fetched. A file over 256 MiB, or on a server, is
  checked when you press Check.
- **Vaults.** A gocryptfs vault opens from its `gocryptfs.conf`'s menu
  (Unlock Vault), its password asked; Remember in the keyring keeps it
  there, and the vault then opens without asking while your keyring is
  open, for any program of your session too. Forget Password, in the open
  vault's menu or beside Unlock Vault in its file's, removes it, once you
  answer Forget. A vault moved elsewhere is asked again. It
  shows among the devices, and
  its eject button locks it again (refused while a program uses it).
  A Cryptomator vault (`vault.cryptomator`) opens in Cryptomator.
  Turning the plugin off locks what is not in use. Skwir does not open
  gocryptfs vaults on Windows yet.
- **Disk images.** Open as Volume, in an image's menu, attaches it as a
  drive and shows it: `.iso` and `.img` everywhere, `.dmg` on a Mac,
  `.vhd` and `.vhdx` on Windows. On Linux it is udisks that does, its
  passphrase asked where it is LUKS; on a Mac `hdiutil`; on Windows,
  Explorer's own. Remember in the keyring keeps an image's passphrase as
  a drive's, for copies of that image too; Forget Passphrase, in the
  image's menu beside Open as Volume, removes it. One an earlier Skwir
  remembered is forgotten from the open image's menu, or from Settings ›
  Privacy. A plain
  image is opened read only on Linux and a Mac, as opening it otherwise
  changes the file; an encrypted one can be written in. An image of a
  whole disk, with its partitions, is not opened yet. A VeraCrypt file (`.hc`, `.tc`) opens in
  VeraCrypt (Open in VeraCrypt), whose window asks its password.
- **A folder whose drive or server goes** stays in its pane, which says
  the drive was unmounted or removed, or the server disconnected, with
  Mount (Unlock for a locked drive, Connect for a server) and Go Home.
  Once it is back, mounted by Skwir or by any other program (Files,
  Dolphin, `udisksctl` in a terminal), the folder shows again by itself;
  on Windows, as the window comes to the front. Skwir's own Eject and
  Disconnect leave the panes as they are, the same way. Skwir keeps
  nothing open on a drive you can unplug, nor on a server, between the
  times it reads them, so another program's unmount is not refused
  because of a folder Skwir shows (on Windows, a folder shown holds its
  drive until its pane goes elsewhere). When GNOME or KDE asks to
  unmount one, Skwir first closes what it previews or plays there, and
  the terminal panel's shell leaves it; a copy of its own still under
  way there is named in a notice with Cancel. If an unmount from a
  terminal is refused once all the same, Skwir says it no longer uses
  the drive: unmount it again.

## Servers, phones and cameras

Skwir speaks no network protocol and keeps no password: a server's
folder is one a tool you have installed mounts (sshfs, GVfs, KIO's
kio-fuse, rclone, or your fstab's line), and Skwir shows it as a folder
it knows is remote.

- **Open an address** by typing it in the address field: `sftp://me@host/`,
  `smb://nas/share`, `dav://` or `davs://`, `ftp://`, `nfs://`, `afp://`,
  `s3://bucket/` (with your own AWS configuration; `s3://profile@bucket/`
  for a profile), `rclone://remote/` for one of rclone's remotes. The
  address completes the servers Skwir knows, and your ssh configuration's
  hosts. The tools are tried in the order Settings › Network › Opening
  addresses gives, among those installed: sshfs, kmtp (a phone KDE
  holds), GVfs, KIO (before GVfs on KDE's desktop), rclone, fstab. While
  it connects the pane says "Opening …", with Cancel.
- **Passwords** are asked in the window, and so is ssh's question about a
  server it has never seen. **Remember** keeps a password in your
  desktop's keyring, and a password Nautilus remembered is used too;
  Forget Password in the server's menu removes it, once you answer
  Forget. On KDE's desktop, KIO
  asks with KDE's own dialogs and uses the passwords KDE keeps.
- **Remembered passwords**, in Settings › Privacy, lists every password
  Skwir keeps in your keyring because you asked it to: of drives and disk
  images, vaults and servers, each named as your keyring names it. Forget
  removes one: click it twice, as Skwir cannot bring it back. While your
  keyring is locked the list says so, and Unlock Keyring opens your
  keyring's own window; Skwir never sees that password. A password
  another program keeps is not listed. An agent may ask to forget one,
  and you answer each in the window.
- **The Network section** of the sidebar lists the servers: those
  mounted, rclone's remotes, GVfs's and KDE's, and those you added.
  **Add Server…** (the section's menu, or Settings › Network) adds any
  kind: a server by its address, kept in Skwir's own list or, on KDE's
  desktop, in KDE's network folders, which Dolphin shows too (Settings ›
  Network says which); or one of rclone's remotes, a cloud storage among
  them, in forms made from what rclone asks. A bookmark of a server
  becomes one with **Keep as Server**. A server's menu has **Mount
  Options…** (read only, rclone's cache, bandwidth), **Connect at Login**
  (by your system's service manager, for a server that asks nothing at
  login), **Set Up Key Login…** (an SFTP server: your key put there
  once, over one login), Sign In Again…, Test, Edit and Remove.
  Settings › Network lists every server with the same actions. The
  section follows what other programs change, with no refresh: a remote
  `rclone config` adds, a network folder Dolphin adds, a place in
  Dolphin's sidebar, a folder mounted or unmounted from a terminal. What
  you add to KDE's network folders here shows at once in a Dolphin
  showing Network.
- **Nearby**, at the end of the Network section, lists the servers your
  network announces (a NAS, a Mac, a Windows PC), found by Avahi and wsdd
  while you look at it, and only then. A server's menu adds it.
- **Phones and cameras**: a phone plugged in for file transfer (MTP), a
  camera or a phone in its photos mode, and an iPhone are listed among
  the drives as soon as GVfs offers them; opening one mounts it, never
  plugging it in. A phone another program holds (KDE's kiod6) says so,
  and which. On KDE's desktop, a phone KDE holds opens through KDE
  itself, by Skwir's phone helper (it needs FUSE: fusermount3).
- **In a server's folder**, thumbnails show where the server is on your
  local network, and for small files elsewhere once a copy from it
  proved it fast; its menu's Thumbnails, or Folders and views ›
  Thumbnails in remote folders, choose otherwise. A server that stops
  answering says so above its files, with Go Back and Disconnect, and
  holds nothing else up. One whose connection is lost (an sshfs mount
  whose server went away) says so as a folder of it fails, above the
  files still shown, with Connect. `Delete` there deletes for good, and
  asks first: nothing of a server is carried to this machine's Trash.
- **Copies** to and from a server go in batches (through rsync over the
  ssh connection, sftp or gio where those are faster, several files at
  once), a large file comes down in several parts at once, and a copy
  within one server is made on the server. An operation a server stopped
  is retried from where it stopped (Retry, in its message), and goes on
  by itself once the server answers again.
- **Eject**, on a server's row, lets go of it, even one that no longer
  answers. Disconnecting a phone KDE holds lets go of Skwir's folder,
  never of KDE's hold.

## Searching

`Ctrl+F`, or the magnifier at the end of the address, searches the folder
shown and its subfolders as you type. A search is a place, with Back,
tabs and the sidebar like any folder. Its address keeps the folder's
trail and shows what it looks for as pills after it: click one to change
it, **+ Filter** adds one, and the text can be typed as is:

| Text | Finds |
| --- | --- |
| `report` | names containing "report" |
| `*.pdf`, `ext:pdf` | by extension |
| `kind:image,video`, `mime:application/pdf` | by kind or type |
| `type:dir`, `type:file` | folders or files only |
| `size>10M`, `size<1.5G`, `size>10MB`, `size<2MiB` | by size: `k`, `M`, `G` alone and `KiB`, `MiB`, `GiB` count 1024 to the next, `kB`, `MB`, `GB` a thousand, whatever the sizes shown are counted in |
| `modified>=2026-01-01`, `modified<7d`, `modified:this-week` | by date (`created:`, `accessed:` too) |
| `taken:2023-04`, `taken:2023-04-15..2023-04-17`, `taken>=last-year` | pictures and videos by when they were taken, as the camera's clock says |
| `#print`, `tag:Places/France`, `-#draft` | with a tag, or without (`"#3"` is a name) |
| `rating>=3`, `comment:holiday` | by rating or comment |
| `content:"it's here"`, `content:/re+gex/i` | files containing text or a regex; in a document, the Matched column says on which page (slide, section, chapter, sheet) first and on how many others, and the preview opens at that page or slide |
| `page:#beach`, `page:(#beach #sunset)` | archives with a page that has the tag, or one page with both; the Matched column says which, and the preview opens there. A comic's pages are counted; in any other archive, a page is a file inside it, said by its name. Tags are read where TagSpaces keeps them (`.ts` folders) |
| `about:"summer holidays"` | files whose names (and texts, when Settings › Index keeps what they say) mean something near, in any language, best first; in the folders the index of meaning keeps |
| `like:"notes/plan.txt"` | files nearest that one in meaning, best first, never the file itself |
| `near:45.0,6.0~5km` | files made near a point (a picture's position) |
| `in:"~/My Files"`, `depth:2`, `hidden:true` | where and how deep to look |
| `excluded:true` | in the folders searches leave out too (`node_modules`, tool stores) |
| `a OR b`, `NOT a`, `(a b)` | either, not, together |

- While you type, the address colors the terms it understands, completes
  their values (`kind:` lists the kinds, `#` your tags, `modified:` the
  periods) and says what it cannot read before you press `Enter`. Plain
  words that read as terms (`pdf last week`) are offered as such under
  the search of the words themselves.
- `Alt+Enter` searches the home folder instead. `Ctrl+D` keeps a search
  under Saved in the sidebar. The address offers your last searches when
  you press `Ctrl+F`; `Shift+Delete` forgets one, and Settings › General ›
  Remember recent searches turns that off. A saved or recent search runs
  as it was, without the filters you have on now.
- Over a search with tags, a bar of Quick filters offers what it can
  narrow to (the tags within, the files' kinds and years), each with a
  count; a choice is a filter that stays as you go. View › Quick filters
  shows the bar above the pane's files wherever it goes (each pane its
  own, as the timeline under them), and says why when it has nothing to
  offer.
- A search asks the indexes of names that run to go faster, and always
  checks the files themselves: skwird, Skwir's own
  ([skwir-org/skwird](https://github.com/skwir-org/skwird)), and
  plocate's database. Each answers only as far as it can prove, which the
  footer says, and where none answers, the search walks the folders. The
  desktop's index (Baloo) tells which files hold a tag, which a search
  then checks.
  - skwird comes with Skwir for Windows and macOS and in the Linux
    tarball, beside Skwir's own program. The `.deb` and `.rpm` packages
    recommend skwird's own, and the AUR lists it as optional; the
    AppImage has none. skwird's `.deb` and `.rpm` make a system user,
    `skwird`, for its system service, and start nothing. A skwird
    installed on its own (on the `PATH`) is used rather than the one
    beside Skwir.
  - Skwir starts the skwird beside it for searches and a drive's index
    only, and never has it start at login or at boot. If you did that
    yourself (`skwird logon add`, `skwird service add`), take it back
    with the same copy before you remove Skwir, or the system keeps
    trying to start a program that is gone. On Windows, removing the
    installed Skwir does it by itself: it stops the engine its skwird
    runs and takes back the logon task its skwird registered, leaving
    those of a skwird installed on its own. Updating it stops that
    engine too and keeps the task, but an update from a Skwir whose
    skwird has no `stop` (its `skwird.exe stop` answers with its usage)
    stops nothing: where that engine still runs (a search in the last
    minute, or the logon task), Windows replaces its files only at the
    next restart. The zip unpacks into a folder named by its version, so
    a newer one goes beside the older: before deleting a zip's folder, an
    update's included, run from it `skwird.exe logon remove --if-mine`,
    then `skwird.exe stop`, and, for skwird to start at logon again,
    `skwird.exe logon add` from the newer folder. A zip whose skwird has
    no `stop` knows neither command: run its `skwird.exe logon remove`,
    then end `skwirdw.exe` in Task Manager (or sign out and back in)
    before deleting its folder. On macOS, before moving the app to the Trash
    or running `brew uninstall --cask skwir`, run
    `/Applications/skwir.app/Contents/MacOS/skwird logon remove --if-mine`,
    then `/Applications/skwir.app/Contents/MacOS/skwird stop`, and
    `sudo /Applications/skwir.app/Contents/MacOS/skwird service remove`
    for the system service (the app's own path if it is elsewhere).
    `--if-mine` takes back only what that copy registered, its engine
    stopped first, and `stop` stops only that copy's engine: a skwird
    installed on its own keeps its own. Do not register skwird's system
    service from the copy beside Skwir: it sits in a folder your own
    programs can change, under a service that runs as the system.
  - Where skwird is missing, Settings › Index says so, with a button to
    the [download page](https://skwir.org/download#skwird), and a search
    by name that walked the folders of this computer for want of it says
    `no index` in its footer; a click there opens Settings › Index.
  - Below a folder skwird keeps live, the answer comes at once and up to
    date. Elsewhere in your home, skwird checks what changed first,
    about half a second.
  - plocate answers as its database was at its last update, and the
    footer says when (`as of Yesterday 03:00`): a file made or renamed
    since is not found. Search a folder to walk it.
  - Settings › Index chooses the folders skwird keeps live (your own
    folders and bookmarks, and those you add, or a folder's Keep Live for
    Searches), whether a search, or indexing a drive's names, starts
    skwird where it is not running, and the removable drives it indexes
    (skwird 0.2.0 or later). Skwir asks once as a drive is plugged in
    while skwird runs, and a drive's menu in the sidebar has Index Its
    Names. A drive's index stays on this computer, never on the drive,
    and Eject lets skwird go of it first.
- A word is found however its accents are written: `café` typed finds a
  name written with `e` and a combining accent, as macOS's programs
  often write names, and the other way round (from skwird's index with
  skwird 0.2.0 or later; walked with an older one).
- A search looks at hidden files when the pane shows them (`Ctrl+H`), and
  again as you turn them on or off; `hidden:true` always finds and shows
  them, `hidden:false` never does.
- A search walks past the folders tools fill with what they manage
  themselves (`node_modules`, `.git`, `~/.cargo/registry`, caches, the
  Trash), the kernel's own (`/proc`, `/sys`) and the Nix store:
  Settings › Exclusions lists them, by kind, each with what it
  holds, and lets you add your own files and folders (a name, a path, a
  pattern such as `*.log` or `cmake-build-*`, a name only where a tool's
  file is beside it, as `target` beside `Cargo.toml`; `?` or `F1` in a
  field lists how each is written) or turn skwir's off. The footer says how many it walked past; the where pill's
  Excluded files and folders, or `excluded:true`, searches them too, and
  so does a search of an excluded folder itself.

## Tags, ratings and comments

`Ctrl+Shift+G` edits the tags of the selection (`Ctrl+Enter` applies).
Properties (`Ctrl+I`, or `Alt+Enter` on a file) shows them with the rating
and the comment.

- **One press.** The menu of files and folders (a right click, or the
  Menu key) has a row of colored dots: the tags you pinned, then Red,
  Orange, Yellow, Green, Blue, Purple and Gray, ten at most. Press one to
  give the tag to everything selected, again to take it; the menu stays
  open for the next. A check says everything selected has it, a dash some
  of it, an outline that Skwir does not know: it has not read all of those
  files' tags, or could not. Of many files selected, it reads the first
  thousand it does not know; what you press is given to them all, and the
  next press takes it back from them all. The Trash has no such row. With
  the keyboard, `Left` and `Right` move along the row and `Enter` or
  `Space` presses. Any other tag is in Tags, just below.
  - Settings › Tags and notes › Tags in the files' menu shows the pinned
    tags and the colors, one of them, or no row. To have a tag of yours
    there, pin it to the sidebar; its menu there chooses its color.
  - A tag you already have is given as you spell it: `blue`, not `Blue`,
    where the files selected say so, or your pinned tag.
  - On a Mac the colors are the Finder's own tags, by the names it shows
    them by (`Rouge` on a Mac in French). On Linux and Windows, Skwir shows
    them in your language and writes their English names whatever it is, so
    a file tagged on one computer has the same tag on another. `Red` and
    `Rouge` are two tags, as they are to the Finder; renaming one to the
    other makes them one.
  - `F1` lists Toggle tag for each tag you pinned, and for a color once a
    file has it, to give one a key.
- **Where they are kept.** Where other applications keep them: the
  file's extended attributes (as Dolphin does), XMP sidecars
  (`photo.jpg.xmp`, as darktable and Lightroom do), a Mac's tags and its
  `._` files on drives without attributes, TagSpaces' sidecars, and tags
  in names (TagSpaces' `name[a b].ext` where you use TagSpaces;
  filetags' `name -- a b.ext` once turned on). Settings › Tags and notes says
  which to read and which to write. When two disagree, the latest change
  wins and Properties says so.
- **Tags in names.** Notes › Tags into Name and Tags out of Name, in the
  menu of a selection, rename files to hold their tags or to drop them.
  With a name's Write set to Update existing, adding or taking a tag
  also renames a file whose name already holds tags (`IMG[vacation].jpg`
  becomes `IMG[vacation alps].jpg`), and Undo takes back both. A name
  holds no spaces or categories; those stay in the other stores.
- **Categories.** A tag named `Places/France/Paris` is within
  `Places/France` and `Places`: a search for `Places` finds it. A
  category can hold one tag at a time (Status: Draft, Done).
- **Tags are places.** `tags:/` lists every tag in your home folder, each
  a folder of its files: hidden ones too, shown when hidden files are
  (`Ctrl+H`), outside the folders searches leave out. `Alt+G`, or the Tags button at the end of the
  address, shows the tags of the folder you are in (and back).
  - Drop files on a tag to tag them; `Delete` takes the tag off the
    selected files.
  - `Ctrl+Shift+N` makes a new tag inside the one shown; `F2` on a tag
    renames it everywhere, as a plan to review.
  - Pin the tags you use to the sidebar. `Shift+click` a pinned tag to
    narrow what is shown to files that have it; `Alt+click` to show its
    files in the folder shown.
  - Find in a tag as in a folder: `Ctrl+Shift+F` filters the tag's own
    files and the tags within it, `Ctrl+F` every file within it too
    ("With sub-tags"; at the top, every tagged file). Words filter as
    you type; `content:` and other terms that read the files search the
    tag when you press `Enter`.
- **Tags in your language.** Where files are tagged in another language
  (`blue_hair`), add a dictionary in Settings › Tags and notes › Tag
  translations (under More settings), and Skwir shows its translations
  (`蓝发`) wherever it draws a tag. Your files keep their tags, and so do
  searches: typing either one after `#`, or in the tag editor, finds the
  tag. Translated tags shows the translation, both, or the tag; pointing
  at a tag always says both. Skwir comes with no dictionary, and says only
  the seven tags named after colors in your language by itself (not on a
  Mac, where the Finder names them).
  - A dictionary is a file of yours, read again when it changes: a CSV
    file (UTF-8) with a tag and its translation on each line, or a JSON
    object of them. With more columns, the first line names them: `tag`
    or `name`, and `translation`, `label` or `description`; a JSON list
    of records names its fields the same.
  - Add several, and the first in the list that has a tag names it: put a
    file of your own corrections above a large one. Drag them to change
    their order.
- **Copies keep them**: tags, rating, comment and where a download came
  from, even onto a drive without attributes (Settings › Tags and
  notes). A move always keeps them.
- **On several machines.** Attributes stay on the disk that holds them:
  most cloud folders and sync tools drop them. Two ways take your notes
  to your other machines:
  - Where the files themselves travel (Syncthing, Nextcloud, Dropbox, a
    drive, rsync), set Settings › Tags and notes › XMP sidecars › Write to
    Create: each file you tag gets a `photo.jpg.xmp` beside it, which
    goes where the file goes, and which darktable, digiKam and Lightroom
    read too. For files tagged before, select them (a `tag:` search finds
    them all) and choose Make notes agree in the palette.
  - Where only the notes should travel (a library each machine holds a
    copy of), Settings › Tags and notes › On several machines keeps them
    the same. On each machine, set **Sync folder** to one folder they all
    reach: a sync tool's (`~/Sync/Skwir`), a server's opened in Skwir
    (WebDAV, SFTP), a git copy. Then add your library under **Folders
    synced**: it may be elsewhere on each machine, as its name pairs it
    (give it one where the folders are named otherwise). Sync Now (or
    Sync notes in the palette) merges your notes with the other machines':
    what was added, changed or removed on one follows on the others, and
    of two changes the latest stands. What it changes here is shown for
    review first; Undo puts this machine's notes back, and leaves the
    others' alone.
  - Each machine writes a small text file of its own in the sync folder
    and only reads the others', so sync tools and git never find two
    versions of one. An older or an emptied file removes nothing: a
    removal counts only where it is written. Notes gone from a file
    without Skwir removing them (another application did, or a copy lost
    them) are removed elsewhere only by a step you see in the review, and
    a file downloaded again gets its notes back. A file you rename takes
    its notes along; rename it on the other machines too, as they know it
    by its name and folder. Tags kept in file names stay in the names.
    Skwir never connects to
    a server for it and keeps no password.
  - **Sync automatically**, under the list, does it while Skwir is open:
    what you change is shared a few seconds later, and what another
    machine changed is applied as its file arrives, without a review.
    History lists each sync that changed files here, and undoes it;
    `Ctrl+Z` never does. Two things wait for you to look them over: a
    folder's first sync, and notes lost or replaced outside Skwir (a file
    changed for an older copy). Tags
    given by other programs are found when you come back to Skwir, but
    for a library on a server, which is not looked through unasked: use
    Sync Now. The switch says when it last synced and what waits.
  - **Your tags' colors, pins and one-at-a-time categories** are the same
    on every machine too, the latest change of each standing: turn off
    Colors, pins and categories too to keep them apart. A tag dictionary
    put in the sync folder, then added on one machine, is used on all of
    them. They go with your notes: with no folder synced, neither do they.
  - **With git or WebDAV**, which follow no folder by themselves, set
    **Command to run**, under the list: Skwir runs it in the sync folder
    before reading the other machines' files and after writing its own,
    every two minutes at most when it syncs automatically, so a change
    takes a few minutes to reach another machine. The tool uses
    its own sign-in, set up beforehand; a command that fails is said, with
    its message, and nothing is lost: it is run again later.
    - A git repository (GitHub or any other), once cloned, with a first
      commit pushed, and `git push` working without asking a password (an
      SSH key, or git's credential helper):
      `git add -A && git commit -qm Notes; git pull -q --rebase && git push -q`
      Make it a private one: it holds your files' names, tags and
      comments.
    - WebDAV (Nextcloud, a NAS), with [rclone](https://rclone.org), once
      `rclone config` has made a remote, here named `dav`, and the server
      has a folder, here `Skwir`:
      `rclone copy -I --include "*.$SKWIR_MACHINE.jsonl" . dav:Skwir && rclone copy --update --exclude "*.$SKWIR_MACHINE.jsonl" dav:Skwir .`
      It sends this machine's files, which Skwir names to it, and fetches
      the others'; on Windows, write `%SKWIR_MACHINE%`. A tag dictionary
      goes in the server's folder.
      A WebDAV folder opened in Skwir needs no command: choose it as the
      Sync folder.
- **A folder's own icon.** Change Icon… in a folder's menu gives it one
  of the icon theme's icons (the grid opens on its folder icons) or a
  picture (under More options), shown in every view and, for Home, your
  folders and bookmarks, in the sidebar. It is kept in the folder's
  `.directory`, as Dolphin keeps it: it goes where the folder goes, and
  Dolphin shows it too. Undo puts that file back as it was. On a server,
  a folder's icon is read only where its thumbnails are. On Linux for
  now; the plugin is Folder icons, in Tags and notes.

## Previews

`Space` peeks at a file (the arrows walk the files, `Space` or `Escape`
closes; on a film or a track `Space` plays it instead, and
[its keys](previews.md#keys) say the rest); held, it peeks until let go. `F11` (or `Ctrl+Shift+Space`) opens the preview panel, which
follows the selection. Each kind of file has its tools in the panel's
bar. Skwir previews text and code, Markdown, tables, structured data,
PDFs and office documents, books, comics, e-mail, notebooks, pictures,
audio and video, fonts, 3D models, circuit boards, maps and tracks,
archives, and the bytes of any file.

Above the preview, a header names the file: its icon, its name, its
type, size and date, its rating and tags. To give the preview its room,
right-click the header and choose **Hide Header**; **Settings › Folders
and views › Header above the preview** shows it again. Properties then
starts with the file's name and type. Peek and the file viewer (`skw`)
have a setting of their own beside it, **Header in peek and the file
viewer**, which takes their buttons away with the header: `Escape`
still closes them.

- **Pictures** are drawn at the size they are shown, as sharp as the
  screen allows, however large the picture: zoomed in, a photo stays
  sharp. Stepping through photos is quick: the next one is read ahead and
  those just seen are kept, and a large one shows at once, blurred for a
  moment. JPEG XL, HEIC, AVIF and a camera's raw file (by the photo the
  camera stored in it) are shown as any picture is, thumbnails included.
  HEIC and AVIF need the `skwir-heif` package, which `skwir` installs,
  where Skwir comes from the Linux packages (HEIC on Fedora with RPM
  Fusion's `libheif-freeworld` too); on Windows
  and macOS they are shown as the system's thumbnail draws them, at most
  1024 pixels. [Previews](previews.md#pictures) says which raw files are
  read. A document's or a comic's page zoomed in is drawn sharp at that
  zoom too, however tall the page.
- A folder shows its README in the preview, or the cover of an album or
  of a photo folder (`cover.jpg`, `folder.jpg`), when it holds one: the
  folder selected, or the one you are in while nothing is selected. Its
  card, its count and its Properties stay the folder's; the bar's × leaves
  the file for the folder's count. Settings › Folders and views › Previews
  turns it off or changes the names looked for: add any name or pattern
  (`index.html`, `*.nfo`), remove one, drag one to move it in the order.
  A file Skwir cannot preview is passed over for the next one found. The
  More menu of the file shown has Files shown for folders…, which opens
  that list.
- **History**, in the bar of a folder or a file in a Git repository,
  lists the commits that changed it; the repository's top folder draws
  the graph of its merges. A commit opens as its patch below the list,
  and the arrows walk the commits. Right-click a commit to copy its
  hash (whole, or short as shown) or its summary. Chosen on a folder, History stays on
  for every folder in a repository until you turn it off; on a file, it
  is for that file. A file's history follows it across its renames.
- A table (CSV, a spreadsheet, a database, JSON Lines) sorts by a
  column when you click its header. Drag the edge at a header's right to
  widen or narrow its column, and double-click it to fit the column to
  its content again; the widths stay while the file is shown. A CSV is
  split by the separator the file uses (comma, semicolon, tab or pipe).
- Text, tables and bytes open at the size Settings › Reading says, one
  for what is read and one for code (Reading text size, Code text size).
  The bar's − and + (or `Ctrl+=` and `Ctrl+-` in the preview) change the
  file shown only; its menu goes back to the size Settings says.
- A file shown other than as written (Markdown, a table, a map, JSON
  formatted) has **Source** in the bar: lit, it shows the file's own
  text; pressed again, the rendered view.
- A text file of any size opens whole, numbered from its first line;
  Find and Copy see all of it. More › Wrap lines (`Alt+Z`) lets long
  lines go on sideways.
- A link in a document opens with a click; an address found in plain
  text with `Ctrl+click`.
- Once clicked, a preview takes the arrows, as a PDF reader does: Up and
  Down scroll, Left and Right scroll sideways when it is wider than the
  panel, or else turn the page or the chapter.
- A document opens again at the page you left it at, whatever its name
  has become, and a thin bar under it in the folder says how far you
  read it; read to its end, it opens at its first page again. Nothing is
  remembered of files on encrypted drives, and turning off Settings ›
  Plugins › Reading progress remembers and shows nothing.
- **Contents** (the bar's first button) lists a document's outline, a
  book's chapters, a file's headings or a history's tags, the part you
  are in highlighted as you read (in a history, the release the commits
  at the top went into). Choosing a part goes there and closes them; the pin keeps
  them open beside the text instead, from chapter to chapter and file to
  file, and is remembered.
- `F` shows a picture, a document, text or a film on the whole screen;
  the arrows go to the next picture or page, and `Space` plays the
  folder's pictures as a slideshow.
- Music and video can keep playing while you browse, in a player at the
  foot of the panel, steered by the desktop's media keys.
- **Play**, in a file's menu, plays without opening the preview: music in
  that player (the tracks selected, in their order, or a playlist's; a
  song alone with the rest of its folder after it), a film in the large
  preview `Space` opens. The file playing has a speaker on its icon in
  every view, the pause bars while paused; a click on it pauses or plays
  on.
- Some kinds need a program Skwir does not carry; Settings › Plugins says
  which, and what to install.
- **Print…** (`Ctrl+P`, the file's menu, the preview's More menu) prints
  a file as its preview shows it: a PDF as it is, an office document as
  its pages, a text or source file numbered and colored, a table with its
  header on every page, a Markdown document or a book as it reads, a
  picture fitted to the page. Skwir's dialog asks first:
  - **To**: a printer, or a PDF (Undo puts it in the trash). **Save as**
    is where the PDF goes, folder and name in one line: beside the file
    by itself, its name but `.pdf` selected, so typing renames it. Type
    a folder from `/` or `~` and its folders are offered in a list under
    it as you type: Tab fills in what they share, highlights the first,
    then takes it; Down goes into the list; Enter saves what is typed. A
    folder chosen keeps the name, and Ctrl+Z takes it back; Alt+Up goes
    to the folder above. The button beside it, or Down, offers the other
    pane's folder, the folders chosen before (those still there, kept
    from one run to the next) and the sidebar's places and bookmarks; a
    press anywhere else in the dialog folds the list. Choosing PDF with
    a click puts the keyboard in Save as, the name selected, ready to be
    typed over. Leave it with a folder and no name, and the name comes
    back. A name alone saves beside the file, `.pdf` added when left
    out; the name follows the layout (`notes (booklet).pdf`) until you
    type one. Said under it: a name already there (saving then asks
    whether to replace it); a folder that is none, a relative one or a
    name no file can have, which also hold Save back. Several files
    saved a PDF each take a folder alone, each named after its file.
    The folder you choose is kept for the next PDF.
  - **Pages**: all, the page the preview shows, what is selected in it,
    or pages typed (`1-3, 7, 10-`).
  - **Layout**: as shown, or a booklet, its pages in the order they fold
    in. **Pages a side**: two (the sheet folded once; the sheets, put one
    inside the other, read in order; one booklet, or sets of 16 or 32
    pages), four (folded twice, its top fold cut open: 8 pages a sheet)
    or eight (folded three times, its closed folds cut: 16 pages a
    sheet; the sheets put one after another). Each is drawn with the
    pages where they land; the top row's pages print upside down, which
    folding sets upright, and the folds are marked in the margins. Skwir
    says how to fold when it is done. White margins can be trimmed. A
    text, a source file or a Markdown document is laid out at the size
    of its page on the sheet, its text not shrunk.
  - **Paper**, saving a PDF: A4, Letter, A5, A3 or Legal, your system's
    first. Printing, your system's dialog chooses it.

  Up and Down (or Space) change the choice that has the keyboard, Enter
  prints. A printer is then chosen in your system's own dialog, with the
  paper, the copies and the sides. On a printer of one side, print a
  booklet's odd sides, turn the sheets over, then the even. The dialog
  opens on what you chose last.
- **Several files** selected print as one job, in their order, the pages
  counted through them all, a booklet folded of them all; one that shows
  nothing printable (a song) is left out and said. Saved, they make a PDF
  each or one of them all. With pictures among them, **Contact sheet**
  prints them several to a page, each named under it. With nothing
  selected, **Print Listing…** (the menu of the files' background,
  `Ctrl+P`) prints what the pane lists, wherever it is (a folder, a
  search, a tag, the Trash, Recent), as it shows it, filtered or not, in
  its order, as a table of names, kinds, sizes and dates; where its files
  come from several folders, the folder each is in, and in the Trash
  when each was deleted. Saved, its PDF goes in the folder listed, a
  search's in the folder searched, a tag's in its folder, anything else
  in Documents, unless Save as says otherwise. A saved PDF's notice says
  the folder it went in, with **Show** when no pane shows that folder.
  From a script, with or
  without the window open:
  `skwir cmd --apply print.save_pdf '{"entries": ["/path/to/notes.md"]}'`
  (`"together": true` makes one PDF of several files; `"pages": "1-3"`;
  `"layout": "booklet"`, `"contact_sheet"` or `"listing"`; `"dest":
  "/a/folder"` saves it there, `"name": "notes"` as `notes.pdf`; `"per_side":
  4` or `8` for a booklet; `"paper": "a5"`, `letter`, `a3`, `legal`). A PDF saved
  can be made smaller as it is saved: **Smaller file** in the dialog,
  `"smaller": "screen"` from a script.
- **Reduce Size…** (Compress in the menu of pictures and PDFs, the
  preview's More menu) makes a smaller copy beside each file, named
  after it with “(reduced)” and of its kind (`scan (reduced).pdf`), the
  file itself untouched (Undo puts the copy in the trash). Choose how small:
  - **Lossless**: nothing re-encoded at a loss; what a PDF stores twice
    kept once (a form's fields often share an appearance), a scan's
    black-and-white pages written as JBIG2.
  - **Print**, **Screen**, **Small**: pictures at most 3840, 1920 or
    1280 pixels across; a PDF's images at most 300, 150 or 96 dots per
    inch, as drawn on its pages.

  **In gray**, **Remove location and camera details** (a photo's date
  stays) and **At most** a size (`2 MB`: smaller steps are tried until it
  fits) are offered beside. A PDF keeps its text, links, forms and
  outline: only its images change, and a page that would look different
  keeps its own. A copy that would not be smaller is not made, and a
  PDF protected by a password or signed is left as it is; Skwir says
  so. From a script:
  `skwir cmd --apply shrink.reduce '{"entries": ["/path/to/scan.pdf"], "quality": "small"}'`.
- **Convert To** (the menu of pictures and documents) makes a copy of each file in
  another format beside it, named after it with the format's ending
  (`photo.webp` → `photo.png`), the file itself untouched (Undo puts the
  copy in the trash). It reads PNG, JPEG, GIF, WebP, BMP, TIFF, ICO,
  TGA, the Netpbm formats, QOI and SVG, and writes PNG, JPEG, WebP
  (without loss), TIFF, BMP or a PDF of one page. JPEG asks its quality
  (Best, High, Medium); the others convert at once. The copy is upright
  as the picture is shown and keeps all its format can: its colour
  profile, its date, camera and location, its depth and transparency.
  What it cannot keep is said after: transparency put on white in a
  JPEG, only an animation's first frame, details a format has no room
  for. Where ImageMagick is installed, it reads what Skwir does not (a
  camera's raw file, a Photoshop or GIMP image, HEIC where it reads it)
  for Skwir to convert. **Leave out where pictures and films were taken**
  (Settings › Privacy) keeps the location out of the copies of pictures,
  films and sound. Documents
  are converted by the programs installed: LibreOffice turns an office
  document into a PDF or another format of its kind (a letter into DOCX
  or ODT, a spreadsheet into XLSX or ODS, slides into PPTX or ODP);
  Pandoc turns Markdown, reStructuredText, Org, LaTeX, HTML, DocBook, a
  notebook or a word processor's document into DOCX, ODT, a page (HTML,
  its pictures in it) or Markdown, and into a PDF where LibreOffice is
  too. A PDF's or a DjVu's pages become pictures in a folder named after
  it, a page each (Poppler, DjVuLibre), and a DjVu a PDF. Sound and
  films are converted by ffmpeg: a song to MP3, Opus, FLAC, WAV or M4A
  (its cover kept where the format keeps one), a film to MP4 or WebM
  or its sound alone, what the new format holds as it is copied rather
  than encoded again. Pictures become AVIF, HEIC or JPEG XL where
  ImageMagick writes them (a Mac writes HEIC itself), and books EPUB,
  AZW3, PDF or DOCX where calibre is installed. A format
  nothing installed reaches is not offered; asked by a script, the
  program to install is said. From a script:
  `skwir cmd --apply convert.to '{"entries": ["/path/to/photo.webp"], "to": "png", "location": false}'`.

[Previews](previews.md) lists every kind of file with its tools, keys
and requirements.

### A file's preview from a terminal

`skwir view notes.md`, or `skw notes.md` for short, shows a file's
preview in a window of its own: the same preview, with the same tools,
and no file manager around it. `skw` comes with the Linux packages, Nix
and Homebrew; the tarball holds it, to link beside `skwir` as the
[README](../README.md#any-other-distribution-appimage-or-tarball)'s
steps do; for the AppImage, make a link named `skw` to it. Windows has
none: run `skwir.exe view` from the folder Skwir is installed in.

- **Stepping:** the arrows go to the next file of its folder, in the
  order Skwir shows that folder in (over a film or a track you play,
  Up and Down do, and Left and Right seek). Given several files
  (`skw *.jpg`), they go through those.
- **Back and Forward:** a link in a document to another file shows that
  file there; `Alt+←` goes back to the one you came from, and `Alt+→`
  forward again, as do the mouse's side buttons and the arrows at the
  start of its bar.
- **Keys:** `F` shows the preview on the whole screen; `Ctrl+P` prints
  it; `Escape`, `Ctrl+Q` and the × close the window; `F1` lists the
  rest.
- **More:** the menu opens the file in another application (Open With
  and its applications), prints it, or shows it in Skwir, its folder
  open and the file selected. Printing asks first in Skwir's Print
  dialog, as the file manager does: a printer or a PDF, the pages, as
  shown or as a booklet.
- **Properties:** the button in its bar shows what Skwir knows of the
  file, as beside the file manager's preview. A link in a document opens
  in your browser. Nothing there changes the file: it is for viewing.
- **Standard input:** `skw -` shows what is piped in, whatever it is:
  `curl -s https://example.org/logo.png | skw -`. It is kept in Skwir's
  cache while the window is open, 1 GB at most.
- **No file named:** the system's dialog asks which.

With Skwir open, the window is that Skwir's: it opens at once, and the
terminal waits until it closes (`Ctrl+C` there closes it). With none
open, with `skw --new-instance`, and always on macOS, it is a program of
its own that starts only what showing a file needs and ends with its
window; the terminal waits for it all the same. It is in Skwir's own Open
With for every file, as **skwir view**, and so is KDE's, after the
applications of the file's type. GNOME's offers it only for files of no
known type; where a file manager lets you type a command, `skwir view`
opens any file.

## Properties

`Alt+Enter` (or `Ctrl+I`, or Properties at the end of the context menu)
shows everything known about the selection in the panel, under the
file's name: its exact size and the room it takes on the drive, where it
is, who owns it and who may use it, its times, your notes, and the drive
it is on. On the folder's background it describes the folder shown. A
click on a row copies what it says (its Path, its Folder).

- **What a folder holds** is counted when you ask: Properties counts it
  at once, or click Count. The total grows as it goes; Stop keeps what
  it has. A file with several names counts once; a drive mounted inside
  is said, not counted.
- **Several selected**: how many of each kind, their total (Count when
  folders are among them), and the owner, group and access they share.
- **Who may use it**, in words: what its owner, its group and others
  can do, who can run it, and the mode as `chmod` writes it. Change…
  beside each changes it, the mode's saying as you type what it comes to
  (`?` or `F1` there: how a mode is written); on a folder, Also everything inside (`Alt+A`)
  reaches what it holds, giving folders inside what they need to be
  opened and leaving files as runnable as they were. Allow running makes
  a script or an AppImage a program. The group goes to one of yours; the
  owner stays (giving a file away needs an administrator). Undo takes a
  change back. Files that are not yours, in the trash or on a read-only
  drive say why they cannot change.
- Flags the system keeps say why a file resists: Immutable (no one can
  delete it), Append only, Compressed, Encrypted.
- **Opens with** names the application a file's type opens with; Change…
  makes another the default for every file of that type (Undo in the
  message takes it back).
- **Checksums** (folded until you open them): SHA-256, MD5 and BLAKE3,
  each computed when you click Compute. Copy puts one on the clipboard;
  Compare with copied says whether a checksum you copied (from a
  download page, or `sha256sum`'s line) is the same.
- A click on a group's title folds it, for every file from then on;
  Checksums and the drive start folded, the drive's title still saying
  which and how much room is free.
- What a row can change (Change…, Edit…, Copy) shows when the pointer is
  on it; Count, Compute and Add… are always there.
- Over a preview, Properties takes at most half the panel (beside the
  preview when the panel is at the bottom) and scrolls; drag the line
  between them to give either more room (brought near half way, it stays
  there), double-click it to share evenly again. `Alt+Enter` again gives the room back to the preview.

## The terminal

`F4` opens a terminal at the bottom, in the folder shown. It follows you
as you move, and the pane follows a `cd`. `Shift+F4` opens your desktop's
terminal there instead. `Ctrl+click` a path printed in the terminal to go
to it; `Ctrl+Shift+O` labels the paths for the keyboard;
`Shift+PageUp`/`Shift+PageDown` scroll. `Ctrl+Shift+C` and
`Ctrl+Shift+V` copy and paste (`Ctrl+C` stays the program's), and
`Ctrl+Shift+A` selects everything. Selected text is also the primary
selection, pasted by the middle button and `Shift+Insert`. The right
button or the `Menu` key opens the terminal's menu: copy, paste, a
link's own items, clearing the history. Drop files on the terminal, or
press `Ctrl+Shift+Enter`, to type the selected files' paths at its
prompt, quoted for your shell.

## Keys

Settings › Keyboard lists every action with its keys, by where they
work. Type in its filter what an action does or its keys (`rename`,
`ctrl+t`, `Ctrl Shift`) to narrow the list, or press the keys with **Find
by keys**. Click a key to change or free it, or **+** to add one, then press
the keys (or type them, for those your desktop keeps); before you save,
it says what those keys do now there. **New shortcut…** binds a command
that needs a value, such as a folder to go to; **Changed by you** lists
what you changed, each with a way back to Skwir's keys. A shortcut of
a plugin you turn off waits for it. Settings › Plugins › **Vim keys** (off by default) gives the
file list yazi's keys: `hjkl` to move, `Space` to pick, `v` for a range,
`y`, `x`, `p` to copy, cut and paste, `/` to find, and `g` and `,`
sequences. While it is on, typed letters no longer jump to names. `F1`
lists what applies where you are, by topic, an action's keys on one
row; type to narrow it, and to find what the other places' keys do too. **All shortcuts…** opens Settings ›
Keyboard with what you typed. After the first key of a sequence a hint
shows what can follow.

## Settings

`Ctrl+,` opens them. A change applies at once; there is no Save button.
Each page shows the few settings most people look for; **More settings**
at its end shows the others, and stays open once opened. The search
finds every setting, and a setting you changed always shows. **Changed
by you** lists what differs from how Skwir comes, settings and plugins,
each with its way back.

Settings are grouped by subject, whichever plugin brings them:

| Page | What it sets |
| --- | --- |
| General | The language Skwir speaks (Automatic, your system's, else English; French, Italian, Brazilian and European Portuguese and Simplified Chinese are drafts so far, which the window says), what Skwir does at startup and with folders other programs open in it, on Linux whether it is the default file manager and answers other programs' Open and Save dialogs ([below](#skwir-for-other-programs)), with tabs, the split and the path above the files, with what you drag and drop, and what is new after an update (Updates) |
| Appearance | How it looks: theme, your desktop's colors or Skwir's palettes, the font, the text's size (the whole window's, and the file views' of their own), icons, dates |
| Folders and views | The order of folders and files, how sizes are counted (Decimal, a thousand bytes to a kilobyte as disks are sold; or Binary, 1024), the grid, the list's columns, thumbnails |
| Tags and notes | The tags the sidebar suggests, tags kept when copying, companion files, dictionaries of your tags in your language, and where tags, ratings and comments are read and written |
| Reading | How documents, books, comics, Markdown, text and code read, and the engine that reads each kind |
| Pictures and media | The slideshow, audio and video playback, 3D models, the maps' background |
| Terminal | The terminal's shell and history, and the shell commands on the selection run in |
| Network | Every server of the sidebar's Network section (added, edited and removed as from their menus), where those added by their address are kept, and the tools that open an address, in the order tried |
| Privacy | What leaves the machine: whether a copy downloaded from the website asks it for new versions (Updates); what agents never see is on Exclusions |
| Index | skwird's index of names: whether a search starts it, the folders it keeps live, and the removable drives it indexes; the folders Skwir indexes itself, what texts say included, and its index of meaning (whether it also keeps what texts say, and how much of each) |
| Exclusions | The files and folders skwir leaves out, by kind: of searches and tag counts, of what agents see |
| Plugins | Every plugin by group, each group with its switch; what each may do and needs; whether what later versions add turns on |
| Keyboard | Every action and its keys, changed where they are listed |

A plugin from outside Skwir with options of its own has a page of its
own, listed under the others.

**Plugins come in groups**: Essentials, always on (browsing, searching,
copying, moving, renaming, the Trash, opening files, archives, pictures'
thumbnails), then Documents and reading, Audio and video, Maps, 3D and
circuits, Tags and notes, Remote folders, Finding and overview, and Power
tools, each with a switch on the Plugins page. A plugin is on when its
group's switch and its own switch both are: a group turned off keeps
what you chose for each of its plugins, and brings them back as they
were. A group says which of Skwir's helper programs it lacks, if any, and
the package that installs each where Skwir came from the Linux packages
(`skwir-documents installs it`), or the flag of Skwir's Nix package.
At its first start, or the first after the update that brings groups
if you never turned a plugin on or off, Skwir asks once whether
to keep everything, start from the essentials only, or choose on the
Plugins page; you can change your answer there at any time. With **Turn
on what later versions add** off, an update turns nothing on by itself:
what it adds waits there, marked New.

**Exclusions** lists the files and folders Skwir leaves out, in
categories (Secrets, Version control, Build output, Toolchains…), for
one role at a time: **Excluded from** Searches and tags (never walked
by searches, tag counts and the timeline) or Agents (never named or read
for an agent, a plugin from outside or a model). It opens with every
category folded, a heading each with its counts and its switch: a click
on a heading folds or unfolds it, a typed filter and **Changed** show
what they find unfolded, and Privacy's **Exclusions…** opens it on
Agents with Secrets unfolded. A category's switch turns its exclusions
on or off for that role; an exclusion's tick does it for one, and one
whose category is off says so. A change is saved as you make it and
said under the list; tick or switch again to take it back. Skwir's
exclusions can be unticked, moved to another category or duplicated
into one of yours, never changed; **Changed** shows what differs, each
with Reset. A row's menu (its ⋯, a right click, the Menu key) is the
window's: **Move to** opens beside it as you rest on it. **Add…** takes
a name, a path, a pattern (`cmake-build-*`, or `regex:` over the path
written with `~`), a name beside a file (`target` beside `Cargo.toml`)
or the file a folder holds (`.nosearch`), and says what it means and
whether it is on this computer; **Only on this computer** hides the paths
that are not. A path may start at a variable, as your shell writes one
(`$CARGO_HOME/registry`, or `${CARGO_HOME:-~/.cargo}/registry` with what
stands for it unset), and Skwir's own follow the variables their tools
read: those your login shell exports too, which Skwir asks it for once
its files change (**Read your shell's variables**). Keyrings, password
stores and browsers' profiles are told by what they hold, wherever you
moved or copied them. Letting agents read what is excluded from them asks
first, and an agent may never do it. The arrows walk the list, Left and
Right fold, Space turns a switch or a tick, Delete removes one of yours,
and the Menu key opens a row's menu.

On Linux, Skwir wears the colors your desktop's settings name: on
Plasma its color scheme, on LXQt its palette, on Omarchy its theme,
elsewhere the colors of the GTK theme your desktop names (adw-gtk3,
Materia and most others; a theme whose styles are compiled into a
resource file, as Arc's are, names none Skwir can read), else GTK's own
theme, each with your own GTK style sheet laid over it as GTK lays it
(`~/.config/gtk-3.0/gtk.css`, else `gtk-4.0`'s: where desktop shells
such as Noctalia, Caelestia and Dux Shell write their colors), else the
color scheme qt6ct, qt5ct, qtengine or hyprqt6engine gives Qt's
applications; with the accent color your desktop's settings name
(GNOME's, or any desktop whose settings portal says one). It follows
them when you change them there, and when a shell writes its colors
again (a new wallpaper). Appearance ›
**Colors from** chooses: Automatic, GTK's or Qt's alone, as when you
set them up apart, or one of Skwir's palettes, each drawn beside its
name as a small window in its colors; Automatic says which it took
("Automatic (Plasma)"). While the list is open, the window wears the
palette you point at or move to with the arrows; Enter keeps it, Escape
goes back to yours. A scheme is one
look's: with **Theme** on Automatic, Skwir takes the look of a scheme
that has only one (Breeze Dark is dark), and the other look, chosen,
is Skwir's own with your accent. When your desktop asks for more
contrast, Skwir's colors give it, whatever these say. Skwir's own
controls stay as they are: it takes your colors, not another toolkit's
look (ADR-071).

Skwir's palettes are its own four, **Skwir** (its usual grays),
**Paper** (warm), **Slate** (cool) and **Black** (white, and true black
for screens that turn black pixels off), and eight its makers publish
for every application: **Solarized**, **Nord**, **Gruvbox**,
**Catppuccin**, **Dracula**, **Rosé Pine**, **Tokyo Night** and
**Everforest**. Each has a light look and a dark one, which **Theme**
chooses as for any colors, and keeps its own accent. The eight bring
their terminal colors and their code colors: with the Reading page's
code theme on **Default**, code is drawn in the palette's (where it has
one for that look), else in Skwir's. Skwir keeps every text readable
on what it is drawn on, so a palette whose text is faint (Solarized's
light look) is drawn a little darker than its makers wrote it.

On macOS, Automatic wears the colors macOS draws its own windows in,
light and dark, with your accent, and Increase contrast's when it is
on; Skwir reads them again as its window comes back to the front. On
Windows, it wears Skwir's colors with the accent you chose in Windows'
settings, and a contrast theme's own colors while one is on.

Skwir writes in three fonts, each **Automatic** or a family installed on
your system (ADR-073): **Font** on Appearance, for its menus, lists, bars
and dialogs; **Reading font** on Reading, for books, Markdown and HTML,
documents and mail; **Code font**, beside it, for source and text files,
code in documents, the byte view and the terminal, which offers the fonts
whose letters are all one width. Automatic is the font your desktop's
settings name for each (its interface, document and monospace fonts),
read where **Fonts from** says (on macOS the system font, on Windows the
font of its messages, Segoe UI), else Skwir's own: Inter, and JetBrains
Mono for code, which Skwir's packages carry (built from the AUR's
`skwir` or `skwir-git`, install `inter-font` and `ttf-jetbrains-mono`). A
font's list says which family Automatic is now. A change shows at once. A
long list of choices, and a font's, opens with a field that narrows it
as you type, and a font's list writes the one you point at in itself.

**Fonts for every script.** Skwir's own fonts have the letters of the
Latin, Greek and Cyrillic alphabets; text in any other script (a file's
name, a document, the window itself in a language written in one) is
drawn in a font your system has for it. On macOS and Windows the system
has one for nearly every script. On Linux, text that no installed font
has the letters of shows as boxes. The first time that happens to a
script one of your languages is written in, Skwir says so once, and names
a font that draws it: the Noto family Skwir looks for first. A script
none of your languages is written in (a name in Tibetan on a French
desktop) is only noted in Skwir's log. A font installed shows at Skwir's
next start. Chinese, Japanese and Korean share characters that each
writes in its own forms (直, 骨): on Linux Skwir draws them as the first
of your languages written in them writes them (the one chosen on
General, else your system's), and as Simplified Chinese does where you
read none; a language chosen shows there at the next start. On macOS and
Windows the system chooses. Each system's packages:

| Script | Debian, Ubuntu | Fedora | Arch | NixOS |
| --- | --- | --- | --- | --- |
| Chinese, Japanese, Korean | `fonts-noto-cjk` | `google-noto-sans-cjk-fonts` | `noto-fonts-cjk` | `noto-fonts-cjk-sans` |
| Arabic, Hebrew, Devanagari and India's other scripts, Thai, Khmer, Ethiopic, Georgian, Armenian and the others | `fonts-noto-core` (the rarer scripts: `fonts-noto-extra`) | `google-noto-sans-<script>-fonts` (`google-noto-sans-devanagari-fonts`) | `noto-fonts` | `noto-fonts` |
| Emoji | `fonts-noto-color-emoji` | `google-noto-color-emoji-fonts` | `noto-fonts-emoji` | `noto-fonts-color-emoji` |

On Fedora, `langpacks-<language>` (`langpacks-ja`, `langpacks-hi`)
installs a language's fonts with the rest of its support. On NixOS, fonts
are the system's: list them in `fonts.packages` in `configuration.nix`
(`fonts.packages = [ pkgs.noto-fonts pkgs.noto-fonts-cjk-sans ];`), or in
Home Manager's `home.packages` with `fonts.fontconfig.enable = true`.
Skwir's packages depend on none of these: which scripts you read is
yours to say.

**Text sizes** (ADR-117) are percentages, from 80 to 200: **Text size**
on Appearance for the whole window, **Files text size** for the file
views alone, **Reading text size** and **Code text size** on Reading for
what previews open at. At 100 % Skwir writes at your desktop's font
size, times its text scaling (GNOME's Large Text, Windows' Text size in
its Accessibility settings), as its other applications do; where the
desktop names no size, at 10 pt on Linux, 13 px on macOS and 14 px on
Windows. Bars, rows and menus grow with the text; icons and pictures
keep their size. **Fonts from** chooses whose fonts and sizes Skwir
reads: Automatic, or Skwir's own (Inter and JetBrains Mono, at the sizes
Automatic reads); on a desktop that
sets GTK and Qt up apart (Hyprland, Sway, labwc, niri, with nwg-look,
qt5ct or qt6ct), GTK's or Qt's alone too, Automatic reading your
desktop's own settings, else GTK's, else Qt's. About › Copy details
says which it read.

The window's scale is the display's: on Wayland the compositor's, a
fractional one included. On X11 it is `GPUI_X11_SCALE_FACTOR` (a number,
or `randr`), else `Xft.dpi` divided by 96, else the screen's own density;
the variables GTK and Qt read (`GDK_SCALE`, `QT_SCALE_FACTOR`) are not
followed. If everything is drawn too small on an X11 desktop that scales
GTK and Qt by those, set `Xft.dpi: 192` in `~/.Xresources` (twice the
size), or start Skwir with `GPUI_X11_SCALE_FACTOR=2`. On X11, GNOME
writes its Large Text into `Xft.dpi`: the window's scale then carries
it, and Skwir counts it once. That scale is taken when Skwir starts, so
Large Text turned on or off while it runs shows fully at the next start.

If the settings file cannot be read (edited by hand into something that
is no longer TOML), Skwir starts with its defaults, keeps the file aside
as `settings.toml.unreadable-…`, and says so. Edited while Skwir runs (by
hand, by another Skwir window, by Home Manager), it is taken in at once.
A settings file that cannot be written (Home Manager links it read-only)
is said above every page: a change there is not kept. What you make in
the window (its layout, saved searches, pinned tags, tags' colours) is
kept in files of its own, so it is kept still.
`skwir cmd settings.check '{"file": "/path/to/settings.toml"}'` says what
in a file Skwir would not take.

### Skwir for other programs

On Linux, two settings on General let Skwir work for the other programs
you use.

**Default file manager** is the application that opens folders for every
program: the same choice as Open With's **Always use** on a folder, and
as your desktop's own settings, written where they keep it
(`~/.config/mimeapps.list`). With Skwir chosen, another program's **Show
in Folder** opens the folder in Skwir with its files selected, or a
file's Properties when the program asks for them, even when Skwir is not
running. Skwir answers it on the session bus
(`org.freedesktop.FileManager1`) and keeps a file that tells the bus how
to start it, `skwir --file-manager`, which opens no window until asked:
`~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service`. A
program that holds that name and does not let go (Dolphin's daemon)
answers until it ends, and the setting says so. Choose another
application and Skwir lets the name go and removes its file.

**Open and save dialogs** chooses what answers the programs that ask the
desktop portal for one: Skwir, or what your desktop gives. Each dialog
is then a Skwir window of its own, attached to the program's, opening
where the program asks, else where it last chose, else in Recent or
your home (below); its bar holds the name, the program's filters and
choices, Cancel and its answer, and Replace? is asked in Skwir. Only
you answer it: an agent or a script never reaches it. The choice is
written in your portal configuration (`~/.config/xdg-desktop-portal/`,
the file your desktop reads, `<desktop>-portals.conf` before
`portals.conf`), its other lines kept, and applies once the portal
starts again, the next login at the latest: the setting says while it
waits for that. A configuration that is a link (Home Manager's, a
dotfiles folder's) is left to whatever keeps it, and the setting says
where it leads. With Home Manager,
`programs.skwir.defaultFileManager = true;` and
`programs.skwir.fileChooser.enable = true;` set the two (see the
[README](../README.md#nixos-and-nix)).

A dialog's window offers what finds and chooses a file: places, the
address, search, tags, views, the preview and Properties, the shelf (to
choose several files from several folders). Of what changes files it
offers what a dialog always has (New Folder, Rename, Move to Trash, the
clipboard and Paste) and a file's tags, rating and comment; its Undo,
Redo and Retry take back only what you did in that dialog. Tabs, the
split, the terminal, the pinned player, Activity, Settings, Usage, Open
With, printing, the tools that make files and the commands of plugins
from outside are your windows': the dialog shows them nowhere (menus,
buttons, the palette, F1's list, Properties' links), and their keys do
there what they would with nothing bound. A place opened in a tab opens
in place. Enter answers with what is chosen, Shift+Enter on a path
typed in the address with that file, and nothing opens in another
program. Escape cancels the dialog wherever the keyboard is in it, once
what is open or typed there has taken its own Escape (a menu, a list of
the bar, a question or a form the dialog asks, such as New Folder or a
server's password, the address being edited, a filter, a name typed to
find a file, the changes a paste is working out); a selection does not
hold it. Ctrl+Q and Ctrl+W cancel the dialog alone. What the dialog's
own action asks (a server's password, names a paste found taken) is
asked in the dialog. The Trash is offered nowhere there, and its files
answer nothing: a trashed file is gone from where it was.

The dialogs keep a layout of their own, apart from your windows': turn
the preview off in one and the next opens without it, while your own
windows keep theirs. The first takes how your window shows its files,
and no panel; a program asking for pictures or films alone gets the
grid, and what you choose for those is kept apart. They keep the size
you leave one at, never a maximized or full screen one's, nor, on
Wayland, that of a tile your compositor puts it in. They keep an order
of their own too: the sort, the groups, hidden files and Folders first
are those the last dialog was left with (at first, those of the window
you used last), and what a folder remembers in a dialog (View › Remember
for this folder) is the dialogs' alone, as what it remembers in your
windows is theirs. Opening files, while your desktop remembers the files
you used and its list names one that is there, Recent comes first in its
group of places, and a program that names no folder and chose in none
starts there; otherwise such a dialog starts in your home. What you
choose is added to the desktop's recently used files, as the desktop's
own dialog does, unless your desktop is told to remember none (GTK's,
GNOME's, Cinnamon's or KDE's setting).
A dialog's sidebar starts with Skwir Tabs, what the tabs of your own
windows show (each window's shown tab first, the window you used last
first; five at most), then Recent Folders: up to five of the ten folders
that program last chose in, newest first, none that is gone and none
another place of the sidebar shows. Remove From Sidebar forgets one, and
Clear Recent Folders, in the heading's menu, forgets them all, each with
Undo beside what it says; with none left, the program's next dialog
starts as if it had chosen nowhere. `Ctrl+G` takes a dialog to the
folder of the window you used last, the first of Skwir Tabs, and Back
returns. With Dialogs follow your windows on (Settings › General,
beside Open and save dialogs; off unless you turn it on), coming back to
a dialog from one of your windows takes it there by itself, unless you
went to another folder, selected files or typed a filter in it; a name
typed to save under does not count. Two places of a sidebar section that
share a name (two folders named `src`) say after it the folder above
that tells them apart, and a folder's place shows its whole path when
pointed at. Saving, choosing another filter changes the name's extension
to the filter's where another of the program's filters gave it, and
keeps one you typed that only All files takes (`notes.xyz` beside Text
and All files); All files changes nothing. Choosing a folder, its files
show dimmed. A file dropped on the dialog, from your own window or
another program, is gone to (saving one file, its name is taken):
nothing is copied, and nothing answered until you do. The answer says
how many it gives ("Open 3 files").

A dialog's window floats over the program that asked where your
compositor keeps a child over its parent. Where it does not (the program
gave no window, or yours tiles it), a rule can float it: every Skwir
window says what it is for, `file chooser` for a dialog's and `main
window` for the others (on Wayland its toplevel tag, on X11 its window
role, `WM_WINDOW_ROLE`), always in English. On Hyprland (0.56 and
later):

```lua
hl.window_rule({
    match  = { class = "org.skwir.skwir", xdg_tag = "file chooser" },
    float  = true,
    size   = "(monitor_w*0.6) (monitor_h*0.7)",
    center = true,
})
```

On sway (1.12, whose `tag` criterion matches a Wayland window's tag),
`for_window [app_id="org.skwir.skwir" tag="file chooser"] floating enable`;
`swaymsg -t get_tree` shows each window's `tag`. On i3, and on sway for
X11 windows,
`for_window [class="org.skwir.skwir" window_role="file chooser"] floating enable`.
On KDE Plasma windows float already; a window rule (System Settings ›
Window Management › Window Rules) matching the window class
`org.skwir.skwir` and the window tag `file chooser` (KWin 6.5 and later;
the window role for X11 windows) can keep the dialog above others, or
place and size it.

**Before removing Skwir**, choose another default file manager here, and
your desktop's own dialogs or another's: Skwir then removes its file
from the bus's folder and its line from the portal's configuration. A
package's removal cannot reach these files in your home. Removed first,
delete
`~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service`
yourself (Skwir's begins with "# Written by skwir"), or other programs'
Show in Folder may fail, the bus starting a program that is gone; and
take the line `org.freedesktop.impl.portal.FileChooser=skwir` out of
your portal configuration.

#### macOS Show in Finder

Skwir can receive other applications' **Show in Finder** requests when
you opt in to macOS's `NSFileViewer` preference. This does not replace
Finder's desktop, change document defaults, or replace system Open and
Save dialogs. Applications that explicitly launch Finder still use Finder.
Skwir's own **Show in Skwir** action starts Skwir directly, and its
**Show in folder** goes to the folder within Skwir. Neither sends another
system reveal request, so neither needs a per-application viewer override.

1. Install `skwir.app` in Applications and open it once.
2. Record your existing preference:

   ```sh
   defaults read -g NSFileViewer
   ```

   An error saying the preference does not exist means macOS uses its
   default. Keep any existing value so you can restore it.
3. To opt in, run:

   ```sh
   defaults write -g NSFileViewer -string org.skwir.skwir
   ```

4. Restart the sending application if it keeps using the old viewer.
   Try **Show in Finder** on a file in that application.

Skwir opens the file's folder with the file selected; the files of one
request are selected together, folder by folder. An app or another
package is selected in its folder, not opened as a folder. A folder
opens as itself, even when a program asks to reveal it: macOS tells
Skwir the same either way. An address on a server (`sftp:`, `smb:`) is
passed over; a file on a server mounted already is shown as any other.
A path that cannot be read opens as it was given, and says why.

Before removing Skwir, restore your recorded `NSFileViewer` value with
`defaults write -g NSFileViewer -string <previous-value>`. If the
preference did not exist before opting in, remove it:

```sh
defaults delete -g NSFileViewer
```

Restart senders that cached the preference. Skwir never writes this
preference itself. Making Skwir the application that opens every folder
is another matter: macOS 27 refuses it, even for the Finder, and Show in
Finder does not depend on it.

### New versions

A copy of Skwir downloaded from its website (the AppImage, the tarball,
the Windows installer or zip, the Mac app, a `.deb` or `.rpm` taken from
the release) asks once, a couple of days after you first used it,
whether to tell you when a new version is out. Say yes and it asks
skwir.org once a day, the first time you look at a window that day; the
request says nothing about your copy, and Cloudflare, which serves the
site, sees your IP address. A new version is told once, in a message
with **What's new**, and About and the More menu say it until you update;
a version that fixes a loss of data or a hole in security is told at
once, others two weeks after the last you were told of. Skwir never
downloads or installs anything: the version's page has its files. Settings
› Privacy › Updates turns it on or off. On a connection your system says
is metered, the day's check waits for another; **Check for a new
version**, in the command palette, asks at once all the same, and says
what it found: the new version, that Skwir is up to date, or why it could
not tell. Skwir asks skwir.org through the proxy you set, if any: the
`https_proxy` variables where set, else your desktop's or your system's
proxy settings. Where the
settings file cannot be written (Home Manager's), nothing is asked: set
`updates.tell` where your settings are declared.

A copy something else updates never asks: the AUR, Nix, your
distribution, or Skwir's own apt and dnf repositories
([skwir.org/download](https://skwir.org/download)) tell you
themselves. An AppImage can update itself with AppImageUpdate or Gear
Lever, and the Windows installer with `winget upgrade`, where winget
lists Skwir.

Every copy says once what is new after an update, with **What's new**;
Settings › General › Updates turns that off.

## What Skwir keeps, and where

| What | Where |
| --- | --- |
| Settings | `~/.config/skwir/settings.toml` |
| The window as you left it: its shape, tabs, the hints shown. What the Updates plugin keeps: the newest version you ran (What's new), and for a copy downloaded from the website, when it was first seen, asked and checked, and the new version it told | `~/.local/state/skwir/state.toml` |
| What you made in Skwir: saved searches, pinned tags, tags' colours and exclusive categories | `~/.local/share/skwir/data.toml`, kept even when the settings file is read-only |
| The cache | `~/.cache/skwir`: delete it whenever you like, Skwir rebuilds what it needs; what it holds of an encrypted drive is encrypted |
| Thumbnails it makes | On Linux, the desktop's cache (`~/.cache/thumbnails`), shared unless Thumbnails › Share generated thumbnails is off; on a Mac and Windows, Skwir's cache, which keeps 512 MB of them at most |
| Tags, ratings, comments | On the files (see above) |
| Bookmarks, default applications, the default file manager among them | The desktop's own files (`~/.config/mimeapps.list` for the applications) |
| While Skwir is the default file manager, on Linux: how the session bus starts it for other programs' Show in Folder | `~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service`, removed once another is chosen ([before removing Skwir](#skwir-for-other-programs)) |
| Open and save dialogs answered by Skwir, on Linux | Your desktop portal's configuration, in `~/.config/xdg-desktop-portal/` |
| A tile server's key | The desktop's keyring |
| Plugins from outside Skwir, model packs, the map's places (`plugins/`, `models/`, `places/`) | `~/.local/share/skwir/`; on a Mac `~/Library/Application Support/skwir/`, on Windows `%LOCALAPPDATA%\skwir\` (0.10.0 alone moves there what 0.9.3 and before kept in `~/.local/share/skwir/`) |

Skwir keeps no database and runs no daemon of its own. skwird, its index
of names, is a program of its own (installed apart, or beside Skwir's
program in the Windows and macOS packages and the tarball) and keeps its
indexes in its own cache
(`~/.cache/skwird` on Linux); one Skwir started, for a search or a
drive's index, ends a minute after its last client
([Searching](#searching)).

If Skwir stops during a copy (a crash, a power cut), what it had copied
waits in a hidden folder named `.skwir-copy-…` in the destination, never
under the file's own name. Skwir removes it at its next start or next
copy there; on a network share, delete it yourself.

## Agents, scripts and plugins

See the [README](../README.md#scripts-and-agents) for agents and scripts,
and [writing a plugin](plugins/README.md) for plugins from outside Skwir.
