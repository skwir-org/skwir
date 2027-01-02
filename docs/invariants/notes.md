# Notes invariants: tags, ratings, comments, companions

Read this before changing how notes are read, written, merged, indexed or
copied (`skwir_core::notes`, `skwir_core::companions`, the `tags`, `xmp`,
`tagspaces` and `name-tags` plugins). Binding, like `AGENTS.md`.
Reasoning: ADR-027 (stores), ADR-028 (companions), ADR-006 (copies).

## Stores

Notes live where the desktop and other applications keep them, never in
a database of ours. Each place is a store (`notes::NotesStore`,
registered in `App::notes` by its plugin); all share one model,
`notes::Notes`, where a color belongs to its tag.

| Plugin | Stores |
| --- | --- |
| `tags` | `user.*` attributes (`xdg.rs`, Dolphin's keys); a Mac's Finder attributes, under whichever name they reached Linux (`finder.rs`); `._` files where a Mac keeps them and on every volume that keeps no attributes, all of Windows' (`appledouble.rs`, which also keeps the desktop's attributes as `xdg.tags`) |
| `xmp` | sidecars `x.jpg.xmp`, and Adobe's `x.xmp` while its stem is its file's alone, edited in place so unknown content stays; embedded XMP, read for Properties only |
| `tagspaces` | `.ts/x.json`, a folder's `.ts/tsm.json` (exact color kept, read as the palette's nearest), `.ts/tsi.json` as a search hint |
| `name-tags` | `name[a b].ext` (TagSpaces, read only where a `.ts` folder exists); `name -- a b.ext` (filetags, off until asked) |

- A store in names is never reported as differing, never made to agree,
  never started, and holds no tag in a category. Writing a name is a
  rename: a plan of its own (`names.tag`; `names.untag` first has the
  other stores keep the tags), or, with its Write set to Update (Off by
  default), a `Rename` beside an edit of a file whose name is read as
  holding tags (ADR-027's 2026-10-18 amendment). The edit unfolds into
  both on the plan's thread (`SetNotes::unfolds`, from
  `NotesStore::renamed`), never when it is made; the name keeps its tags'
  order.

## Reading

- A folder's batch is read from every store with one `listxattr` per
  file (`NoteStores::read`), in the provider. A new store joins that read,
  never a read of its own per row.
- Notes kept inside an archive, of the files there, are read by a search
  alone (`locations.md`, ADR-186): the store names the member that holds a
  file's and reads its bytes (`notes::MemberNotes`), never opening the
  archive itself. None is written.
- A folder's `._` names are read once per listing; `x` is read again when
  `._x` changes.

## Writing

- An edit is a core `set_notes` step built with `app.notes.edit(entry)`,
  capturing the write policy when the plan is made. It writes every store
  the policy allows: those holding the file's notes, those set to create,
  and where the file's attributes are refused, the store its folder
  already uses, else AppleDouble.
- Whether a volume keeps attributes is asked of it, as a copy asks it by
  writing: `xattr::kept_in` reads one of the folder's, which the kernel
  answers by the handler a write goes to (Linux lists none, without
  refusing, where a volume keeps none). Every volume refuses them on
  Windows. A list of filesystems (`filesystem::apple_double`) only adds
  the volumes where a Mac's `._` files are read; it never decides where
  notes can be kept.
- Its inverse (`restore_notes`) puts back each store's exact bytes, and
  refuses if another application changed them since.
- A `._` file is rewritten whole as macOS lays it out, keeping every
  other attribute and its mode, through what an undo puts one back with
  (`raw::replace`: one started gets what the umask allows); one laid out otherwise, unreadable or
  larger than an undo keeps (`SIDE_FILE_LIMIT`) is never written, and
  its store says which (`Wrote::Refused`): an edit no store keeps says
  that, not that the volume keeps no notes. A
  store that finds its file beside one it cannot write (an XMP sidecar
  in UTF-16) leaves it alone and keeps nothing of it for the undo: the
  other stores are written.
- An edit of several files applies the change (`tags.edit`: add these,
  remove those; a tag renamed everywhere, `TagChange::rename`), to what
  each file holds when its step is applied, never a list written over
  each file.
- Commands take `entries`, so Properties and the tag editor act on what they
  showed, not on the selection at the time.
- A check pressed in the context menu's Tags submenu sets what it then
  shows (`tags.toggle` with `on`, told by the menu), never what the files
  are read to hold when it runs: pressed twice before the listing reads
  the first change, the second undoes the first. A tag is checked only
  when every file selected is known to have it, has a dash where some are,
  and is unknown where none is and some were not or could not be read; the
  last two give it. What a menu or a list offers to give is written as the
  user has it: as the files selected spell it, else as it is pinned, else
  as the vocabulary knows it, a name of Skwir's own (a color's) only where
  there is none. A tag's dot and its check in the submenu are one
  (`MenuItem::same`), though its spelling is learned while the menu is
  open. A place selected is no file.
- Stores that disagree are merged against what Skwir last wrote (a
  snapshot in the cache): another application's later edit wins; an
  emptied store is not an edit. Properties shows where notes are and which
  stores differ; `notes.agree` aligns them.
- A snapshot is the file's under its name in the folder holding it, that
  folder as its listing opens it (a link to it followed): the notes keep
  it so (`snapshot_key`), whatever id a reader holds, so a tag's, the
  shelf's and a folder's rows of one file merge alike.

## Tags

- **Color:** the user's (`tags.colors`), else the file's (a Finder tag,
  `keys::TAG_COLORS`), else the user's for the nearest category, else the
  name's (`metadata::tag_color`, a category's at the top). Of the nine
  colors, gray is worn only where it is chosen, given by a file or the
  tag's own name: the letters of a name pick among the first eight, whose
  order and number never change (every tag would change color).
- **The tags ready in the files' menu** (ADR-182, `tags::ready`): the
  pinned ones, then the seven a Mac has from the start, ten at most
  (`tags.ready`), with no list of their own. On a Mac the seven are the
  Finder's own, by the names it shows them by (`finder::names`), with no
  label. Elsewhere they are stored by their English names whatever language
  Skwir speaks, and shown in the window's as any tag with a label is. A
  Finder's list has a new tag that is the Finder's own, or named after a
  Finder color, with its digit (`finder::from_notes`); one there keeps its
  own.
- **A tag of files not read yet is unknown, never off** (`ready::Counted`,
  `registry::Check::Unknown`): the menu answers from what the listing
  knows of every file selected (of more than `ready::AT_HAND`, on a worker
  in slices, the window's thread waiting for none), has the first thousand
  it does not know
  read in their lanes, a folder's in batches (`NoteStores::read`), and is
  asked again (`ready::Unread`). What was read is held while a menu that
  asked is open (`MenuSource::held_by`): once none is, nothing is held and
  the read is cancelled. A plan that changed files selected has them read
  again, however many, whatever their listing says until it reads them too;
  any other plan leaves them and their reads alone. Of two answers about a
  file, the one asked later stands, the listing's own reads included
  (`Unread::learned`). While it reads, its answer says so
  (`menu_answer_so_far`).
- **Categories** are in names: `Places/France/Paris`
  (`metadata::TAG_SEPARATOR`, as digiKam; Lightroom's `a|b` reads as
  `a/b`). A category holds what is within it everywhere
  (`metadata::tag_within`): searches, index counts (each file once),
  renames (`Places` takes `Places/France` along, pin and color included),
  removals. Nothing writes categories onto files. A chip shows the leaf
  (`metadata::tag_leaf`), Properties the path. `tags.move` moves tags into a
  category.
- **Exclusive categories** are Skwir's `key:value`: a category holding
  one tag at a time (`tags.exclusive`, `metadata::TAG_EXCLUSIVE_SETTING`)
  replaces its value on every edit (`metadata::with_exclusive`), takes
  one tag in the tag editor, shows as its own Properties row (`Status:
  Draft`), and keeps the mark when renamed. A tag's menu offers it,
  named ("One “Status” Tag at a Time", checked while on), only for a
  category: a tag known with tags under it, or one already holding one
  at a time. A chip shows a value, so its menu offers the categories its
  tag is in, the outermost first (`browse::one_at_a_time`).

### A tag's label (ADR-175)

- The user's dictionaries may call a tag by a label
  (`skwir_core::tag_labels`, filled by the `tags` plugin from the files of
  `tags.labels`, in their order, empty with none), and after them Skwir
  says the seven tags named after colors in the window's language, whole
  tags only, and none on a Mac (`Dictionaries::shipped`). The tag is the data: files, plans, a
  query's text, the index, settings, exports and agents have it, and no
  label is ever written, compared or handed on.
- `metadata::tag_leaf` is data's: what draws a tag asks
  `tag_labels::drawn`, `drawn_among` for a list (two that would read the
  same say their own names) or `in_full`, and a sentence names it with
  `words::Tag`. What renames, merges or removes a tag everywhere names it
  with a `Name`: it is about the word in the files.
- What finds a tag as it is typed matches `tag_labels::label` too, and
  writes the tag. A tag's own name comes before a label. What is kept of
  labels keys on `tag_labels::revision`.
- Tags are ordered by their names, never by their labels, which may
  change while they are listed.

## The tags index

- A search by tag asks the indexes (`skwir_core::hints`, ADR-026: Baloo,
  and the plugin's `index.rs`, kept in pieces by folder, bounded by
  `tags.index_mb`), checks what they name, and walks anyway.
- The index learns from what providers read and from applied changes
  (`Executor::observe`), each remote's in its lane: a folder copied,
  restored, or moved in from where no count covered is counted.
- A batch of files is learned folder by folder: a folder's files are
  changed in place when none comes or goes, else merged with the batch
  once from its first name on; a folder moved or gone leaves the index
  whole (`State::take_folder`), never file by file. Counts by tag are
  kept in tag order, and the home folder's counts are summed once per
  batch.
- Renaming or removing a tag everywhere (`tags.rename`, `tags.delete`;
  several merge into one plan) takes its files from the search, as a plan
  for review. Under home, the tag's pin and color follow as a step of the
  same plan (`follow.rs`), so Undo restores them.
- **Counting** (`count.rs`): a tag location teaches the index every
  tagged file under its folder, hidden ones included, but what a walk
  leaves out below it (`walks::Below`, ADR-125: the exclusions kept from
  searches, a trash, the network mounts, remote.md "Walks"), covering the
  folder as of the count's start. A folder left out is not entered, but
  its own tags are read; one left out by a marker or beside its tool's
  file is known to the index (`TagIndex::mark_caches`), so what a pane
  taught it of what it holds is left out of its answers too. Shown again, even after a restart, it lists the counts at once,
  then checks: only files (and companions) whose change time moved, plus
  folders not seen before (by device, inode and path) and filesystems
  whose change times do not tell (`filesystem::change_times_tell`:
  network, FUSE). A folder checked once per run is checked again only on
  F5; between, the index follows what panes list and Skwir applies.
  `tags.counted` reports the state.
- A tag location's places count the files the index knows within each
  tag, never what the pane's lens keeps (ADR-107): another tag, a kind or
  a year filtering a tag's place is the pane's, kept as it goes elsewhere,
  and tested on each file's tags as the listing holds them.
- A check compares with the folders seen by the count that covers it: a
  folder above's, whose count never walked a folder it left out below it,
  so a folder in one is read whole.
- **A check reads a names index's journal instead of walking** where
  that journal is every change since the last count, of names and of
  change times alike (`names::Journal::complete`: skwird's, where the
  folder was live all along; ADR-150, 15): each count keeps the
  journal's mark taken before it read anything (`Covered::mark`), and
  the next reads only the folders the journal names, as a walk reads
  each: the folder holding each entry named, where that entry's own
  notes are read (a folder's too: a tag set on a folder moves its change
  time alone; a companions' folder is its folder's), a folder changed
  itself too, one made or moved in and what the index does not cover
  whole, each once, in path order (`count::nearest_kept`); a folder
  removed is taken off the folders seen. A folder's own notes kept
  inside it (TagSpaces' `.ts/tsm.json`) are read again in its folder
  when its companions' folder changed, by a walk and a journal alike. Following asks
  only what already runs (`NameIndex::follow`): a tag place opened
  starts no engine. Elsewhere, too old, or the mark another folder's
  (a folder above's covered it), the check walks.
- **Left out, not hidden** (ADR-125): what the counts and the tag places
  leave out is the exclusions kept from searches, decided below the
  place's folder; hidden entries are counted and listed, and the pane's
  Show hidden files decides what shows. A place marks an entry inside a
  hidden folder below its own (`Entry::in_hidden_folder`, set in `relist`
  and through `fs::hydrate_paths_with`, never by a stat), so with hidden
  files off it shows what a `tag:` search without `hidden:true` finds.
  The index answers at read time without what is left out below the root
  asked (`State::left_out`: the rules' names and paths, the caches
  found, the mounts), and keeps it: a count of such a folder uses it.
  A file a rule names is not learned, whoever teaches it
  (`TagIndex::learn`), and a count forgets one it knew.
- **The rules' fingerprint** is kept with the home counts and the
  coverage (`Meta::rule`): read under another (another list, 0.3.1's dot
  rule), the home counts are made again from the pieces and every folder
  is counted again: a check would not read a file it skipped before in a
  folder it walked. What notes are read (the stores read and the
  companions registered, `index::reads_of`, `Meta::reads`) is kept so
  too: another, and every folder is counted again, as a check reads only
  what changed and would leave a store turned on unread (an index kept
  before it was is counted again once). It is made again only when the
  registries move (`NoteStores::revision`, `Companions::revision`): it is
  asked for every folder a count walks. A place's
  per-run memo keys on both (`index::Under`). A count is of what was read
  before its coverage (`TagIndex::under`): one ending under another
  covers nothing (`cover` says so, under the index's lock) and is
  counted again.
- **The sidebar's suggestions** are the home folder's tags as its tag
  places count them (`TagIndex::top`): none from what walks leave out
  below it. Its counts are kept between pieces, without what the rules
  name; the network mounts' and the caches' pieces alone are read to take
  theirs out.
- The tags offered while one is typed (`vocabulary.rs`) are at most
  2,000; past that it forgets a tenth at a time, the tags only ever seen
  first (the least recently seen first), and the tags the user gave only
  when those alone pass the bound (the least recently used first).
- Every tag known is one answer (`tags.known`): those pinned, then the
  vocabulary's, then those the index counted under the home folder that
  it forgot or never saw, each once. The address field's `tag:` offers
  them after the folder's own ([locations.md](locations.md),
  "Searches").

## Companions (ADR-028)

- A companion (`._x`, an XMP sidecar, `.ts/x.json`) is declared by name
  rules (`companions::Companion`, registered in `App::companions`). The
  core agrees on them in three places:
  1. **Listing:** marked (`Listing::with_companions`), hidden when their
     file is listed unless hidden files and `core.show_companions` are
     both on. An orphan is an ordinary file. A pane showing nothing
     says which of the two hides what it holds (`Listing::unshown`).
  2. **Notes:** a change to a companion is a change to its file's notes.
  3. **Operations:** rename, move, copy, swap, trash, restore and delete
     carry companions in the same step, inverses included; a companion's
     destination taken is a conflict.
- Copying onto a volume that refuses attributes keeps them beside the
  file (`._` copied whole or created); where attributes are kept, a `._`
  file's are taken in. A copy fails only when nothing can keep them.
  Copies keep every `user.*` attribute (ADR-006).
- **On macOS, where its volume keeps attributes in `._` files, a `._x`
  is the system's** (ADR-028, 2026-11-29): any volume but a local APFS
  or HFS+ disk (`xattr::native_in`), where they are kept: FAT, exFAT, a
  share without streams, a FUSE program refusing them, whose kernel
  renames and removes them with their file. There
  `Companions::existing` finds no companion holding attributes
  (`system_keeps_attributes`, the volume asked once a folder a moment):
  no operation carries it, no copy reads it; a copy of its folder still
  skips it (`Companions::holds_attributes_of`). Ask the registry, never
  `of` and a stat: Skwir moving a `._x` the kernel had moved failed
  every copy onto a stick (issue #19). On a local APFS or HFS+ disk,
  or where macOS refuses them, Skwir keeps `._x` as on Linux: a copy of its folder that skipped it without taking it in
  lost it.
- **Hidden as a dot hides it.** What Skwir makes for a companion that a
  dot hides on Unix (a `._x` started, written again by an undo or placed
  by a copy; a `.ts` folder made) takes the system's hidden mark where
  its volume keeps one (`fs::hidden::made`, `fs::hidden::create_dir_all`:
  Windows' attribute; FAT's and exFAT's from Linux too), so Explorer
  hides it as a Mac and Linux do. A sidecar a person handles
  (`x.jpg.xmp`) is never marked, nor a file another program made. A file
  replaced whole keeps the mark it had (`file::take_place`). Best effort:
  a volume without the mark leaves it as it was.
- **What is beside a file is read with its metadata**
  (`companions::BesideProvider`, core's, run wherever a folder's files
  are filled: a folder shown, the Trash, Recent, the shelf, a search's
  hits once asked for): its
  companions (`keys::COMPANIONS`, their paths from its folder) and, for
  a companion, the file it belongs to (`keys::COMPANION_OF`, gone where
  it is not there). Properties reads them from the entry, so they come
  with the rest, for every rule. Each rule's names are looked up, never
  stat-ed one by one: in the folder's listing (`fill_listed`), else in
  the names some rule claims of the folder (`Companion::claims`), read
  once while it is unchanged (`FolderNames`); a folder of companions
  (`.ts`) is read once while unchanged, only where it is there. A rule
  whose `follows` asks more of the folder (Adobe's `x.xmp`, its file's
  only while no other file shares its stem) reads it once while
  unchanged too (the XMP rule's `Stems`), never once per file: a copy of
  a folder of photos and their sidecars costs the folder's size, not its
  square.
- A batch whose folder's names are all known is filled with them
  (`MetadataProvider::fill_listed`): stores find companions in the
  listing, not the folder.
- Tests needing a volume without attributes use `SKWIR_NO_XATTR_DIR` (a
  `bindfs --xattr-none` mount).
