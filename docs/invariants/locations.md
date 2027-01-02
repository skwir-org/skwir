# Location invariants: places, tags, the trash, searches

Read this before adding or changing a location provider (folder, search,
tag, trash, shelf, Recent) or how the shell shows one. Binding, like
`AGENTS.md`. Reasoning: ADR-032 (a tag is a place), ADR-034 (the sidebar
and the trash).

## The shell names no plugin

The UI asks a location, provider or place what it needs; it never
branches on a scheme or plugin id. A new kind of location is shown like
the others with no UI branch.

| The UI needs | It asks |
| --- | --- |
| whether it is a search | `LocationProvider::searches` |
| whether words can search in it, as the address field's scope | `LocationProvider::searchable`, `App::searchable` |
| how deep words look in it, a place that is no folder (ADR-108) | `LocationProvider::depths`, `App::depths` |
| whether its files may be given to another program as chosen (not the trash's, ADR-144) | `LocationProvider::gives_files`, `App::gives_files` |
| whether it lists the files used lately, a dialog opening files' first place and start (ADR-144) | `LocationProvider::lists_recent`, `App::lists_recent` |
| its name, glyph, empty text | `title`, `icon`, `empty_state` |
| its trail | `LocationProvider::trail` |
| what gestures mean there, opening an entry included | `LocationProvider::verbs` |
| the view it is shown in where nothing remembers one, the grid or one of its own, offered there alone | `LocationProvider::view`, `ViewRole::Place` |
| what its entries are sorted by, in its words (ADR-184) | `LocationProvider::criteria`, read through `Shell::sort_keys` and `sort_title` |
| the tags it says of every entry, which they leave out | `LocationProvider::tags_shown` |
| whether notes keep a rating | `NoteStores::held` |
| a modified click on a place | `Place::clicks` |
| what a command put on the clipboard | `Outcome::Clipboard`, `Outcome::Files` |
| what the clipboard holds, for a command | `WantsClipboard`, answered as `clipboard` |
| a footer count | `tally::Tally` |
| which preview shows bytes | `PreviewProvider::shows_bytes` |
| F5 in a view; its own empty state | `PaneView::refresh`, `draws_empty` |
| a place's kind | `keys::PLACE_KIND` |
| what an open location holds | `OpenLocation::holds` |
| what its text typed goes on with | `LocationProvider::complete` (ADR-070) |
| the folders opening it reads (an agent's call refused a private one) | `LocationProvider::folders_read`, `App::folders_read` |
| what brings back a folder a pane cannot show (a volume to mount, a server to connect) | `Registry::reopens` (ADR-149) |

A folder is a location like the others: its trail is a `Trail`, its
chevrons list `App::places_in`, and Shift+F5/F6 give the selection to the
other pane as a drop there would (`Shell::give_to_pane`). Rating, comment
and `notes.agree` are core `notes.*` commands.

## Of two reads of an entry, the later begun stands

Every location that reads its entries on workers keeps the rule AGENTS.md
gives the folder provider ("Watchers act on changes"), with core's
`fs::Newest`, `fs::Tickets` and `fs::Reading`. A search, a tag's place,
the shelf and Recent read by path through `fs::read_paths_newest`, which
hands each answer back with its ticket, never `fs::hydrate_paths`, which
sends by itself:

- Each read takes a ticket just before it reads: a hydration's stat, a
  walk's match, a relist's entry, a follow's stat. A change a plan
  reports, trusted without a stat, takes one as it is applied.
- What a read found is applied under the location's own lock, the one
  its map of entries changes under and its events are sent under, only
  where `Newest::applies` allows: no read of the entry begun later was
  applied. Late answers never take out a file renamed and named back,
  or stand over a newer stat.
- An answer left out for an entry still held, behind a read that told
  it less (a listing, a walk's stat alone, a plan's change, a stat alone
  where the providers were asked), is read again as asked. The view asks
  for a row once and waits for its answer, a refresh's listing too, so a
  row left out so would stay unread for good.
- A read is counted (`Reading`) from before its first ticket until its
  last answer is applied.

## Places, trails and verbs (ADR-032)

- **Places** are entries that are locations, not files
  (`EntryId::place`). Every view shows one as a folder (a tag's with its
  mark); opening it goes where `OpenLocation::location_of` says. It has no
  path, so commands acting on files say `!place` in `when`. Its provider
  counts what it holds (`keys::FILES`: size column and sort).
- A folder that may not open at its path (a trashed folder) also leads
  where `location_of` says, in every way of opening or dropping, and keeps
  its path for what acts on files.
- **Trails.** A location gives its trail (`LocationProvider::trail`: the
  folder it is of, its places, what narrows it), or is one place, its
  name (`App::trail`). The address draws it like a folder's (`trail.rs`,
  read once per location), but nothing that is not a folder looks like
  one: the first own place carries the location's `icon`; a tag place
  (`Crumb::tag`) is the tag's chip; a narrowing by a tag (`Pill::tag`) is a
  pill in its color (a `TagRef`), hollow for "without" (`toolbar::Tint`).
- Chevrons list `LocationProvider::places` on a worker; after the last
  place only when it holds places (`Trail::holds_places`). Up walks back
  (`App::parent`; a search goes up to its folder).
- **Verbs** (`LocationProvider::verbs`):

  | Gesture | Verb |
  | --- | --- |
  | drop or paste | `drop` |
  | Delete | `remove` (run by the core `take_out`) |
  | New Folder key and item | `create` (`ui.create_here`) |
  | Enter, a double click, where that is not showing where an entry leads | `open`, run with `pane` and `ids` |
  | F2 on a place | `rename` |
  | its own pane-row buttons | `tools` |

  `tools` (the shelf's Move/Copy to the other pane, Empty Trash) run with
  the pane they name (`ToolPane`) and are enabled only while the location
  lists something the pane can take (never the shelf into the shelf).
- A gesture without a verb keeps a folder's meaning or does nothing. Keys
  follow the place; commands keep their meaning (on the shelf Delete
  unshelves, Move to Trash still trashes). The menu adds the location's
  own items (`menu::verb_items`); the key context gets `refs`, `drops`,
  `creates`, `restores`, `opens`, `place`.
- A location that says what opening means (`Verbs::open`) has entries that
  are no files: Cut, Copy, Rename and the plain Open are off there
  (`!opens`, in menus and keys alike), their commands refuse without
  touching the clipboard, and its own item leads the menu.
- Between two locations of one scheme that ask the same order, the sort
  chosen stays; a search asks its own anew.
- A place whose icon the desktop's theme lacks is drawn in the sidebar
  with its provider's glyph.
- A place among entries that `location_of` leads nowhere is no `dir` to a
  menu: it opens in no tab.
- **The shelf is one with the desktop's** where the desktop serves
  `sh.mandara.Shelf1` (Linux, ADR-185, `docs/shelf-service.md`). What
  is to be told is the difference with what it held when last read
  (`desktop::Mirror`), never a change noted as it is made; what is read
  is laid over both under the shelf's lock (`State::merge`), so nothing
  is echoed. A row a read finds gone goes through `State::lose`, which
  leaves the desktop's; the user's gesture and a plan's change through
  `State::forget`, which is told. The desktop is told a path only once
  `desktop::told` found it anyone's (`Keeper::is_private`, ADR-172), and
  what a list cut short leaves out is not gone. Nothing is asked of the
  bus without a window, nor while the shelf is empty and not shown; no
  call to the service is made on the window's thread or on the shared
  connection.

## Tag locations (ADR-032)

- `tags:/Places/France` is the tag `Places/France` of the home folder
  (`location.rs`); `in` names another folder. A folder's tags are one step
  away: its last chevron, Browse tags here, the Tags button and Alt+G
  (`toggle`, which also goes back); All Tags with Alt (`tags.browse`).
- It lists tags within as places, each counting its files, and its own
  files: those with the tag exactly, or everything within with `deep`
  (Include Sub-Tags, a `Trail::toggles`).
- It is its tag and how deep it holds files (`deep`, `tags.narrow`), never
  more: another tag, a kind or a year is the pane's lens (ADR-107), kept
  as its trail is walked and beyond, and its address reads `with`,
  `without`, `kind` and `year` as nothing. Its places count what the
  index knows, not what the lens keeps.
- Its listing is the tags index (`TagIndex::files_under`): at once where a
  count covered the folder, then checked; counted on a first visit. It
  lists again when the index changes; F5 checks. Counting: [notes.md](notes.md).
- It lists hidden entries, and marks one inside a hidden folder below its
  own (`Entry::in_hidden_folder`): the pane's Show hidden files decides
  what shows, as a `tag:` search without `hidden:true` finds it; a place
  with only hidden entries says "Only hidden files here" (ADR-125).
- Verbs (`browse.rs`): a drop or paste tags the files, removing the tag
  they were dragged from (`tags.drop`); tags dropped move inside; Delete
  untags (a selected tag is removed from every file, a plan to review:
  `tags.untag`); New Folder makes a tag, listed until a file has it
  (`tags.new`); F2 renames a tag everywhere; a selected tag has its own
  items (`tags.place_menu`).
- A tag dropped or pasted in a folder is exported as a folder of its
  files, subfolders for tags within (`Verbs::export`, `tags.export`, a
  plan to review).
- A tag tile in the grid shows a few of its pictures, most recent first,
  framed in its color (`keys::PLACE_PICTURES`, `Shell::thumb_of`).
- There is no Tags view: tags are browsed as folders in any view.

## The trash as a place (ADR-034)

- `trash:` lists every trash (`skwir_platform::trash`: on Linux, the
  home trash and this machine's own volumes', as a plan reads them,
  `skwir_core::op::trash_folders_here`: no network mount's, no
  automount's; on a Mac, Finder's, ADR-165), each file under its
  original name, with `keys::TRASHED_FROM` (Folder column) and
  `keys::TRASHED` (Deleted column, `SortKey::Deleted`, newest first).
- A Mac's trash keeps no record: where an item came from is Skwir's mark
  on it while its arrival in the trash is the mark's, else Finder's
  record, read from the trash's `.DS_Store`, never written, and taken
  only where it can speak of the item (that file written since the item
  came, and the item not read before with none that could, remembered
  in the cache; `op::mac_trash`, ADR-165); an item a record spoke of is
  read again once that file changes. One nothing speaks of keeps its name in
  the trash, shows no folder, and is not restored, which says why.
  Refused (no Full Disk Access), the listing fails as Denied with its way
  out (`ListingError::way_out`, `trash.allow`), never shows the trash in
  part, and Empty Trash and `trash.list` say the same.
- A trashed folder opens inside the trash (`Trash › old project › sub`),
  listed by the core's folder listing (`Trail::one_folder`).
- The trash plugin reads; the core acts ([operations.md](operations.md)).
- A location of trashed files says `Verbs::restore` (`restores`):
  Restore instead of Move to Trash; a drop (Ctrl or not) or a paste of
  files cut trashes, and files copied are refused (Ctrl+V, Shift+F5): the
  trash keeps files, not copies; Cut takes files out where pasted; Delete
  deletes for good.

## Remote folders

- An address (`sftp:`, `smb:`, `dav:`… `rclone:`) is a location that
  connects, then redirects to the mounted folder
  (`ListingEvent::Redirect`): the folder is the location, the address its
  name. [remote.md](remote.md) has the rest.

## A window's roots (ADR-154, ADR-155)

- `roots:<window>` (`skwir_core::roots`, a provider core owns) lists the
  roots its window's Folders pane shows. Under the places (ADR-155, 2),
  they are the places the sidebar draws that are folders, as it gives
  them (`Choice::given`, never kept): a path, its own location, nothing
  to do first (`roots::unfolds`). In a section of their own, they are the
  places their owner marks so (`Place::root`) that are such folders
  (`roots::folder_of`). Either way a volume not mounted or a server not
  connected is none; the tree never mounts or connects. The places
  plugin marks Home and every mounted volume, the remote plugin every
  mounted server.
- A root is a row of its own (`EntryId::place`, `roots::row_id`): no
  path, so it is never renamed, moved or trashed from the tree; it leads
  to its folder (`location_of`), named as its place (the user's names,
  `say_plain`), drawn with its icon (`keys::ICON`); its menu hides it
  (`folders.hide`, for `folders place`).
- In a section, which roots show is the window's (`roots::Choice`, kept
  with the window and in its shape): every root not offered hidden, but
  where the user chose; while the folder the files show is in none
  chosen, the deepest root holding it is added (`Choice::added`). Under
  the places none is added: a folder no place holds is marked nowhere. A root that comes,
  goes or is chosen is told as rows added or removed
  (`App::roots_changed`, the places' revision at each pump), never by
  opening the location again: nothing folds.
- A walk goes under a root as it says (`workspace::Under`): any root, the
  deepest holding the folder (a section's following, an agent's
  `folders.reveal`); a root open, or the one that is the folder for a
  walk that selects (the files followed under the places, what a start
  reopens and what an opening releases); or a root named (a place
  unfolded, `App::unfold_place`).
- What it had open is opened again at once only on the mounts a start
  reads anyway, Home's and the folder shown's (`App::restore_folders`,
  `reach::volume_of`, from the table in memory), the rest when the user
  opens a folder above it on its volume (`/` opened releases no other
  drive's nor a server's); on every mount with
  `ui.folders_reopen_everywhere`, never mounting or connecting. The roots
  open are reopened first (`roots::Unfolded`, by place key), each folder
  then under the deepest root open holding it: where it was (ADR-155, 8).

## Volumes come and go (ADR-149)

- What a pane holds open follows the mounts (`App::volumes_changed`,
  told by `reach::follow` and by a plugin publishing a folder the table
  does not list): at or below a mount made, by whoever, it is opened
  again from its path where it leads elsewhere now
  (`OpenLocation::reopen`: one opened since is left as it is, and what
  is asked to be read meanwhile is answered); below one let go of, it
  lets go of what it holds there and fails as `Failure::Left`
  (`OpenLocation::volume_gone`). A mount let go of never opens a folder
  again. A mount by what it is (`reach::Mount::id`), never by how many a
  point holds; one an automounter lets go of, unused (autofs,
  `reach::on_demand`), is no volume going. Before Skwir lets go of a volume, or another program announces
  it does (`App::release`), what can be read by its path from then on
  holds nothing there (`OpenLocation::hold_nothing`) and stays shown;
  what cannot goes home, or closes beside the folder shown. A location
  listing through another hands all three on.
- A folder's listing lost (deleted, its volume gone) lets go of its
  directory: a refresh opens the folder again from its path, never lists
  the descriptor of one that went. A listing kept beside the one shown
  (the folder just left, a column) that failed is never shown again as
  it was: what goes to it opens it anew (`Pane::take_kept`, what it was
  told drained first). A location that redirected (an address connected)
  is spent as the pane follows it (`App::follow_redirect`): never kept,
  so an address asked again connects again.
- An offer to open a folder again (`Registry::reopens`, by the volume's
  or the server's owner) says where it was this run, nothing kept beyond
  it; its command takes `pane` and `below` (names only, `Reopen::below`)
  and shows that folder in place of the step that could not show it.
- A folder on a volume the user may let go of (`fs::volume::lets_go`) is
  held by nothing between reads (`Folder::ByPath`): see
  [views.md](views.md), "A folder that moves".

## Encrypted volumes (ADR-172)

- **What Skwir records by itself of a place goes through `App::kept_as`**,
  or is not recorded where `App::is_unrecorded` says so: both answer from
  memory. A confidential volume's folder is then a `locked:` address
  (`skwir_core::locked`), sealed with the volume's key, which says the
  volume's name and id alone; opened, it is redirected to the place, as a
  remote's address is, and while the volume is locked it says so and comes
  back by itself. A new record of where the user went (a history, a last
  folder, a recent list) asks one of the two. What the user adds (a
  bookmark, a pinned folder, an order for a folder) is written as asked.
- **What is kept of a file goes through `CacheSlot::of`** with the file's
  path, never `ours`, which is for what names no file and was read in
  none. What must be written where a program reads it by a path goes in
  `Keeper::scratch`.
- What holds something of such a volume in memory lets go of it, or asks
  again, when told (`Keeper::tell_of_mounts`): a volume came or went, or
  the user chose otherwise for one.

## Searches

- Pills and the address field: [shell.md](shell.md). The query language
  belongs to the query plugin, and so does what the address field offers
  of it (ADR-098: `field.rs`, `assist.rs`), as a source like any other.
  The parser's tokenizer and the field's lexer split text alike: a change
  to what a word is (`#print` is `tag:print`) is made in both, and
  `quote` writes a name that would read otherwise (`"#3"`).
- **What streams** (`LocationProvider::streams`, ADR-120) shows as it
  comes, on the window's thread: a search's results (`searches`, the
  default) and what is gathered from several sources, each an answer of
  its own (the Trash of every volume, servers nearby). Everything else
  is filled on a worker and appears whole: a provider whose listing
  never completes, or completes only once every slow source answered,
  says it streams, or it shows nothing until then.
- **What a search's walk leaves out** (ADR-125): below its root, the
  exclusions kept from searches (`walks::Below`: names, paths, globs,
  regexes, beside, markers), a trash and the network mounts; a folder
  left out is found itself (`name:node_modules`), never entered, and a
  file a rule names is not found (`Below::leaves_out_file`; a path whose
  kind is not known, `leaves_out_path`, looked at only where its name
  says it may be). A walk that knows the rule names no file asks nothing
  of a file (`Below::names_files`).
  `excluded:yes` (the "Excluded files and folders" choice of the where pill) walks
  the rules' folders, never a trash nor a mount; `hidden:` keeps its
  meaning. The index's hints, a names index's answer and what a change brings
  are left out alike (`Below::stops_above`, `in_walk`). Each run says how
  many files and folders it walked past (`ListingEvent::LeftOut`, the footer's "·
  N excluded", `entries`' `excluded`), none included.
  A package below the root (ADR-158) is found as the file it is shown as
  and never entered, whatever `excluded:yes` says, and is not counted as
  walked past; what one holds, in an index's answer, a hole or a change,
  is left alike (`Below::is_package`, `Below::package_above`).
- **A search and hidden files.** One that does not say follows its
  pane's switch: the pane says whether it shows them as it opens
  (`OpenContext::hidden_shown`), and what follows it says so
  (`LocationProvider::follows_hidden`), so the pump opens it again however
  the switch moved (`Pane::take_listed_for_other_hidden`). `hidden:true`
  finds them and shows them whatever the switch says
  (`LocationProvider::shows_hidden`, `Listing::showing_hidden`),
  `hidden:false` never finds them. With no pane (a script, an agent's
  listing), none are searched.
- **A hit the walk stat-ed is hydrated, not filled**: its size and dates
  are the walk's, its tags, rating and what is beside it are read as a
  folder's rows are, when a view asks for them (`Metadata::is_filled`,
  AGENTS.md, "Entries arrive before metadata"). The walk runs the
  providers itself only for a query that tests what they say
  (`First::NeedsMetadata`). Walked again, a hit keeps what was read of it
  under its new stat (`Listing::upsert`).
- **Where a search matched (ADR-178).** A `content:` term decided on a
  document's text notes on the hit where it matched (`keys::MATCHED`,
  `fields::Matched`: the first part holding a match, how many do, and
  what a part is), while it matches: no read of its own, whether the walk
  or the index of contents named the file. What a part is (a page, a
  slide, a section, a chapter, a sheet) is the text's reader's answer
  (`FieldProvider::parts`), never a type list. A search with a content
  term says so in its trail (`Trail::matches`), and the window's Matched
  detail applies there alone; a document's preview opens at a page or a
  slide noted, once for each location it is come to in
  (`preview::match_to_open`). A match across two parts, a text of one
  part, a match by name, words left out, the part of an OR that does not
  hold note nothing (`Expr::eval`); nor does a text whose parts are no
  place (`parts` answering `None`, a message's). Parts are joined by
  `fields::text_of` alone, which leaves no form feed within one (a text
  file's own text, `fields::own_text`, keeps its own, and has no parts).
- **The tags of an archive's pages (ADR-186)** are a field of the archive
  (`keys::PART_TAGS`, `fields::TaggedPart`), read by the plugin that says
  what its parts are (`Part::Page`, `Part::File`) through the stores that
  keep tags inside one (`notes::MemberNotes`, `archive::tags::read`).
  `page:` asks them of one page, among the terms that read a file, as
  `content:` its text. `tag:`
  asks the file's own alone and opens nothing to decide: the archives it
  found are read after they are told (`provider/pages.rs`: what is kept
  first, then an archive a job, two at once, in the background, none on a
  server), and what their pages say is kept by hit (`Results::matched`) for
  as long as they are asked, and told with the row read again.
  An archive not read far enough to know is an error, never "no tag": an
  answer is kept until the file or the provider's version changes, so what
  else it depends on (the stores read, the collation, the pictures read)
  is in that version (`archive::tags::version`).
  The Matched detail applies there once a hit said a place
  (`ListingEvent::SaysMatches`): never a column always empty. Nothing
  else opens an archive unasked for a search.
- **The tags `tag:` and `#` offer** are the folder's first, those its
  listing read (`tags.list`), then every other tag the user has, from
  the tags plugin's memory (`tags.known`: pinned, given, seen on files,
  then counted under the home folder; `assist::offered_tags`), each
  once whatever its case: a search below the folder or in another scope
  finds tags no file shown has, and a listing reads the tags of the
  rows in view only. Nothing is read from files while a key is typed.
  Words read as terms ("Did you mean") name the folder's tags where
  they filter it, any of the user's in a scope.
- **Scopes (ADR-098).** A place is a scope where its provider says
  words can search it (`LocationProvider::searchable`, from its text): a
  folder, a tag's place and every tag's, Recent; never the trash or the
  shelf, and a search is edited, not searched within. The shell keeps no
  list of schemes: Ctrl+F, the Search button, a row's scope and the
  scopes listed all ask `App::searchable`, and how deep words look there
  `App::depths` (ADR-108).
  Words search where the scope says: a folder is the search's root; a
  place with depths (a tag's: `deep` off and on, the top's too) is
  filtered at both and searched as it is shown (`in:` the place), or,
  chosen from elsewhere or shown at a depth that lists no file of its
  own (the top's tags, a tag of sub-tags only), with everything within
  it, the Run row saying so: what the pane lists decides, never the
  scheme. Any other place (Recent) is searched as what it lists
  (`in:recent:`, `within.rs`): opened through its provider, each entry
  tested as the walk tests a file, what it contains read in its lane,
  nothing below an entry reached; a search within a search is refused.
  An entry listed without its metadata is read by the search itself, as
  the walk reads a file (`fs::read_paths`, in the file's lane), never
  waited for from the place, whose hydration answers what it can: one
  gone is no match, one that cannot be read is tested with what the
  place listed. The search is complete once the place is and no check
  runs; one drain of the place's events at a time takes them in order.
  The whole disk is `/`, which plocate may answer (below).
- **Recent searches** are the query plugin's, kept in the cache (never in
  the settings or the logs): only what the address field ran
  (`remember`), never an agent's call; written on a worker, one change at
  a time, never on the window's thread. The rows of the same search
  elsewhere are of the words typed, never of the scope's own search.
- **The lens (ADR-107)** is what of a pane's filter or search the
  listing can decide of a file: each term of its AND with no word that
  finds names and nothing read from the file (`lens::is_lens`): a kind,
  an extension, a tag, a date, a size, a rating, a comment. It stays
  wherever the pane goes until taken off (a pill's ×, Quick filters,
  `query.narrow` without a facet, Escape over a filtered location); a
  step of the history is shown as it was (ADR-109, below). The words that find names, and what only a search
  tells, go with the location. It is read again by its reader wherever a
  location is shown, so a date says the day it is read on
  (`modified:today`), and when its words read otherwise
  (`ReadFilter::next_change`, midnight for a folder kept open): one
  waiter in the core, for the earliest change any pane's filter says
  (`App::roll_filters_over`); a search lists itself again. A search text
  that does not read keeps the pane's.
  - `App::open_in`, where every location is shown, asks the location's
    provider how it takes the pane's lens (`LocationProvider::lensed`,
    with no lock held): a search holds it in its own terms (the query
    plugin adds it, `facets::with_lens`: a facet the search sets is its
    own, tags add up), and the history keeps the search as shown; any
    other location is filtered by it (`Pane::carry`, the lens alone as
    the filter, `ReadFilter::of_lens`). A navigation whose location says
    its lens whole is shown as is (`App::navigate_as_is`: the address
    field's words, a pill's choice): a search with its own terms,
    anything else filtered by nothing, so a search's last term taken off
    shows its folder whole, never an empty search (`show_refined`).
  - Whether a pane shows a location already is one check, as it would
    show it (`App::shows`, on `lensed_in`): a search asked again where it
    is shown is left as it is.
  - **A place is where it is and what filters it (ADR-109).** Back,
    Forward and the field's step taken back show a step as it was last
    shown (`Lensing::AsLeft`): a search as its terms say, anything else
    filtered by what filtered it when the pane left it, read again by
    its reader; with none, a filter that held a lens shows nothing, one
    of names its names. A place kept with its filter opens as kept
    (`App::navigate_as_kept`, `navigate`'s `as_kept`, `tab.new`'s): a
    saved place by its filter alone, a saved or recent search by its
    own terms, the pane's lens left out; a bookmark or a pinned tag, kept
    with none, takes the lens like any place gone to. Where a location
    says it is reached (`ListingEvent::Redirect`) the step is shown as
    it is, its filter whole (`App::follow_redirect`): a remote folder
    kept with its filter is kept by its address (`App::kept_location`)
    and filtered so once mounted.
  - A change of a search's lens alone is made in place of it; a change
    of its words is a step Back undoes.
  - A tab or a split opened from a pane takes its lens (`new_tab`,
    `Workspace::add_pane_from`). The lens goes with its reader: the query
    plugin turned off leaves none (`App::read_filters_again`).
- **Quick filters** (`quick_filters.rs`, ADR-107): a bar of the tags
  within each tag the location has, the other tags its files have, their
  kinds once it is listed and their years once every file's metadata is
  in, each with how many files it keeps, what the lens sets already not
  offered; a click changes the lens (`query.narrow`), Alt+click leaves a
  tag out, as a bar of a folder's timeline sets its time. Asked for, by
  each pane (`ui.quick_filters`, `PaneUi::quick_filters_on`, kept as it
  goes and taken by a pane made from it; no setting), over any location,
  it always shows and says why it offers nothing; over a search with a
  tag and a tag's place it shows by itself, with something to offer. Its count runs
  on a worker once per change of the listing, at most every 500 ms while
  it streams, a count under way answering before another is asked;
  another filter, the bar shown or hidden, or the listing complete counts
  at once. With the bar hidden it counts only the files without their
  metadata. It is the one asker of the metadata a filter needs of the
  files no view draws, handed over once per change of the listing's
  names. "Reading N files…" (the footer, the empty state) is said only
  for a filter that reads what files' metadata says, and ends for a
  file that cannot be read: its hydration answers it `Unreadable`
  (`keys::UNREAD`), never nothing.
- A filter types names once per suffix: a name's last extension, or the
  longest compound suffix the type database knows that it ends with
  (`tar.gz`, `mime::compound_suffixes`); never once per name.
- What filters a pane is pane state (`Pane::filter`, `read_filter`,
  `lens`, applied by `Pane::order`), tested on what the listing knows,
  never by reading files. A file the test cannot tell yet (its metadata
  still to come) stays hidden until it can. The
  core keeps its words, not what they read as: its pills are the query
  plugin's chips (`query.describe_filter`), as a search's are.
- **A lens's folders are found, never guessed (ADR-126).** A folder the
  lens does not keep by itself shows once a search of it found something
  (`Pane::folders_to_ask`, `registry::LeadsBelow`, ended at its first
  hit; of a names index it asks, as a search shown as typed does, only
  one answering at once, from what runs, never opening or syncing one
  for a folder),
  dimmed as only the way (`Pane::only_leads`, read of the lens's
  test alone, so it does not flicker). What cannot be looked into stands:
  a link, a remote folder (ADR-077), one that cannot be read, a listing
  that is no folder's. Words and `name:` never look below: they go with
  the location, and a way they left would open unfiltered. The answers
  that take long are the folders that lead nowhere, and those change
  nothing on the screen: never make a folder leave as it is proved empty.
  A lens set by hand keeps the view until the folders have answered
  (`VIEW_KEPT`, 150 ms at most); no answer holds it longer. Read what is
  shown through `Pane::text_filter` or `Leading::filter`, never `filter`
  and `read` alone: while the view is kept they say what is coming.
  Folders are asked about again only where something changed: those
  above a plan's changes (`Pane::ask_again_above`), every folder on F5
  and when the hidden-files switch moves; a change or F5 is walked, an
  index set aside. A rename keeps a folder's answer. An answer is tied to
  what asked (`Leading::asked`): one superseded is dropped, and a folder
  asked about again never holds back another's look. Looked over a
  `PUMP_BUDGET` at a time, on the window's thread; an answer moves only
  `filter_version`, what was kept of the entries told of the folders
  alone (`FilterCache`, never a test of every entry).
- A provider names its location (`LocationProvider::title`: `report in
  Papers`) for tabs and menus. A search's trail is the folder it looks in
  (the place it lists, `in:recent:`), then itself: the address draws the
  first part, and its pills for the rest (ADR-098).
- A search watches nothing, but sees Skwir's changes: after each plan the
  query plugin (`provider::Searches`, an executor observer) re-checks the
  touched files under each open search's root and updates rows without
  listing again. An arriving directory discovers previously unknown
  descendants through the initial search's traversal rules and depth
  measured from the search root; discoveries stream without clearing or
  completing the listing again. Known descendants follow their renamed
  parent without being published twice. Another file put at a result's
  name (a copy or a link onto it, a rename onto it, an editor's save) is
  read there as that result: renamed to the file read where it is
  another, and any other result held at the name taken out. One name,
  one row. A search checks a plan's
  changes again only when a change names a path at or below its folder,
  or a folder above it; it then follows only the results at or below
  the paths the change names (a path-ordered map), never every result.
- A search reads a folder's names for the stores that look for files
  beside a file (companions) only once a store asks, and keeps them
  while the walk decides that folder's groups (half a second unused,
  within a bound), one read shared by the walkers asking at once.
- **Hints (ADR-026):** a search asks indexes first (`skwir_core::hints`:
  Baloo, the tags index), checks what they name, and still walks: the
  index hints, the walk answers. One exception: whether a folder holds
  anything a lens keeps is answered by an index that covers it
  (`HintProvider::covers`, ADR-126), as the sidebar's counts are.
- **A search by meaning never walks** (`about:` and `like:`, ADR-094,
  5). It shows the best `MEANING_LIMIT` (200) files below its root that
  pass every other term, so `about:bills type:pdf` shows the 200 PDFs
  nearest to "bills", however many other files are nearer. It asks
  `Hints::scored` (`MEANING` for `about:`'s words, `LIKE` for the file
  `like:` names, at its real path; a relative one below the search's
  folder, an unquoted `~` the home folder as `in:` has it, and Find
  Similar writes it whole) for 200 files, then, while fewer passed,
  for four times as many each round, reading only those not given
  before, until 200 passed, the index gives fewer than asked, or it was
  asked for 51,200 (`MEANING_DEEPEST`, the fifth round: what a run
  holds of its ranking stays bounded); the run's token is looked at
  between rounds. Stopped there while the index ranks more (the last
  round asks for one more than it holds), or by the index going away
  between rounds, more may pass past the files it looked at: its answer
  says how many
  (`RestsOn::nearest`), the footer "more may match", its tooltip how
  many and what finds more (a smaller folder, other words), and agents
  read `nearest` in `entries`' `index`; stopped by its index going
  away, it says so (`Nearest::gone`): the tooltip says the index stopped
  answering, and agents read `gone`. Each file is admitted as the
  walk would (`Reach`: hidden files, depth, exclusions counted), then
  tested; a round that may pass more than the answer keeps is decided
  whole and cut to its best by rank, and the ranking held past the last
  file kept is no part of the answer (`Results::rank_up_to`), nor any
  result a recheck showed there meanwhile (a plan made it pass while the
  round was decided): taken out, it is past the answer. Each result's
  rank is looked up there, and the run's end looks up those it keeps:
  never the whole ranking under the lock, which is let go of after it.
  Each row carries `keys::SCORE`, never stored, sent again with every
  Added, Renamed and Updated (a row's metadata is replaced whole). The
  ranking is held by the path the walk would find each file at, and each
  round's read begins as it is held, under the walk's lock
  (`Results::hold_ranking`: the round made a map in path order before
  the lock, merged with what was held in as many steps as the two hold,
  never a lookup each):
  what a plan moved while the index was asked is followed there first,
  what was held before followed at once. A plan's changes read a result
  again (it keeps its score), follow a rename, take out what went, and
  read a ranked file where a plan put it or put another file at its name,
  and each one below a folder put back (an Undo of its trash): no index
  ranks the folder (`Results::rerank`); a file the index did not rank is
  never added: F5
  asks the index again. The ranking is in path order and a plan's
  changes follow only what it holds at or below the paths they name
  (`ranked_under`), as the results are found (`Results::under`): where
  few pass it holds every file the index gave below the root, 51,200 at
  most, while the run goes on. Once the run is complete it keeps the
  ranks of the files shown, of the results a plan took out while it ran
  (`Results::taken_out`: an Undo puts one back) and of the files a
  recheck still reads (`Results::rereading`: shown where they pass, each
  let go of once read), alone (`Results::walked`: each looked up under
  the lock, the rest let go of after it), about 200 and those taken out
  for the search's life, never every file ranked below a folder a plan
  moved or took away: a result renamed or moved takes its rank along,
  one a plan took out keeps it where it was for an Undo, and another
  ranked file a plan makes pass is no longer added (F5 asks again). Where no index of
  meaning answers at all, the search fails with an error that names no
  plugin.
  Its answer rests on `Hints::coverage` as far as it covers the root: the
  strongest coverage that answers, as of a time included, with that
  index's unread, its holes counted as left out (`LeftOut`), since no
  walk answers there. Where none covers the root, or its hole is the
  root, the search lists what the index ranks below and says not covered
  (`Proof::NotCovered`), as the index says why: the footer says "not
  read yet by" (`Why::Unread`), "partly read by" (`Why::Outside`: what
  indexes of folders below rank), or "left out of" (any other reason: a
  rule, a private or unreadable folder, another drive); agents read
  `not_covered` with `why` (`Why::word`). It is no error.
- **A names index answers where it proves it (ADR-050, ADR-150).** A
  search asks the names indexes (`skwir_core::names`: plocate's, skwird's)
  whether they cover its root, the strongest proof first, with what of
  its AND they can answer (`Query::named`: names and kinds, a link asked
  for with folders and files, `whole` where that is all): what the one
  that answers names is considered as the walk would have found it
  (`Reach`: hidden, depth, links, network mounts, what the walk leaves
  out, a file gone since), and the walk is skipped. Live, it is synced
  first; checked or as of, what it names is shown at once, then synced
  and asked again; one that cannot be synced (plocate, `/`, name
  substrings alone) stands as of when it is; a failed sync, an answer cut
  short or none walks, skipping what was considered, so nothing shown is
  taken back. An index whose connection did not say it matches both
  forms (`Session::both_forms`: skwird's hello saying `names-both-forms`;
  plocate, asked every form, `plocate::runs`) is not taken for a search
  with a name term whose forms differ, or a glob of more than ASCII with
  case ignored (`Query::answered_by`): the search walks there, and the
  address field asks `NameIndex::covers_both_forms` for such a search,
  none by default. Its holes are walked, but for a snapshot below the folder
  searched (unless `excluded:yes`) and what the walk leaves out anyway
  (`holes_walked`, one function for the walk and for the address field,
  which shows a search of `/` as typed only where it walks nothing:
  ADR-150, 13). A search shown as typed (`provider::as_typed`) asks only
  the index the field found answering at once (`provider::typed_index`,
  the rule `answered_at_once` shares), from what runs alone
  (`NameIndex::follow`: an engine gone since is not started again),
  never synced where that is a check; Enter or F5 searches it again as
  any search only where an index answered it as that search would not
  (as of, or checked unsynced): one walked whole or answered live stays
  as it is (ADR-098). Sizes and times stand only where the answer
  held them live, and `size:` matches no folder (a folder has no size,
  as its sort says). The kernel's mounts below a folder searched are
  named by the rule itself (`Rule::names`, from the mount table in
  memory), for every role. Each run says what its answer rests
  on once it is whole (`ListingEvent::RestsOn`: the index and its proof,
  or `None` for a walk), and the footer ("index up to date", "index
  checked …", "index as of …") and `entries` (`index`, and `as_of` as it
  always was) say it. A
  provider that answers from an index without walking says it the same
  way; the shell shows it whatever the scheme.
