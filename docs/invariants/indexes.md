# Index invariants: the harvest, the text field, the index plugins

Read this before working on `skwir_core::harvest`, the text field
(`keys::TEXT`) or a provider of it, the `index`, `fulltext` or
`semantic` plugins, the hints' coverage, or anything that reads files no
one asked to see. Binding, like `AGENTS.md`. Reasoning: ADR-089
(lifetimes), ADR-090 (trigrams), ADR-091 (derived facts as fields),
ADR-092 (scope and pace), ADR-094 (vectors); the design is
`docs/indexing-and-ai.md`. Built 2026-12-01: the harvest, the text field
and its readers, the index and fulltext plugins; `semantic` 2026-12-08 and
2026-12-09 (names, then texts' passages). Their tests run on Linux, on
GitHub's Mac and Windows runners and under Wine; what tells the pace when
the machine is busy, on battery or short of memory, and the harvest's
lowest priority, are Linux's alone (`docs/PORTING.md`, Parity). The rules
bind what is built.

## Every index is an accelerator

- Absent, damaged, of another layout, behind or over its room, an index
  changes what is fast, never what is found: the scan, the walk or a
  read answers instead. Nothing waits for an index to be built.
- An index lives in the deletable cache, in segments added and merged in
  the background, never rewritten whole. Its header records the layout
  version and every array's width; a mismatch rebuilds. A save that
  fails keeps what was in memory and its "as of".
- An index is read when a search needs it (the index of contents by
  offset, only the blocks the search asks) and let go of after minutes
  unused; nothing is loaded before the first frame or kept for the
  window's lifetime.

## Coverage is never overstated

- Every answer from an index carries a proof (`coverage::Proof`): live
  since a time (every change applied up to a barrier), checked at a time
  (reconciled against the folders then), as of a time (loaded, not yet
  reconciled), or not covered and why. The four words are skwird's; the
  footer says them (`location::RestsOn`), and `entries` answers them.
- An index names what `name_match` finds, a term in both its forms: one
  whose connection does not say it does (`Session::both_forms`) proves
  only a search whose every name term is matched alike as written
  (`Query::as_written`: every ASCII one).
- A claim never skips the scan; a proof does (ADR-050). Under a covered
  root a search considers what the index names and nothing else; under
  any other it hints and scans, or, for meaning, lists what it has and
  says what it leaves out: the coverage of the index that covers its
  root, its holes counted as left out (two indexes answering one search,
  names and passages, the weaker of the two); where none covers it (an index of
  `~/Documents` asked of `~`), not covered (`Proof::NotCovered`), never
  an "as of" it cannot prove, and never an error while an index of
  meaning answers.
  One exception, whether a folder a lens filters leads anywhere (ADR-126,
  10): the tags index that covers it answers, as the sidebar's counts
  are, since only whether the folder shows is at stake, never what a
  search finds; a folder asked about after a change or F5 is walked, as
  the index learns of a plan's changes after it.
- A dropped change, a root over its room, a folder denied, a remote or a
  removable volume lowers the proof at once for the subtree concerned.
- A failed read is unread, counted with its reason, retried at the next
  reconcile; never an empty answer, never evidence of absence: a file
  the index could not read (too large, a read that failed) is among what
  it names for any `content:` pattern, and the search greps it as the
  walk does (`Status::unread_files_below`); what the search then cannot
  read (past what it reads, denied, a line too long: `lang::Grep::Unread`)
  it says, as files not read (`RestsOn::unread`). The walk says nothing
  of what it could not read.
- The scan is the correctness reference for `content:`; a test runs the
  bench's queries through the index and the scan and compares. Each file
  an index of contents names is matched by the search itself, which
  reads a file as far as the harvest may (`preview::WHOLE_FULL`, the top
  of `index.max_mb`), a line up to what a quick preview holds whole
  (`preview::WHOLE`; past it, what came before matches).
- As built, one known gap: under a root an index of contents proves, a
  file the index does not read by type (a picture, sound, video, an
  archive) is not searched by content, where the walk would match its
  bytes up to its first NUL, which such files hold early.
- An index registered since (its plugin turned on), or one that no
  longer holds what it was handed (`Indexer::holds`: damaged, deleted),
  catches up: it is handed every file the others hold, read for its own
  keys alone, and the others are handed nothing again. The record keeps
  the indexes that hold every file, and how far each catching up went
  (the last file, in the order of their paths, it made durable): a run
  that ends before, as a pause ends it, is gone on with from there,
  never back (a run that ends among the files read again for every
  index, before where it went, leaves it there), and such a run walks,
  as a journal's changes alone would hand it nothing else. A file one of
  Skwir's plans moves from after where an index catching up went to at
  or before it was never handed to that index, and is read again for
  every index. Each file read for the indexes catching up alone is
  handed to those it was read for, never to another catching up, which
  holds it already; one that cannot be read for them (too large now, a
  read that failed) is handed unread to the indexes of names among them
  alone, and counts as not read until a run reads it for every index.
  One that caught up holds every file once a run is whole
  (`harvest::Status::holds_all`). One that comes to a run with nowhere
  to go on from (no cursor: its plugin turned on again, or absent from a
  run since) while it holds files of the root is told to forget the root
  first, then handed every file: what went while it was away, which no
  run told it, is not kept. A record of a layout before, which does not
  say what its files were read with, is read again whole, for every
  index.
- An index past its room (`Indexer::room_left` 0) while another has room
  leaves the run before the next batch: it is handed nothing more (no
  file, nothing to let go of), still makes durable what it was handed,
  and the record no longer says it holds every file, so no proof rests
  on it and its searches walk. It catches up once a run finds room made,
  from where it left, never past a file it was not handed: what the
  record says read after that is read for it alone. Every index past
  its room: the run ends there, full, as before. The Index page says
  full only then; one index full, among others or alone, says so beside
  its room's setting (`SettingSpec::warning`): its plugin knows it as
  the harvest asks its room, before each batch and once more after what
  may make room (the roots told as a run begins, each root's run ended,
  a root or a drive forgotten: `Indexer::room_left`), and once the room
  changed, the plugin was turned on or what it keeps changed beside
  (meaning's texts turned off or read to another length: what its folder
  takes, read on a worker), and declares the setting again only as that
  changes. Room made otherwise than by the setting is said though no run
  reads anything.
- The proof an index's answers rest on is the root's only where that
  index holds every file: `Harvest::covering(id, path)` says nothing
  proved for an index catching up, so a search there walks.
- A file is read for the keys of the indexes that want it, and opened
  only where they ask one: an index of names (no key) is handed every
  file it wants unread, a file too large or unreadable for the others
  too; the others are handed only what was read for them. A file read
  before (or waiting to be read again) that cannot be read now (grown
  past `index.max_mb`, a read that failed) is forgotten by every index
  with keys that wants it, before anything of the batch is handed, and
  its record says it not read; one never read, or not readable already,
  asks nothing of them.
- A field provider of what the indexes ask that answers in another
  version than the record's files were read with
  (`FieldProvider::version`), or that came since, has read again the
  files it answers, never every file: the record keeps those providers'
  versions, and each file's provider is the one a read of its name
  chooses (`Fields::answerer`, by type, the readers before the
  fallback). A provider gone since leaves its files to the fallback or
  to none: those are read again too. A file the reader its name chose
  declined (`fields::NotMine`: a protein's `.pdb`, no Palm book) was
  answered by the key's fallback, and its record says so (layout 10;
  one of layout 9 says it of none until each file is read again): it is
  read again where that fallback answers otherwise
  (`Fields::fallback_answerer`), or any provider went. Until read again,
  such a file is counted as not read (`harvest`'s stale state), so a
  search resting on the index reads it as the walk would; and while any
  file waits so (marked by a provider, or by a plan's change, below),
  the root's proof is "as of" its last check, for the whole root, until
  a whole run checks it again. The fingerprint makes the run walk
  (below).

## Scope

- Only roots the user set (`index.roots`, the XDG user folders by
  default) and never the home folder itself; the exclusions kept from
  the index (`exclusions::Role::Index`, ADR-125, edited on the
  Exclusions page), and its own markers (`.noindex`, `.nomedia`,
  `.trackerignore`) beside `CACHEDIR.TAG`; hidden entries off; a network
  mount below a root (`walks::mounts_below`) and the kernel's own
  filesystems not entered. A local mount below a root (a drive mounted
  in a folder indexed) is entered, read as that root's.
- A private folder is never entered, never read, never indexed, never
  named to a helper: `Scope::enters` asks `Privacy` before a folder, on a
  worker. An encrypted volume whose key the cache is not behind is one
  while it is open (ADR-172, 15), unless the user left it unprotected:
  an index is a file read in place, which nothing seals. The tags index
  keeps what it learns there in memory alone, in an index of its own
  (`index::Apart`), and counts a volume from its own folder, never from
  one above, as a network mount; a tag met only there is never written.
- A package (ADR-158), a file as shown with nothing to read as one, is
  never entered and is no hole (`walks::Below::is_package`): what a plan
  moves into one, or a folder renamed into one, is let go of
  (`Harvest::observe`).
- A remote is never read unasked (`docs/invariants/remote.md`); a
  removable volume is asked once per volume, and the answer kept by its
  UUID.
- An index keeps a folder per root, named by the root's key
  (`harvest::root_key`, which needs the root stat-ed), and says in it
  what root it is of, who asked it and, for a drive, its identity as its
  owner spells it (`harvest::KeptFor`); a root's record says the same,
  at its head. Only a run writes it (`InScope::kept_for`, from the run's
  scope; an open outside a run, a search or a plan's change, writes
  nothing), and a folder is made saying it from the first (made aside,
  renamed into place). As a run begins every index is told the roots in
  scope (`Indexer::roots`: the settings' and the drives asked not below
  one, for the whole scope even where one folder is read now), and,
  under the user's lock alone, removes the folders and the records of
  roots no longer indexed (`InScope::lets_go`): one whose root is out of
  scope (a former root now below a root too, as only a root has an
  index of its own), or in scope with a key that can be computed and
  differs. Never one whose root cannot be stat-ed while in scope (a
  folder on a drive unplugged). A drive's (asked by skwird, ADR-092, 1)
  is keyed by its identity (`harvest::volume_key`, the identity hashed,
  never stat-ed): one index and one record wherever and as whatever
  device it is mounted, two drives taking turns at one mount point two.
  One keyed otherwise (by a device number, before; or with no identity)
  is an old copy, let go of. One keyed so goes only on a forget: Skwir's
  own word forgot it (kept or forgotten through Skwir: its question, its
  menu, the Index page, a command; the later word of every Skwir of the
  user standing, in the skwird plugin's state file, read in as each run
  begins), unless a later keep, a label taken since, or skwird's answer
  keeps it; or at once when skwird forgets it (`Harvest::forget_asked`:
  withdrawn from what is asked first, every folder and record of it
  under any key, a root the settings name excepted, and no run makes it
  again before the next begins). Never because something lacks it:
  skwird's answer (an engine that could not read its saved list answers
  none, and no answer drops a drive's label), a state file that cannot
  be read (a later Skwir's: never saved over either) or holds nothing, a
  view not merged yet. A drive forgotten outside Skwir keeps its index
  until it is forgotten in Skwir; where Skwir keeps a drive skwird's
  answer lacks, the Index page lists it, not indexed by skwird, to keep
  again or forget. A drive is read only while skwird says it is indexed
  and mounted, never away, let go of before an eject, or a twin, and
  only while the mount at its point is the one there as skwird was asked
  (`fs::reach::Mount::id`; another made there since, or none, and it is
  withdrawn, for runs and searches alike, until skwird says again: a
  drive plugged in again while no engine runs waits for skwird's next
  answer; a Mac's mount tells the same disk at the same `/Volumes` name
  from another only by what it mounts); a drive another Skwir forgot
  after the answer that asked it is read no more.
  A drive the settings also name is the settings' root, keyed by its
  folder. A drive forgotten during a run, or another put at its mount
  point, is not read after (its turn skipped; checked after the walk,
  before each batch is read and handed, and before the record is saved:
  its path, its identity and its mount), its index let go of writing
  nothing more and not opened, made or marked again before the next run
  (no merge makes its folder again); a run's folder is the one the run's
  key names, and only the folder a drive's identity names says it is
  that drive's. Where the drive at a path goes, is another, or is newly
  asked, what was known of the path goes (its proof, what plans changed
  under it, the index open of it).
  One that says nothing (made by 0.9.0) goes where its root is not in
  scope and its index is of a layout before or empty, built again from
  every file anyway (an away drive's included, rebuilt when plugged in
  as it would be); a record that says nothing likewise, as a record of a
  layout before reads every file again; one that cannot be read (a
  newer layout, a read that failed) is left. Never one held or writing (one
  open and idle is let go of first). A folder removed is renamed aside
  (`.gone-…`) under the open indexes' lock and deleted after it, what is
  left aside deleted at the next run; the room counts what stays.
- **One index a root, kept once.** All of the above, and an index opened
  on demand, let go of after minutes unused, told again what plans
  changed while it was let go of or turned off (`Rooted::stop` keeps
  what it was told and did not write, writing nothing), proved by its
  mark, and shut out from a forget or a drive retaken until the next run
  begins (a checkpoint of a root let go of during a run fails: it
  vouches for nothing its index did not write), is
  `harvest::Rooted`, over the plugin's own index (`harvest::RootIndex`:
  open from a folder, write, clear, what it buffers and was told, what
  it does after a run). An index of roots takes it (the index of
  contents, the index of meaning's names and passages, each its own);
  none keeps a copy of its own. Two indexes one plugin keeps of the
  same roots share its room (`room_left` says what both have left). An
  index of passages reads the text field the harvest read once
  (`keys::TEXT`), never the file again; how much of each text it reads
  is in its fingerprint, so another amount is another index, every text
  read again.
- A file past `index.max_mb` (by default the previews' quick bound,
  `preview::WHOLE`; at most `preview::WHOLE_FULL`, as far as a search
  reads), a special file or a link's own entry is not read; a link's
  target is read under its own name only.

## One read per file

- A derived fact is a field (`FieldProvider`, ADR-023): the harvest asks
  `Fields::get_all` for the union of the indexers' keys, so a file is
  read once per version for every index; an index never opens a file.
- The harvest holds what it read of a file (`preview::Held`, ADR-101)
  and every provider it asks reads that (`FieldProvider::read_held`),
  never the path again: a document's text and its hash are one read.
- A text file whose text the field may not hold whole (past a third of
  `fields::TEXT_MAX`: a byte decodes to three at most) is read to its
  end, up to `index.max_mb`, as a stream (`FieldProvider::stream_held`,
  IX-13): its text, decoded as `content:` reads it (a UTF-16 mark, up to
  its first NUL), handed piece by piece in whole characters to the sinks
  of the indexes that take it so (`Indexer::text_sink`: the index of
  contents makes its trigrams, length and parts as it comes), never
  held whole (its hash, which nothing asks with it, is read apart). An
  index that takes its text whole is handed, from the same read, its
  first `fields::TEXT_MAX`, as the field holds a text (TX-2). A smaller
  text file is read whole, as the field holds all of it.
- A document's text is core's field (`keys::TEXT`), answered by the
  plugin that previews the document, for its own types, with the
  preview's reader under the previews' quick bounds; a key's providers
  are chosen by the file's type, never by an extension list. A picture
  is read from the thumbnail service, never the original; sound from the
  media helper's PCM. What the index holds is what the preview shows.
- Two keys: identity and version, as every field; and the content hash
  (`index/by-hash`, not built: nothing keeps answers by hash yet, and
  the harvest asks no hash), to be computed in the same read when the
  file was held whole, so a file met under another identity is not read
  again; a file's hash is read whole (`hash_of`) where the cleaners ask
  it.
- A preview or a thumbnail that already has a fact teaches it
  (`Fields::teach`); a plugin never depends on `index` for it, nor
  `index` on a reader plugin: they meet at core's keys.

## Pace

- The harvest is one lane at `Priority::Background`, one batch in
  flight, on a thread of its own at the lowest priority the system gives
  without privileges (`harvest::lower_this_thread`: on Linux niceness 19,
  which the disk's best-effort class follows; elsewhere nothing yet,
  `docs/PORTING.md`); the helper likewise when the harvest calls it.
- Before every batch, `harvest::Pace` holds: no input to Skwir for two
  seconds (`App::last_input`), load below the core count, not on battery
  unless Always, no memory pressure. A batch is at most 64 files,
  32 MB, or what it read in 250 ms, the file under way finished
  (`BATCH_TIME`: a file read by a helper, a PDF, costs a process, and 64
  of them seconds, longer than the two seconds an input is waited out,
  which would pass unseen); a text file read as a stream asks the pace
  every 32 MB of it, and one the pace ends within is read again by the
  next run. The pause after input is a budget (`harvest_yield_us`).
- A run writes its root's record (every index's checkpoint first) every
  2048 files handed or 30 s of reading, whichever comes first
  (`SAVE_FILES`, `SAVE_READING`), never by batches: a batch of slow
  files may be one file, and each write is a segment of the index of
  contents. A write appends what changed since (`Record::save`: the
  files changed, the head where it changed, each frame hashed) and
  writes the record whole only where what is appended would outgrow it,
  or where its file is not as the run left it: what a run writes stays
  linear in what it reads (some four times the record over a first
  run), never the whole record at each write. A save cut off leaves a
  frame that ends short or whose hash differs: read back, what came
  before it stands, and the next save writes it whole. Each write asks
  first whether its root is still read (forgotten, its drive gone or
  another: `Harvest::read_no_more`, as before a batch), and none is made
  of a root let go of. A record of the layout before (9) is read back
  and written whole, in this one, at its next save.
- `posix_fadvise(DONTNEED)` after extracting a file over a megabyte (not
  built: what the harvest reads stays in the page cache as any read's,
  a text file streamed up to `index.max_mb` included); one file at a
  time on a rotational drive; one inference at a time.
- `index.background` is Off by default. Each index has a cap
  (`<id>.mb`) and says when it stopped learning.
- Without a window (`skwir index`), the session's idle signal stands for
  `App::last_input`; a desktop that gives none leaves the run reading
  nothing, and the Index page says so. One harvest runs at a time for a
  user (a lock in the `index` namespace); a windowless run ends after
  its batch when a window opens.
- The service manager's entry is the switch's (`index.while_closed`):
  written and removed by it alone, stopped before it is removed, removed
  with the plugin, taken back when the manager fails. Tests never touch
  the user's manager.
- `just idle-pss` with the indexes' plugins and the AI group's on and
  idle equals the baseline.

## Freshness

- Where a names index follows a root (skwird keeping it live,
  `NameIndexes::follow`, nothing started), a run reads its journal
  (`changes {root, since}`, through the names seam: `Session::changes`,
  as the tags index does since ADR-150, 15) from the mark the root's
  last whole run took before it read anything, kept in the root's
  record with the scope's fingerprint (what decides what a walk reads
  and no journal tells: the index exclusions' and privacy's rules,
  hidden entries, the largest file, the field providers and their
  versions, the indexes fed and theirs, `Indexer::version`, and Skwir's
  own version), in place of a walk: the folder holding each change is
  listed, a folder made, moved in, entered anew or not covered is
  walked whole, what the record holds below a folder gone or left out
  is let go of, and the files the last runs could not read are looked
  at again. It asks the index's barrier first (`Session::sync`), so
  what the index heard and has not applied is in the journal, and asks
  each folder it reads whether it, or one between it and the root, is
  hidden (`fs::hidden::within`), as a walk's listing tells. It walks
  instead where the barrier fails, the journal is not every change
  (`Journal::complete`) or tells more than 20,000, the root itself (or
  a folder above it) came, went or is not covered, the scope's
  fingerprint changed, the last run was not whole, the indexes are
  not those it fed (01a1bd7b, 9c66e764), or the root's last walk (kept
  in its record) is a day old or more by the wall clock, or ahead of
  it (a clock gone back): a walk a day at least, for what neither the
  journal nor the fingerprint tells (the type database updated). A
  record of a layout before says no walk. The proof is the same:
  checked when the run began, the journal's mark taken after.
- The check, where no journal serves: every folder in scope is listed
  and every file stat-ed, and re-read where its version moved. No table
  of folders is kept (ADR-089, 5, not built on purpose): a folder's
  change time tells what was named, removed or renamed in it, never a
  file written in place, so every file must be stat-ed anyway; the
  table would spare only the listing of folders that did not change,
  and the journal spares both where skwird keeps the root.
- Skwir's own plans tell the indexers what they changed
  (`Executor::observe`): renames and moves re-key where every indexer
  says it follows renames (the index of contents does, and the index of
  meaning: its names' index keeps a move pending, with no look at a
  file, and embeds the new names under the index's own lock when next
  used, failing that saying it holds nothing; its passages' index moves
  a file's rows as they are, its text unchanged), so an
  indexer that does not makes every index read a moved file again;
  trashing forgets, writes re-read; two files that swap names are
  forgotten at both, by every index, and read again. What the plans
  changed (moved, let go of: trashed, deleted, moved out) is kept per
  root in one list, in the order done, 4096 changes at most, each with
  the indexes it was told to (by identity: one registered anew, its
  plugin turned off and on, is another); the next run does them to its
  record in that order: a move followed where every index of the run was
  told it and follows renames, both its paths taken out otherwise, what
  went taken out, so a file put back by Undo, the same size and time, is
  read again. A change an index of the run was not told leaves its
  paths, and what is below them, to be read again (stale: what is there
  is read for every index, what went is found gone and told to every
  index). Past 4096 changes, only their paths are kept, marked to read
  again as the run begins, a folder standing for what is below it past
  as many paths (the root at worst); a change after one past goes past
  too, as those are done after the list. A run that ends before it
  writes its record (paused or cancelled in its walk) keeps what it took
  for the next, unless its root is read no more. These are kept in the
  process that ran the plan: a `skwir index` run does not see what a
  window's plans changed, which the window's next run reads.
- A loaded index is "as of" until the session's first reconcile ends.

## Formats

- Trigram segments: about 32 MB of text each, a document table, the
  segment's trigrams sorted with a posting list each, tombstones;
  queries planned from the regex's HIR (`crates/bench/src/trigram.rs`
  is the reference). Layout 2: the posting lists in blocks of 64 KiB
  and the directory (each trigram, where its list starts) in blocks of
  512 trigrams, every block hashed in a summary the header hashes. A
  search reads by offset only the summary (once) and the blocks holding
  the trigrams it asks, and checks each against its hash; what the
  searches read is kept while the index is open, 16 MiB at most. A merge
  reads its segments a block at a time and keeps none. A block not as
  written damages its segment: its files are named, never fewer, and
  the index is built again. Not memory-mapped (no mmap dependency, no
  unsafe).
- Vector segments: per root, model and tier (names; texts' passages and
  how much of each text is read), the store's layout (`store::LAYOUT`)
  in the folder's name, so another opens a folder of its own and the
  one before is removed; each row a file's own (its name's vector) or a
  passage of its text (its file, its byte range in the text field, its
  vector), named so that a file's rows are one run in name order, whose
  first rows a bit table marks; int8 vectors with a scale each,
  tombstones; the model's id, version and dimension in the header, so
  another model's vectors never pass for these; the rows hashed by
  blocks, so a search checks each block it reads. A file's rows are
  added, forgotten and moved together. A search is exact, by brute
  force: its rows cut in slices the calling thread and the idle workers
  take in turn (`scheduler::share`), each keeping its best files, each
  at its best row and scored by the slice where its run begins, then
  merged in a total order (score, segment, row), so the answer is the
  same whoever read which slice. `int8` rows are scored by one portable
  code compiled a second time for AVX2 where the processor has it
  (`x86_64` alone, picked at run time), each score the same to the bit.
  An approximate index only past a million vectors in a root, by
  measurement (a million rows of 256: 15 ms warm on 8 workers, 71 ms
  cold, 2026-12-08).
- A root is keyed by its folder's kept identity (`FileId::kept_as`), so a
  root moved keeps its index; a drive skwird keeps by its own identity
  (`harvest::volume_key`), so it keeps one index wherever it is mounted.

## Tests

- Fixtures are synthetic: bilingual names, generated documents, pictures
  of shapes and rendered words; never a real path, never a real name.
- Each way coverage can be lost has a test: a change while Skwir was
  down, a folder whose times `tar` set back, a folder denied then
  readable, a read cut short, a root over its room, a remote under a
  root, a `.private` marker added later, an index past its room among
  others, a plan's change an index was not told, a file that cannot be
  read now, a file its reader declined whose fallback answers anew.
- The harvest pauses within one batch of a simulated input, and resumes;
  a private folder added mid-harvest is not read; an index deleted
  mid-search answers from the scan.
