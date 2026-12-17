# Remote invariants: remote folders, lanes, connectors, addresses

Read this before touching what reads a path that may be across a network
(listing, stat, thumbnails, previews, walks, the sidebar's measures), the
`remote` plugin, or a connector. Binding, like `AGENTS.md`. Reasoning:
ADR-077 (which revises ADR-021).

## A remote folder is a folder

- A remote is a mount an installed tool made (sshfs, GVfs, rclone, the
  kernel's NFS and CIFS, a Windows share). Its folders are path
  locations: everything that works in a folder works there. Skwir speaks
  no file-system protocol and stores no credential.
- Whether a path is remote is `skwir_core::fs::reach` (`of`, `lane`,
  `of_device`): the system's mount table, read again when older than a
  second, at once after a mount made or let go of here
  (`reach::changed`), and once the system says another program changed
  it (`reach::follow`). Never decide it by reading the path: a lookup is
  in memory, from any thread. Never `canonicalize` a path to classify it.
  On Windows the table lists the drives and the shares the session is
  connected to, which every network provider answers (MPR, never
  promised from memory): read on a thread of their own as the table is
  read and before a drive come or gone is told, never by a lookup, which
  takes a mapped drive's share from the table's own entry; a share's
  path is told by its text, its server and share in lowercase, as
  `volume_of` names it (one lane, one rule, however it is typed).
- **The table is followed**, never polled (`reach::follow`, one thread
  for every follower, each until its lifetime ends): on Linux the kernel
  marks `/proc/self/mountinfo` held open (`POLLPRI`) at any mount or
  unmount of the namespace, on macOS kqueue's file system filter
  (`EVFILT_FS`) says one, on Windows the folders programs mount in
  (`reach::mounts_in`) are watched; a burst settles (250 ms) into one
  call, one at least every 2 s while it goes on (`watch::SETTLED_WITHIN`:
  a test suite mounting, a container started again and again). Elsewhere nothing is told, and what shows mounts reads them again
  as a window comes to the front. A follower starts work and never waits
  for it. Tested in a user and mount namespace of the test's own
  (`the_table_is_followed`), never by mounting in the session's.
- **Reading the table touches no mount**: a FUSE mount's number (its
  unique number, `statx` of its point) is worked out the first time its
  own device is asked (`reach::mount_of`, `MadeUp`), by what reads that
  mount's files anyway, never at a read of the table, which every
  process following the table makes as a mount comes or goes, nor for
  another mount. What is known of a mount (what reads proved, a refusal
  of attributes) is known by what the table holds, its point and device
  (`reach::MountKey`), and let go of once a read of the table lists it no
  more: at once where the table is followed, so a mount let go of and
  made again is another; one made again at once, within one settled
  change, is taken as the one before.
- A path reached through a link into a remote is told by its folder's
  device once opened (`reach::of_device`): the folder listing takes its
  lane from it. A plan names each folder it meets as the table does,
  once (`reach::Met`: links resolved, nothing on a remote read), and
  asks that (operations.md, "A remote reached through a link").

## Lanes

- Work that reads a path that may be remote says what it reads, and
  core picks its lane: `Scheduler::spawn_reading(reads, …)`, its
  `fs::reach::Reads` being `Nothing` (nothing a remote holds),
  `Lane` (known already: a remote's own work, a folder's as its listing
  found it opening it, `OpenLocation::lane`, which `App::pane_reads`
  gives for what a pane shows), `File` (a path with the identity a stat
  gave what is read: `Reads::entry`, `Reads::content` of a reference to
  what is read, a preview's or a thumbnail's request's,
  `Entry::content_file`: a link's target's, never the link's own, which
  is on its folder's volume whatever it leads to) or `Path` (a path
  alone: a name typed, the clipboard's, a drop's, a reference that may
  name a link as itself, a selection's, the shelf's, a tag's, what only
  an `EntryId` names; `Reads::first` for files that lie together, a
  selection's). In the window, `Shell::off_thread`, `off_thread_until`
  and `latest::Latest::ask` take it first, with no default, so every
  caller says one; a lane of the caller's own for this machine's files
  (the icons') is `spawn_reading_or`. No caller names a lane from a
  path's text: a link on its way may lead into a remote
  (`~/tablet/a.jpg`), which the text does not say.
- The lane is told from memory where it can be (`Reads::known`,
  `reach::lane_known`: the path's text, no remote mounted, the device a
  stat named, Linux's table naming each remote's; a bridge's device
  names none of its folders), and queued at once. Where it cannot be,
  it is named on a worker, each folder on the way read once
  (`reach::Met`, never a remote's): off the window's thread where the
  work is asked, on it by a job of the shared lane that runs the work
  there or moves it to the remote's lane. The work asks
  `scheduler::running_lane` for the lane it runs in.
- Work on files from many places (the shelf, the recent files, what a
  plan touched, which the tags index learns, a drop of URLs) is split by
  lane (`Scheduler::split_reading`; on a worker, `reach::split`), a job
  each: a server that stops answering holds its own files' job, never
  the others'. What it ranks without reading (Jump's recent files) is
  not read there at all.
- A rule that keeps a remote unread unasked (its thumbnails, a walk
  below a root, a field) asks the same: from memory `reach::lane_known`
  or `Reads::remote_known`, on a worker `reach::remote_named` or
  `Reads::remote_in`, in a job `running_lane`. The text alone
  (`reach::of`) is asked only of a path no link leads through: a pane's
  folder as its listing holds it (`OpenLocation::holds`, links
  resolved), a mount's point.
- A lane runs at most `LANE_RUNS` jobs at once, and always one
  fewer than the pool's workers; the rest wait their turn without
  holding a worker (cancelled ones are let go of as more park, and with
  the pool). A remote that stops answering holds its own jobs, never the
  window, local work, or another remote's.
- A worker busy past `STUCK` while work waits is replaced, up to the
  pool's size again, whether or not more work is asked after (a look is
  planned `STUCK` later): a call that never returns costs a thread, not
  the pool.
- A job that serves one request after another (a remote's thumbnails)
  says each begun with `scheduler::progress`: its lane is not taken for
  stalled however long the job runs.
- A question that must be answered whether or not the server answers
  (whether an agent may be handed a path: `permissions::Checker`) asks
  it in the remote's lane and waits `reach::NOT_ANSWERING` at most; what
  no answer came for is taken the safe way (private), never as asked.
- Work that reads nothing of a remote (closing a folder: its watch, its
  descriptor) runs in the shared lane, never behind a held one.
- A remote whose lane has run a job for `reach::NOT_ANSWERING` (three seconds)
  while its folder is listed is said not to answer in the pane's banner
  (`Scheduler::stalled`, `ui/loading.rs`), looked at again each second
  while it is listed, never once it is. The banner offers to leave it (Go
  Back, else Go Home) and to let go of the server (Disconnect, its place's
  Eject); an address still connecting, to cancel.
- No lock shared beyond one remote is held across a call that reaches a
  path (`inotify_add_watch`, `statvfs`, `open`): take what is needed,
  let go, call, then take the lock again. What such a call may race with
  is settled after it, never by holding on to things while it runs (the
  watcher adds again a descriptor let go of during its add; it keeps no
  orphan).

## What differs on a network

- Search root opening, traversal, operation rechecks and hydration run in
  the root's remote lane. Keep a lane learned from the opened root's
  device for aliases, and move traversal there before reading descendants.
  A walk of a remote's tree (a search's, a tag count's) runs on its job's
  own thread, a folder at a time as a listing reads one: never threads of
  the walker's own, which would ask the server as many at once as the
  machine has cores, outside the lane, and be held by it unstood-in-for
  (`a_server_that_stops_answering_holds_no_more_than_its_lane`).

- Tool arguments use the receiving program's grammar. Rsync's `-e`
  command doubles an embedded matching quote and treats backslashes
  literally; it is not shell quoting. Test serialization through rsync
  with a recording SSH stand-in, without contacting a server. What a tool
  says as it copies is read as the one installed says it, a test asking
  it the same (`rsync::what_the_installed_rsync_says_is_read`): rsync
  3.5.2 gave its count of bytes a unit, which went unread, so no bar
  moved and a batch cut short kept nothing to go on from. The same test
  holds that an rsync installed and not taken (a Mac's openrsync) does
  not copy as asked; stand-ins for rsyncs that refuse an option, here or
  on the server, lack one use's, or say their bytes in units hold that
  none of them is taken.

- **Thumbnails** follow the rule of the remote holding what is read, a
  link on the way followed (`Registry::remotes`, `App::shows_thumbnail`
  of a `Reads`, `App::thumbnails_rule`; on the window's thread, a file
  whose stat names no device the table does, a Mac's or Windows', is
  told by its path's text): Never, Small files (`Thumbnails::SMALL`),
  Always, or Automatic (Always on the local network, Never otherwise or
  when unsure; Small files on the local network where its program reads
  a file whole before any part of it, kio-fuse over WebDAV, FTP and NFS:
  `Connector::reads_whole`; Small files elsewhere once copies down this
  session proved the server fast: `fs::reach::note_read`, 10 MB/s over
  4 MiB or more, slow again under 5, by the mount (its point and
  device), in memory; a preview
  is not counted, as it reads what it shows, not the file);
  Never where no plugin knows the remote. Ask it before
  reading anything. A remote's thumbnails are made in its lane, one
  worker each (`thumbs.rs`); preview-ahead reads a remote's files only
  where its thumbnails are Always. A preview asked for reads anyway. A
  folder's preview reads the file standing for it (its README, its cover:
  previews.md) as a thumbnail is made, by the rule and the file's size
  (`preview::reads_unasked`): it was asked for the folder, not the file.
- **A server disconnected** (its mount let go of, by anyone) takes
  the folders shown there with it, said so, their directories let go of;
  connected again, they show again by themselves (ADR-149). A pane
  that showed one of its folders offers Connect, a server kept or typed
  in the address field alike (`Registry::reopens`, `remote.connect`'s
  `below`), a mount whose connection is lost too. The bridge's folders
  published (GVfs's, which no table lists) are told to the core as they
  change (`App::volumes_changed`): one published no more while the
  plugin is on is let go of. A remote's folder is held by nothing
  between reads (ADR-149, amended).
- **A server that stops under its mount** (sshfs keeps it, its
  `reconnect` failing at each call) is said lost as soon as a folder of
  it shown fails: the plugin is asked at once whether the mount answers
  (`App::ask_failed_remotes`, once in `REASKED` a mount, in its lane),
  as when the window comes back. The mount's root is listed, never
  stat-ed (the kernel may answer a stat from what it keeps), and an
  input/output error counts as `ENOTCONN` does (`cut_off`): Connect
  mounts it again. A pane still showing what it read says so above it,
  with Connect, as one that shows nothing does.
- **Listings** are read again when the window comes back
  (`App::refresh_remote`, at most once in `REFRESHED_WITHIN`) and on F5:
  a server does not say what changed on it. What this machine changes
  there is watched as anywhere. A listing is read again through
  `App::read_again`, never `OpenLocation::refresh` alone: a program that
  keeps what it listed (kio-fuse, 30 s) is told to forget it first
  (`Known::forget`), in the remote's lane.
- **How full a mount is** is asked in its lane (`ask_alive`): when its
  mount is listed, when the window comes back (`Known::looked_at`, with
  the listings' bound), and when a plan that names a path under it ends.
  Never on a timer, as this machine's disks are while a window has the
  keyboard: its server may not answer, and each asking is a request.
- **Walks** (searches, counts, the timeline's subtree) never enter a
  network mount below their root (`reach::is_point`, told before the
  point is stat-ed, which its server answers), nor answer what an index
  learned there (the points below the root, from `reach::all`): a
  search's hints and a names index's answer, the tags index's counts and tag
  locations leave out what a pane shown there taught them. Usage asks
  before measuring a remote. On a remote a walk never looks up the folder
  rules' markers or siblings (`walks::Below` without probing, ADR-125):
  each would ask the server once a folder; names, paths and patterns
  still apply, and a count reading a folder's names tells its markers
  among them.
- **Extended attributes** a FUSE remote refused (`xattr::refused`:
  sshfs, rclone, GVfs's bridge, which on an iPhone looks each file up
  first) are not asked of it again while it stays mounted
  (`reach::refuses_attributes`): the kernel answers so for every file of
  one FUSE connection. It is remembered by its point and the device of
  the FUSE mount, as the table lists them (`reach::MountKey`; a bridge's
  folder by the bridge's), and let go of once the table lists that mount
  no more, so a mount made again is asked again. Every read through `fs::xattr` answers as the
  first did, so a listing's tags or a lens of them cost no request a
  file. A kernel's share (NFS, SMB) is asked each time: its server may
  keep attributes in one folder and not another. Writes are tried each
  time, their refusal sending the notes beside the file; one that
  succeeds lets go of the refusal. With nothing remembered, a read asks
  nothing of the table (a count read without a lock).
- **Delete** on a FUSE remote (sshfs, rclone, GVfs) is permanent and asked
  (the trash command makes a `Delete` there); a kernel share keeps its own
  `.Trash-<uid>`. Nothing is ever copied from a remote into this
  machine's trash to be trashed. The question counts what is deleted;
  what the same command moves to the trash is said beside it. A run of
  deletions in one folder there goes together, as moves' originals do
  (`transfer::remove_ahead`, by `gio remove`, rsync or sftp, a lone
  folder too): through the mount, each name is a round trip under the
  folder's lock. 100 files of 16 KiB from a server 20 ms away: 0.62 s
  by rsync, 1.13 by sftp (2.29–2.33 through the mount); a folder of 100,
  0.48 and 1.37 (2.38–2.43).
- **Undo there** removes what a step made rather than putting it in a
  trash there is none of: a copy (`Uncopy`), an archive extracted or made
  (`archive_unmake`), only while it is as it was made (`op::made_stays`),
  Redo making it again; Replace deletes what is replaced for good, which
  the question about names taken says before anyone chooses it.
- **Identity** on a mount whose program makes inode numbers up (FUSE:
  sshfs, GVfs, rclone, a FUSE mount on this machine alike): sshfs
  numbers files in the order they are looked up, again once the kernel
  let go of one and from the start once remounted, often on the device
  number the last mount had. The inode number there is told apart by the
  mount's own number, mixed into it (`fs::stat::file`, `stat::on_mount`,
  `reach::mount_of`), and `FileId` keeps its 16 bytes, which every
  entry, order and selection carries (24 made a sorted listing's work
  12 to 25 % slower). Every stat names a file through `fs::stat::file` (a
  folder held open asks once for its entries and its listing's
  provisional numbers), so a listing, an operation and a field agree;
  whether a device's numbers are made up is `FileId::lasts`, asked of
  the table. The mount's number is the kernel's unique one (Linux 6.8),
  read with the table by a `statx` of the point that asks its program
  nothing (`AT_STATX_DONT_SYNC`); a point below another FUSE mount or a
  network's is not looked up, and keeps the table's number, which a
  later mount may take again.
- One name, one row: a listing removes every id a name it lists belonged
  to before (`path_provider::gone_after`), not only those its refresh
  noted when asked; a file the watcher added meanwhile, numbered anew by
  its FUSE program since (sshfs, once the kernel forgot it), would
  otherwise stay beside the new one. And a folder's workers (its listing,
  the watcher's changes, hydration: two at once in a remote's lane) send
  what they did to its names under the names' lock, as the names hold it
  then (`Shared::send_as_now`): sent after the lock, one worker's events
  reached the pane after another's that changed the names later, and a
  name kept two rows.
- What is kept beyond the mount (the cache: fields, positions, converted
  previews) never knows a file by a made-up identity: by its path
  (`FileId::kept_as`, where `FileId::lasts` says no), as thumbnails are;
  notes keep no snapshot of it, and merge as when none was kept.
- **References** there resolve at their path (`EntryRef::resolve`):
  another number tells neither a remount nor a replacement. They are
  never followed to another name by number.
- **Devices GVfs reads** (a phone over MTP or AFC, a camera over
  gPhoto2: `Recognised::device`) are near, whatever their address, and
  listed among the sidebar's devices; they keep a lane of their own. A
  camera moves nothing between its folders, and a phone over MTP may
  list a file it moved in the folder it left, where removing it removes
  the file (issue #37): copies onto either are written in place, never
  staged (ADR-083, operations.md).
- **A device has an address** (`mtp://`, `gphoto2://`, `afc://`,
  `Scheme::device`, ADR-096), GVfs's name for it, which GVfs alone opens
  and Eject lets go of. It is no server: its name (a serial) is never
  looked up on a network (`lan`), nothing of it is kept as a server's
  (passwords, mount options, login), and the user sees its volume's name
  (`Remotes::label_of`), never the address's.
- **An rclone remote is named, not addressed** (`rclone://name/`): its
  name is its configuration's, never looked up as a host (`lan`) to say
  whether it is near (`Remotes::automatic_cache` has it so): looked up,
  each name went to the network's resolvers and waited, one after
  another, before the servers were published.
- **What GVfs offers is listed before it is mounted** (ADR-096): its
  volume monitors on the session bus, asked and followed
  (`Connector::device_signals`, `devices`: one listener for every tool,
  on the program's one session connection, listening again on the next
  once the session's bus is started again (`bus::keep`), every tool
  listed again then; each tool listed again on a thread of its own, a
  burst asked once more after; what a tool asks to
  list them, on a connection of its own closed once answered, as zbus
  gives up on a call only by its connection's timeout: `remote::bus`),
  each device the same
  place mounted or not (`remote:<address>`). A device is mounted once
  opened, never because it was plugged in: mounted, it is held from
  every other program. When it does not open, the programs holding its
  node are named (`holders`), GVfs's own for that kind left out. Its
  signals are followed from the three monitors of devices alone, each
  signal naming its monitor first (`gvfs_devices::signals`, `arg0`): the
  disks' and online accounts' are not heard.
- **A phone KDE's kmtpd holds** (ADR-097) opens through it: the `kmtp`
  connector, tried before GVfs, answers only for a phone kmtpd holds
  (`Connector::opens`), asked only where `kiod6` owns its name and kmtpd
  is loaded (what `/modules` lists, which loads nothing), never loading
  it, except on KDE's desktop. Its helper (`skwir-kmtp-worker`) serves
  kmtpd's interface as a FUSE folder of Skwir's (`fuse.skwir-kmtp`): one
  call at a time, a file fetched whole into an unnamed file of the cache
  and sent whole at its close, a replaced file removed first, a move
  between folders refused (copies written in place, ADR-083), times and
  modes refused. Eject lets go of Skwir's mount alone: the phone stays
  KDE's. The phone keeps GVfs's address and place, its device found by
  Solid's `udi` in sysfs and udev (`Kmtp::of_udi`).
- **Staging** on a remote is swept only where this machine noted it
  (operations.md, "Staging"): a folder its copy could not remove as its
  server stopped answering goes once that remote answers again.
- **Copies** (ADR-078): a file of two ranges or more on a FUSE remote is
  read 8 ranges of 4 MiB at a time, written in order (`op::ranges`): the
  kernel reads FUSE ahead 128 KiB at a time, a round trip each. A run of
  copies to or from a remote goes in batches (operations.md, ADR-078).
  For an sshfs mount, by rsync: through the connection sshfs holds for
  one Skwir made (its ssh is the master of a control socket in the
  runtime folder, `ssh_mount::control_path`), the user's own ssh for one
  they made, on the port sshfs was given (`ssh_mount`), asking nothing
  (`BatchMode`) either way. rsync is taken for a mount and a use (up,
  down, a removal) once a dry run of the very command it will run there
  succeeds, with nothing to copy or remove, and for a copy once what it
  says as it goes is read (`rsync::first_taken`), asked once a mount and
  use: by the first rsync of this machine's that passes
  (`os_path::find_programs`, `PATH` first: a Mac's own, openrsync,
  refuses `--protect-args`, and Homebrew's after it is taken), never by
  what one calls itself. A check that could not ask (not answering in
  time, the connection of Skwir's mount gone) is asked again by the next
  batch. Where none passes (no rsync there, an SFTP-only account, an
  openrsync or Samba's 2.6.9 on the server, before 3.1 no
  `--delete-missing-args` for a removal), uploads go to eight `sftp`
  sessions (`sftp`), downloads to Skwir's own copy, sixteen files at
  once: sshfs serves
  ten requests at once (libfuse's default, which it offers no option to
  change), a file down through it two round trips, where an `sftp`
  session gets one file after another, four each. For a mount of the
  session's GVfs of SFTP, FTP, WebDAV, SMB, NFS, a phone's MTP or a
  camera's gPhoto2, by
  eight `gio copy` at once (`gio_copy`: `-i`, nothing on its input, so
  nothing is replaced), what a server refused at once copied again by
  one; of AFP and an iPhone's AFC the same up, within and removed, but
  down through its bridge, sixteen files at once, which was faster (AFP)
  or asked the device fewer requests (AFC: GVfs sends them one at a
  time, a USB round trip each on an iPhone; counted, not timed)
  (`gio_copy::Ways`).
  A file alone goes by `gio` where it was measured faster than the
  bridge, which reads 128 KiB at a time (down from NFS and AFP, both
  ways on MTP, down from AFC in fewer requests), and up to a camera,
  whose bridge sends a file after its `close` returned (a refusal there
  never told); by its step elsewhere. For a server of kio-fuse's of
  WebDAV, SMB or FTP, by eight `kioclient copy` at once (`kio_copy`:
  each its own KIO workers; addresses read from the mount's folders;
  never over anything without `--overwrite`), up, down and within one
  server, measured faster every way; over FTP a file alone too, kio-fuse
  writing no new file there (KIO's FTP worker reads back no empty one).
  kio-fuse is told to forget what it listed after each, the originals of
  moves removed by `kioclient remove`. Else
  through the mount, eight files at a time, sixteen down. Within one
  mount: by `sftp`'s `cp` on an sshfs mount's server (the copy-data
  extension, asked once), each file then given its time through the
  mount; by `gio copy` within a GVfs mount (its daemon copies); by
  rclone itself within one rclone mount Skwir made, where its backend
  copies on the server (`rclone_copy`: the mount's remote control on a
  socket of the runtime folder, `--rc-addr unix://…`, the user's alone; a
  file by `operations/copyfile`, a folder by `operations/mkdir` and
  per-file copies, then `vfs/refresh` so the mount shows them; whether it
  copies there asked once a mount, by `operations/fsinfo`). Recursive
  children, refresh and placement heed pause and cancellation. A
  synchronous RC connection belongs to the plan's cancellation: cancel
  shuts it down, interrupting a stalled response and the server's request
  context. Only acknowledged copies report bytes. A cancelled capability
  probe says nothing about backend support and remains retryable. A lone
  file within one remote goes in a batch where a transfer serves it,
  which its step would bring here and send back. A server a tool does
  not reach is remembered for its mount. A transfer says, where it can,
  how far it came with each name it was given (`Told::writing`, ADR-135):
  rsync from what it says (`rsync::Writing`: its order its names' bytes,
  a folder's line as it begins it, each file once whole, the bytes
  between counted to the name it is in); sftp in batch, `gio` and
  `kioclient` say nothing of each, and are followed by the files they
  have open (`Following`, `process::open_files`, from `runs::at_once_following`:
  how far into each file, under which name given, each found by a map,
  never a walk of the names; none on Windows); where the system will not
  say what a helper has open, or one runs a second with no file of what it
  copies open where it is looked at (KIO's workers, where Linux does not
  list a process's children), its names are told nothing of after all
  (`Told::untold`) and copy with the batch;
  rclone's copies within a server tell each name as each file is copied.
  rsync keeps a file it was
  writing when cut short in the staging folder (`--partial-dir`, an
  absolute path on the receiving side, else none), which its retry goes
  on from (ADR-080, 7). Skwir's own batch and sftp's go on from the file
  they were writing (`Transfer::goes_on`, `Aside::goes_on`, sftp's
  `reput`): its source noted as the batch laid it out (`Layout::made`),
  still so, and its last part read back as the source's; a transfer that
  makes each file anew finds none there. sshfs keeps what it read of a
  file cut short (its length, read back and cut through the mount) after
  `reput` appended beside it, and carries it to the name its folder is
  placed at: sftp gives each such file its time through the mount after,
  which makes sshfs let go (`give_times`); read before, a later copy of
  it noted its source at the length cut short.
- A plan a server stopped goes on by itself once that server answers
  again (ADR-080, 9; operations.md): its mount asked in its lane, one
  question at a time (`fs::reach::answers`), never read from the error.
  A connector offers transfers for its mounts (`Connector::transfers`).
  A copy made with its source's mode is not given it again.
- The originals of moves from GVfs are removed together by `gio remove`
  at the plan's end (operations.md); from sshfs, by rsync where it is
  taken for removals (above), else sftp sessions
  (`ssh_mount::remove_beside`). sshfs
  keeps what it read of the server 20 s (`dcache_timeout`), and lets go
  of a path only when something is made, removed or renamed there
  through the mount, of all below a name renamed, or when the server
  refuses to open it: so each file a tool removed is opened through the
  mount after, a folder is renamed through the mount into a folder of
  Skwir's in its own before the tool removes it there, and that folder
  goes last, through the mount. sftp removes only where the mount shows
  links as links (not `follow_symlinks`): it reads the tree through the
  mount. A removal through the mount waits for the server under the
  kernel's lock of its folder, one name at a time; an open does not.
- What a tool writes or removes beside a mount, no watch sees: the
  window reads again the folders its panes show there at the plan's end
  (operations.md). sshfs, which keeps a folder's names 20 s, reads such
  a folder from the server again once a folder of Skwir's is made and
  removed in it (`ssh_mount::shown_again`), at the plan's end just
  before the window reads it (`Transfer::show`): a pane that read the
  folder while a tool wrote there could have had sshfs keep what it
  held then, for 20 s (a `remote-check` run under load once waited for
  the copies in vain).

## Addresses

- `sftp:`, `smb:`, `dav:`, `davs:`, `ftp:`, `ftps:`, `nfs:`, `afp:`,
  `rclone:` and `s3:` locations are addresses (`remote::address::Address`): opening
  one connects it on a thread of its own and sends
  `ListingEvent::Redirect` with the mounted folder, which replaces the
  address in the pane's history, only while the pane still shows the
  address (`workspace::Redirect::from`). Never a password in an address.
- Connections to one address's top take turns (`Remotes::reach`): the
  second finds the first's mount. A mount at the point Skwir would make
  is let go of only when it answers "not connected"; a live one is never
  unmounted under what uses it.
- An address's top is what one mount of it holds (`Address::top`): the
  server for SFTP, FTP and rclone's remotes, a bucket for S3, a share
  for SMB, a volume for AFP. An NFS export may be of several parts
  (`/srv/photos`), and a WebDAV share is where its server serves it
  (`/remote.php/dav/files/me`, the server's root often no share): only
  the server says, so such an address keeps its whole path, a folder,
  and the connector says the export or share from what it mounted
  (`Connected::address`: GVfs's mount spec, whose WebDAV prefix is the
  collection the server serves the path in). An address's path holds no
  `.` or `..` (`Address::parse`), and what it names below a mount is
  joined to its point name by name, never above it.
- An SFTP address written with no path (`sftp://me@host`) means the
  folder the server starts a login in, the user's home, as FileZilla
  and ssh take it (`Address::login`); `sftp://me@host/` the server's
  top. Its mount is the server's top all the same, and once connected
  the server is asked where a login starts (`Connector::login_folder`:
  sftp's `pwd`, over the connection of Skwir's sshfs mount, else the
  user's own ssh asking nothing; GVfs's daemon, which kept it mounting,
  says it as the mount's default location, so a login by password is
  answered without a second), opened where the mount shows it as a
  folder, else the top. The answer is kept for that mount (its point,
  device and server, `Logins`) until it is let go of: through rclone the
  question is a login of its own. An SFTP server Skwir's own list kept
  at its top before (the form wrote `sftp://host/` for no folder, which
  its help called the home) is kept with no path once, as it was meant
  (`servers::upgrade_own`, each entry marked as written knowing it);
  KDE's network folders, rclone's remotes, tabs and bookmarks say what
  they say. A server of Skwir's list keeps its place's key (where the
  user moved, hid or renamed it in the sidebar) when its address
  changes, by that upgrade or an edit: the address it was kept at
  before (`Server::place_key`). Every connector mounts an SFTP server from its
  top: rclone is given `:sftp:/`, as a path without `/` is from the
  login folder there.
- A remote folder is named by its address where the user reads or keeps
  it: its Network place roots its trail; a path said to the user is
  written as its address (`remotes::address_below`, the deletion's
  question); tabs keep it as its address (`App::address_of`), so a later
  start connects again; the folder remembered for the next start is
  never a remote's.
- A remote folder bookmarked is kept by its address in the desktop's
  shared bookmarks (`BookmarkEdit::AddAddress`, `uri::address_uri`), as
  other file managers keep theirs, never by its mount's path. It is one
  of the bookmarks: renamed and moved among the folders' by the same
  commands (`places.rename_bookmark`, `places.move_bookmark`), named by
  `Marked::Address`, in the file's order.
- An `s3://bucket/path` address (`s3://profile@bucket/` for an AWS
  profile) opens through the user's own AWS configuration (credentials,
  region and endpoint, as the AWS tools read them), by an rclone remote
  made of the address's parts (`env_auth`): nothing is kept of it, in
  rclone's configuration or Skwir's (ADR-086). Tested against `rclone
  serve s3` with AWS files of the test's own.
- An agent's call connects only once the user allowed it.
- The address field completes the server being typed (`sftp://me@ho`)
  with those known: mounted, the tools', the remote bookmarks, and for
  SFTP the `Host` entries of the user's ssh configuration. A folder after
  the server is not completed: the server would be asked.

## Servers nearby (ADR-084)

- The Nearby place (`nearby:`, `remote::nearby`) lists the servers
  announced on the local network while a pane shows it, and browses
  nothing otherwise: let go of, Avahi's browsers are freed and its
  connection closed, the wsdd Skwir started stopped. Through Avahi's
  browsers on the system bus and wsdd (its daemon's `/run/wsdd.socket`,
  else `wsdd --no-host --discovery` on a socket of the runtime folder);
  never a discovery protocol of Skwir's own. The wsdd Skwir starts ends
  with Skwir, whatever ends it: the system kills it once the browser's
  thread that started it ends (`process::ends_with_starter`, Linux's
  parent-death signal, which comes when that thread ends, not the
  process: that thread waits on it and stops it before ending). What a
  Skwir gone left (the socket of a wsdd killed so, a wsdd still listening
  as one before that left it, killed: told to end, wsdd takes seconds to
  say goodbye) is swept as the next starts one (`nearby::sweep_left`,
  only once the system says its Skwir ended). Avahi's signals are read on
  a thread of their own into a queue of no bound, each resolved on
  another: zbus reads nothing while a match's queue (64) is full, so the
  browsers' first burst held every answer behind it (a test announces
  more than 64). Each server is a place
  (`EntryId::place`) leading to its address, one row however often it is
  seen, carrying the name it announced (`nearby::ANNOUNCED`). One
  selected, where no server holds its address, its context menu adds it
  (`remote.nearby_menu`: Add as Server…, `remote.add_server` given its
  kind and its form's parts, its name the announced one), as Add Server
  would with or without rclone.
- Tested on a network of the test's own (`tools/test/nearby.sh`): user,
  network, mount and pid namespaces, a veth pair to a namespace standing
  for a PC, a system bus of its own with Avahi on it (its user mapped to
  root through a passwd of the namespace's), wsdd announcing the PC with
  a UUID of its own. Two wsdd on one interface never hear each other.
  Never the user's Avahi, bus or network.

## Servers' configurations (ADR-086)

- The tools' own configurations are the store: a remote added in Skwir
  is rclone's, in rclone's configuration, which Skwir changes only
  through rclone's remote control (`rclone_config::Session`, a `rclone
  rcd` on a socket of the runtime folder, its own for the form's
  while), never by writing the file. Skwir keeps no list or secret of
  it. A session a Skwir gone left serving is stopped by the next one
  (`config-<pid>-<n>.sock`).
- A start runs no rclone for a configuration unchanged (`rclone::Recalled`,
  ADR-086, amended): what `listremotes --long` last printed is in the
  cache with the stamps of the file and the program, good only while
  both hold, deleted when they do not, passed over by F5. Never of an
  encrypted configuration, nor where the environment names remotes.
- A secret goes to rclone in a request's body, a password command's
  answer or its environment, never a command line. It reaches the plugin
  only from the window's form (`App::fill`): a command's arguments never
  carry one, nor an advanced option, some of which have rclone run a
  program (`rclone_forms::Prefill::refusal`), a form never shows one
  kept (`Kind::Secret { kept }`), and one typed again is the only one
  written; one typed in a form refused is kept for that form asked again,
  in memory, shown as kept.
- Forms are made from what rclone describes (`config/providers`), never
  from a list of kinds in Skwir; what a form leaves at rclone's default
  is not written. rclone's own questions are asked as it puts them; the
  plugin answers only that the browser is here and whether to sign in
  again (`config_is_local`, `config_refresh_token`).
- A remote of rclone's is named as rclone names one
  (`address::rclone_name`: letters and digits of any alphabet, `_ - . +
  @` and spaces, starting with neither `-` nor a space, ending with no
  space; `config create`'s own rule), Skwir's Add Server's too. Its
  address holds the name escaped (`rclone://my%20drive/`,
  `Address::rclone`), reading back to it: an `@` there is the name's, an
  rclone remote having no user. Built from a name, never from text with
  the name in it.
- rclone's remote control is reached through `rc::At`: a socket of the
  runtime folder on Unix (no login: no other user reaches it), the
  loopback on Windows behind a login made for each session or mount,
  given to rclone in its environment alone, never on its command line or
  in a log (`At`'s `Debug` says the port alone); a logon task's rclone,
  given no environment, reads the login's SHA-1 from an htpasswd file
  kept with it (`rc::Login::htpasswd`). The port is rclone's own choice
  (`--rc-addr 127.0.0.1:0`), asked only where its own log or standard
  error says it serves (`rc::served_port`, at its NOTICE level): a port
  chosen beforehand and let go of may be another program's by then, which
  would be given the login and every call, a configuration's passwords
  and tokens among them. On Windows rclone mounts
  through WinFsp in a folder of Skwir's (`winfsp`), its login kept beside
  it while it lives, and lets go when asked to quit.
- Key login (`keys`, `keys_form`, ADR-086): the keys offered are the
  agent's, then ssh's default ones it does not hold, then a new one made
  in the user's `~/.ssh` (never over one there), its passphrase given to
  ssh-keygen through the askpass, never its command line. Only public
  halves leave the machine, over one login (a control master), through
  the server's shell or, where it runs none, sftp. Windows' ssh makes no
  master: there each ssh and sftp logs in alone, the server's password
  the first login was let in with given to the sftp sessions after
  (`Typed`, never asked again), and whether ssh logged in is read from
  how it ended (`ran`: its command's status, 255 its own failure, an
  exec request refused counting as in). Tested on Linux too, each login
  alone (`Ssh::alone`), against rclone's server. Tested against an
  OpenSSH server run as the user (its home and commands the test's, by a
  `ForceCommand`) and rclone's SFTP server (a password, no shell), with
  an ssh agent and keys of the test's own: never the user's agent,
  `~/.ssh`, configuration or known hosts.
- Connect at login (`login`, ADR-087): the service manager's entry runs
  Skwir's own mount command at Skwir's own point; what needs an answer at
  login is refused. Turned off while it carries a mount, its file is gone
  and its manager forgets the unit's own commands (systemd reloads it as
  not found: no clean-up once it ends, no restart): the mount is then as
  one Skwir made, Eject letting go of it and its point, the next mount
  there of what it leaves otherwise (`mounter::point_for`, rclone's
  socket). Nothing relies on a unit's commands once it is turned off.
  A unit counts rclone's exit on its manager's SIGTERM (143, its stop
  refused while the mount is busy) as a stop (`SuccessExitStatus`),
  sshfs's (1, as a lost connection) as a failure, which restarts it.
  On Windows rclone's logon task serves its remote control on a port it
  chooses, read back from its log, behind a login made with the task and
  kept beside the mounts while the task is (`winfsp::keep_at_login`,
  rclone checking its SHA-1 in an htpasswd file); Eject forgets it once
  no task is there.
  Tests read units with `systemd-analyze verify` in
  their own folders, run a unit's command as it would be run, and install
  through a stand-in `systemctl` given a runtime folder of its own: never
  the user's manager, and never a manager of the test's own started from
  a session's cgroup (systemd moves that cgroup's processes into its
  `init.scope`). The one check under the user's own manager is theirs to
  run (`tools/test/login-user-systemd.sh`: a test ignored by default,
  `connect_at_login_under_the_user_s_own_systemd`, that does nothing
  unless the script names the manager's unit and runtime folders); no
  recipe and no agent runs it.
- Mount options (read only, rclone's file cache and bandwidth, sshfs's
  compression) are the plugin's data by the server's address
  (`remote.options`, `options::MountOptions`), never a tool's
  configuration, given when it next connects (`Connector::connect_with`),
  after Skwir's own arguments so they win, its entry at login too, which
  is written again when they change (`login::Manager::renew`: nothing
  started or stopped). GVfs and KIO take none.
- One Add Server for every kind: a server added by its address (SFTP,
  SMB, WebDAV, FTP, NFS, AFP: `servers_form`) is kept under the name
  given (`servers`, ADR-086 amended), then opened; its password is asked
  by that first connection (with the window's Remember, ADR-082), never
  by the form. Without rclone, Add Server offers these alone.
- **The Network section is servers; Bookmarks are the user's.** A server
  added by its address is kept in Skwir's list (`remote.kept_servers`)
  or KDE's network folders (`$XDG_DATA_HOME/remoteview/*.desktop`,
  written as KDE writes them, through `file::rewrite`, and read back
  through KIO's own `remote:/` in `remote-check`:
  `kde_reads_the_network_folders_skwir_writes`), as
  `remote.servers_kept_in` says, and never as a bookmark. KDE's folders
  are Linux's (`servers::KDE_FOLDERS`): on a Mac and Windows, Skwir's
  list alone, the choice not offered, `remoteview` never read. Both are read
  whatever is chosen and whatever connector is installed, and each is
  edited and removed where it is kept. Dolphin's remote places and
  fstab's entries stand there too, changed by their programs (`Kept`).
  A remote folder bookmarked stays a bookmark until Keep as Server
  (its place's menu, a `place` menu source) makes it a server and takes
  its bookmark out.
- **A server kept with a folder is one place, mounted or not**, as a
  device is: a server whose address names a folder below a mount's top
  (`sftp://nas/srv/photos` in the mount of `sftp://me@nas/`) keeps its
  name, its key (`remote:<address>`: what the user renamed, moved or
  hid it as), its group and its own items as it is mounted, and opens
  its own folder, in the mount once mounted (`as_mounted`), never the
  mount's top. Two such servers of one mount are two places, each with
  the mount's Eject, which lets go of both. A mount gives way to them
  only where they are all that names it (`holds`); a server at a
  mount's top (an fstab entry, a Dolphin place of the host, one of
  rclone's remotes) is drawn as the mount's own place, under the
  mount's key and name, as before, its Edit and Remove on that place
  alone; a mount no server names (an address typed, another program's)
  is a place of its own, at its top. A device's mount (a phone, a
  camera) stays the device's place, in Devices under its own name: a
  server kept with a folder of it is drawn beside it, among the
  servers. Where no place opens a mount's top, the trail and the tab
  name it by its remote (`Known::label`: `sidebar::roots`,
  `App::location_title`), never by the folder Skwir mounted it in; its
  mount point is a root of the trail whatever its place (hidden, put
  away, lost). Below a mount kio-fuse holds, which mounts a server's
  folders as each is asked for, the place opens by its address until
  kio-fuse answered where the folder is (`State::answered`, kept while
  that mount is there), then that folder, which the trail and the tab
  name by the place.
- **What the Network section shows is followed, whoever changes it**
  (ADR-086, amended 2026-11-15), as Dolphin's sidebar follows its own:
  its mounts by the table (`reach::follow`), its servers by the files
  they are read from. A reader of servers says where it read
  (`connector::Named`: rclone's configuration where rclone placed it,
  Dolphin's `user-places.xbel`, fstab; `servers::sources`: KDE's network
  folders), and the plugin watches the way there (`sources`: a file's
  folder, or the nearest folder above that is there while it is not,
  and each link on the way in its own folder, as writers replace a file
  and a link re-pointed names another, NixOS's `/etc/static` at a
  switch; a folder on a volume mounted read-only is not watched, nothing
  there being replaced: the Nix store; it is kept with its device, and
  a change of the table that finds one on another device, its volume
  mounted again in its place, as NixOS mounts `/etc` anew as an overlay
  at a switch, reads the servers again: `sources::remounted`). The way is walked where the
  servers were read, and watched once the plugin's lock is let go of
  (watching resolves a path), the newest read's alone; each folder is
  watched anew at each read: one removed and made again is another.
  What is on a remote (asked of the table in memory, `reach::of`) is
  neither walked nor watched: a server that stopped answering would
  hold the walk, and a watch there hears nothing other machines change;
  it is read again as a window comes to the front (`Sources::misses`).
  Once a change settles (400 ms, at most 2 s while changes go on) the
  servers are read again, which
  follows what they then name. What the system told is shown only where the section
  changed (`Asked::Told`), and asks no server: a container's mounts cost
  a read in memory, an unchanged rclone configuration no run of rclone.
  A mount come since is asked whether it answers and how full it is only
  while someone looks (`App::looked_at`), else as a window next comes to
  the front, however soon (`ask_owed`; every mount is asked then too,
  once in `remotes::REFRESHED_WITHIN`: `Known::looked_at`): asked at
  once, it was busy for the program that
  made it, letting go of it again (a connection refused, tried again).
  No bridge (GVfs's, kio-fuse's) is listed for it: a change of the table
  never changes what a bridge holds, kept as last listed
  (`Bridges::Kept`), a bridge new to the table listed. Its program waits
  while all it has waits on a server that stopped (Samba stopped under
  GVfs), and what lists it waits too: GVfs's signals, a refresh asked
  and the window coming back list them, each on a thread of its own,
  never on the workers every folder shares.
- **What names no server is never looked up** (`Address::server_name`):
  a device, a remote of rclone's configuration, an S3 bucket. A bucket's
  name sent to the resolvers waited on each (LLMNR and mDNS for a single
  label) and held a worker of the system's name service (nscd)
  meanwhile: every process following the mounts asking at once, a
  user's name took ten seconds to look up anywhere on the machine, and
  programs starting (rclone, ssh) waited with it.
- **A whole refresh is never lost to a later read** (`whole_owed`): the
  newest read stores, and one the system told that began after a
  refresh asked shows all and asks the mounts known as that refresh
  would have (an rclone mount's features among them), its own read
  dropped as older; nor is what it listed of the bridges: each listing
  is kept with when it began, a slower one begun before never in its
  place, and a read dropped as older that listed a bridge later than
  what is shown reads the mounts again from it (`State::shown_bridges`).
  What no watch tells (a folder
  kio-fuse holds more of, a share another program connected) is read
  again as a window comes to the front (`Plugin::on_looked_at`): one
  such read at a time, never another started behind one a bridge's
  program holds, and once in `remotes::REFRESHED_WITHIN` (a window gone
  back and forth, several windows in turn); the servers with it only
  where a source could not be watched (`Sources::misses`), and unless a
  read of them is under way. Which remotes connect at login is asked of
  their manager (on Windows, `schtasks` run) only once what is listed
  names others, or a refresh is asked. A refresh asked counts in
  `Remotes::refreshes`; what the system told does not.
- **KDE is told what Skwir changes in its network folders** as KDE's
  own Add Network Folder (`knetattach`) tells it: `org.kde.KDirNotify`'s
  `FilesAdded` of `remote:/` on the session bus, after an entry written,
  changed or removed (`servers::tell_kde_on`, on a thread of its own,
  never waited for). KIO's watcher of the folder (`remotedirnotify`) says
  the same for any change, but runs in `kded6`, which runs in Plasma
  alone: elsewhere an open Dolphin showing Network lists it again only
  on that signal.
- Settings' list of servers (`remote.servers`) is every server the
  Network section knows, as `remote.server_records` answers from memory:
  each line says where it is kept, and does what its menu does
  (`actions`); Edit and Remove are left out where another program
  changes it (`fixed`). A remote of rclone's mounted is let go of before
  it is removed, and kept while it stays mounted. Removing a server takes
  its mount options and its entry at login along, where no other server
  kept shares its top, and
  the password Skwir keeps for it in the keyring, where no other server
  needs it (the same server, as the same user: the servers kept by
  address read as they are then, never the state a refresh has yet to
  bring), its confirmation saying so. A line forgets that password as
  its menu does (Forget Password). Settings is told when one is kept or
  forgotten (`Remotes::note_remembered`).
- A remote of rclone's Skwir began to set up is noted
  (`rclone_forms::UNFINISHED`) before rclone is asked to make it, saved at
  once, and forgotten once its setup ends: done, cancelled (the remote
  removed), or removed later. One still noted is half made (Skwir ended
  in the middle of its questions): its line in Settings and its place say
  so (`NOT_FINISHED`, the place drawn as not ready), its line and menu
  offer Finish Setting Up… (Edit, rclone's questions again) and Remove;
  Skwir never removes it unasked.
- The configuration's password: the keyring's (`rclone:configuration`)
  where the user kept it, else asked of the window (`ConfigAsk`, through
  rclone's `--password-command`, Skwir's path one word in CSV's quotes,
  as rclone splits it); never asked for a listing nobody asked for. It is
  not encrypted while a remote of it connects at login, which nobody
  would be there to open it for.
- Tested with configurations of the tests' own: nextest gives every test
  `RCLONE_CONFIG`, `SSH_AUTH_SOCK` and AWS's files of the tests' own
  (`tools/test/isolate-xdg.sh`), and a test names its own configuration
  (`Rclone { config }`). A sign-in is tried with a browser of the test's
  own first on the `PATH` (it notes the page, opens nothing): never a real
  provider, never the user's browser.

## Connectors

- One trait (`remote::connector::Connector`): connect an address's top
  to a mount, recognise mounts of its tool, disconnect, list the servers
  its configuration names. The order tried is `remote.connectors`; a
  mount already there is used first. A connector that fails without
  asking anything (GVfs finding no NFS export holding the path, fstab
  naming none) leaves the address to the next one installed; one that
  asked the user speaks for the attempt, which no other asks again.
  Failures are said together, each by its tool. Adding a protocol is a
  scheme a connector maps, or a connector.
- What a tool says it made is waited for, never looked for once
  (`connector::appears`, ten seconds at most, looked for every 50 ms,
  until cancelled): a daemon answers before the kernel lists its mount
  (sshfs, rclone), kio-fuse just started lists its bridge a moment
  after it answers, and GVfs's bridge lists a mount only once its own
  loop hears of it (gvfsd-fuse's `mount_added`), after `gio mount`
  returned, the later the busier the machine or the slower the device
  (a watch over MTP said "its folder is not there", 2026-11-26), and
  `mount` of an fstab entry may end with nothing mounted (an NFS entry
  with `bg` goes on trying in the background: said so, never its empty
  folder shown as the server's). No watch tells a folder a FUSE daemon
  adds. Cancelled meanwhile, each says so as one (`connector::cancelled`).
- GVfs is the session's: its bridge is `$XDG_RUNTIME_DIR/gvfs` alone
  (`Gvfs::bridge`), never another the mount table lists (another
  user's, or the user's own while a window runs with a runtime folder of
  its own); a mount of another bridge is neither recognised nor
  connected through. It is there where its daemon runs or the session
  bus would start it (`org.gtk.vfs.Daemon`): `gio mount` starts it, which
  mounts the bridge, waited for as above. A daemon that has run as long
  as a connection waits for its bridge (`connector::APPEARS_WITHIN`)
  without one (gvfs-fuse not installed, `GVFS_DISABLE_FUSE`, no
  `/dev/fuse`) makes GVfs unusable (`Gvfs::unavailable`): the next tool
  is tried, and nothing is asked. A mount made again at once
  under the name of one just let go of (a server ejected and connected
  to again) answers an I/O error for what was reached in the one gone,
  up to about a second and a half, while a stat may still be answered
  from what the system kept: `Gvfs::connect` hands back its mount once
  the folder asked answers the bridge itself (`fs::stat::answers`, three
  seconds at most). A test that mounts through GVfs mounts a share of
  its own, never one another test mounts and lets go of.
- The system's own shares, off Linux (`system_shares`, first in the
  order there; `skwir_platform::shares`): Windows' SMB and WebDAV by
  their UNC path (`\\server\share`, `\\server@SSL@port\DavWWWRoot`),
  connected for the session with no drive letter; macOS's SMB, AFP, NFS
  and WebDAV mounted by NetFS under `/Volumes`. A password is asked once
  the server refused the login without one (Windows' saved
  credentials, the Keychain, a guest), given in the call alone.
  Compiled only.
- KIO is the session's kio-fuse (ADR-081), asked over the session bus
  (`Kio`, `mountUrl`), there where the bus has it or would start it; its
  mount is a `kio-fuse-…` folder of the session's runtime folder alone.
  Each server is a folder two below it (`webdav/nas:8080`), a remote of
  its own (`reach`'s bridges: GVfs's one deep, kio-fuse's two), its
  address read back from the two folders' names; what it holds of no
  remote (an archive KIO reads) is not shown. It mounts what it is asked:
  an address on a server it holds is asked for again
  (`Connector::mounts_each_path`). It lets go of no server: no Eject.
- Letting go of a mount (Eject) is refused while an action of Skwir's
  is under way there (`Executor::under_way_in`, by its footprint; one
  cancelled is not), naming it, before anything is left and again just
  before the unmount; `force` (an agent's, a script's) cuts it too. It
  first lets go of the folders shown there, which stay, saying so once
  it is let go of (`App::release`, ADR-149 amended), then waits, ten
  seconds at most, until their listings let go of them (closed a moment
  later on a worker, `fs::wait_let_go`) and the remote's lane runs
  nothing: until then the system refuses the unmount as busy. It stops
  waiting once that lane has run a job for `reach::NOT_ANSWERING`: a
  read waiting for a server that does not answer waits for the server,
  not for time. GVfs refuses too while its backend is at work (a read
  through its bridge, a folder just listed through it, closed after the
  bridge's release returned): `Gvfs::disconnect` asks again while the
  mount is still there, five seconds at most (`BUSY_PATIENCE`). It
  refuses only while a read of its runs (a file merely open there holds
  nothing): between two, it lets go, and what another program was
  reading there is cut.
- The system refuses to unmount a folder watched as one used (GVfs's
  trash puts a watch on the top of every mount, inotify). Refused as
  busy, `mounter::unmount` asks what other programs use the mount
  (`process::using`: a file open or mapped there, a working folder in
  it; never a watch, never a look under it; never Skwir itself, whose
  actions were asked and whose reads left there were given up on):
  none, it is let go of lazily, which ends the watches; some, Eject
  names them ("“vim” is using it"). Where the system does not say, it
  says another program uses it: Linux's `/proc` says, macOS's `lsof`
  (compiled only); Skwir mounts nothing on Windows yet. A mount fstab
  lets the user mount is let go of so too (`umount -l` where nothing
  uses it).
- A FUSE mount let go of whatever holds it (`mounter::force_unmount`)
  has its connection cut first on Linux (`/sys/fs/fuse/connections/<n>/
  abort`, the user's own for a mount of theirs; the kernel's number for
  the device, `Mounted::kernel_device`), while that number still names
  it, and only a mount at the point itself, never the bridge a folder is
  in (GVfs's holds every mount of the session): a call waiting for a
  server that does not answer then fails at once, rather than hold a
  worker and the lane (keyed by the point, which the next mount there
  takes again). macOS's `umount -f` cuts it itself. Where
  fusectl is not mounted, what waits keeps waiting for its server. The
  rclone of a mount Skwir made is then asked to quit
  (`rclone::quit`, `core/quit`, as on Windows), and waited for a moment:
  cut, it would wait for its call to the server first, minutes on end,
  and, ending, unmount its point and remove its socket's path, a mount
  made there again meanwhile losing both.
- A mount gone by the time the system is asked to let go of it was let
  go of, as asked: its program let go of it (rclone does within
  milliseconds once its connection is cut, often before Skwir's lazy
  unmount runs), or the user did. The system's refusal then ("not found
  in /etc/mtab") is no error: `mounter::unmount` and `force_unmount`
  read the mount table again before saying one (`mounter::mounted`).
- Whether each mount's program still answers is asked in its lane, one
  question at a time a mount: none is queued behind one a server gone
  holds for good. A refresh publishes what is mounted at once, read from
  memory, and the servers the tools know after (`rclone listremotes`, a
  name to resolve): the mounts never wait on them. A device said, or a
  mount GVfs made or let go of, reads the mounts again, never the servers
  (`Remotes::refresh_mounts`); the servers are read at start, on
  `remote.refresh`, and after connecting or disconnecting. rclone is
  asked its servers again only once its configuration file changed, or
  on `remote.refresh` (`rclone::forget_listed`); a listing that fails
  keeps those last listed, and is asked again at the next refresh. A
  tool asked its servers is waited for as long as it takes, never cut
  off by a time: on a machine under load its answer would be lost until
  the next refresh (rclone's listing, cut at ten seconds, left a server
  just added unlisted). The next read of the servers cancels it
  (`State::servers_reading`), so one that never answers is let go of
  there.
- What is mounted is kept in the plugin's state, the newest read, and
  every publish shows the state as it then is, one at a time: a publish
  never brings back an older list (a slow refresh's, a liveness
  answer's), which took a new mount's `Known` away. A connection made
  publishes before its folder is shown (`Remotes::publish_mounted`), so
  F5 there finds what its program is told (`Known::forget`). Nothing is
  published once the plugin is disabled.
- A mount Skwir makes is under `remote/` in skwir's runtime folder
  (`folders::runtime`: `$XDG_RUNTIME_DIR/skwir`, or the user's own in the
  temporary folder where the session has none, as on macOS; on Windows,
  Skwir's local application data: never the cache, which a start sweeps),
  made with `folders::private` as all there is, rclone's remote
  control's sockets beside it (`rc`), named by `connector::point_name` so
  its address reads back from it: nothing else
  is kept. It outlives Skwir, as GVfs's do. A path compared with the
  mount table's points is named as the table names it
  (`fs::reach::as_listed`: its links resolved, the point's own too,
  nothing read through a mount or on a remote): the runtime folders,
  read once (`folders::runtime`; `folders::session_runtime`, where GVfs
  and kio-fuse mount their bridges), and fstab's points, read with its
  entries on a worker, never under the plugin's lock. macOS's `$TMPDIR`,
  `/var/folders/…`, is `/private/var/folders/…` there, and a point named
  otherwise is never found where it was made.
- A mount Skwir made is its connector's by Skwir's own record
  (`mounter::ours`: its point's folder and name), whatever type the
  system gives it. One the user made is told by what the system says of
  it: Linux names a FUSE mount by its program (`fuse.sshfs`); a Mac names
  none (macFUSE calls every mount `macfuse`, FUSE-T's are NFS), so there
  an sshfs the user started is told by its command line, an sshfs given
  what the table says was mounted and the mount's point
  (`ssh_mount::started_by_user`, `ps`). A mount not told so is left to
  its own way, its copies through it: never taken for another program's,
  whose server a tool would then reach. Compiled only: no Mac here, and
  GitHub's runner has no macFUSE.
- A tool that daemonizes is run until it has mounted
  (`process::run_leaving`): cancelled, it and what it started are stopped;
  mounted, nothing it left running is touched.
- A copy onto a remote is done when the server has it (ADR-102), whatever
  the mount's cache: a copy is done once its close said so
  (operations.md): a FUSE program sends there what it held and tells there
  what its server refused; and a mount that sends a file only after it is
  closed (rclone's `writes` and `full`: `Transfer::sends_later`, asked of
  its remote control once a mount) is written out as a removable drive is:
  before the plan ends, and before a move removes its originals, it is
  asked to send what the plan wrote there (`vfs/queue-set-expiry`), waited
  for by rclone's record of each written file in its cache (`vfs/stats`'
  `pathMeta`, dirty until sent: `uploads::send_written`), queued or not
  yet (rclone queues one at its release, after `close`): one not queued
  within 60 s fails the write-out. A file is found in rclone's queue by
  its name there, Go's JSON of its bytes: each byte that is not UTF-8 one
  U+FFFD, so names differing only there are one name
  (`uploads::queued_as`); one that cannot be told so (on Windows, a name
  that is not Unicode) is judged by its record alone. The plan's progress
  says how many files the server still takes, and their bytes (each
  file's size on the mount less what rclone's `core/stats` says it sent
  of those under way, never a reason to fail the write-out): the speed
  and time left of the sending (ADR-113). An upload tried three times
  fails the write-out: the file stays in rclone's cache, which goes on
  trying, and a move's original stays. Disconnect sends what waits first
  (a refusal keeps it connected); a forced one, or one of a server that
  stopped answering, says what stays in the cache, which the next mount
  with that cache sends. What other programs left waiting is said on the
  mount's place, asked when the window comes back (`Known::looked_at`) and
  every 2 s while some waits, never otherwise; a count that changed
  publishes the place again, and nothing else is read. A mount's remote
  control is reached where it answers on each system
  (`uploads::control_of`: Unix's socket, Windows' loopback behind its
  login), every call about uploads given up after 5 s.
- **rclone's cache** is the one the user chose for the server, else
  Automatic's (`options::automatic`, `Remotes::automatic_cache`, resolved
  when connecting and for the entry at login, never stored): `full` (what
  is read is read again from this disk), but `minimal` for a remote that
  encrypts or wraps others (its kind, `rclone_forms::wraps_others`:
  `full` keeps its files on this disk as read) and on the local network
  (`lan`). A cache chosen is kept, `minimal` included. rclone's own cache
  folder holds what it keeps, never Skwir's, which must stay deletable
  without loss: an hour unread, a gigabyte, never the disk's last two
  (`--vfs-cache-max-age`, `--vfs-cache-max-size`,
  `--vfs-cache-min-free-space`).
- A question refused ends that attempt (`mounter::attempt`): ssh counts
  a refused password as a wrong one and asks again otherwise. What its
  asker stopped waiting for leaves the window (`App::withdraw`,
  `withdraw_secret` wake it).
- **Credentials**: never stored by Skwir but in the desktop's keyring,
  never logged or put on a command line. A server's password the user
  asked to remember (the prompt's Remember, ADR-082) is kept there once
  the connection served (`passwords::Keyed`), keyed by the server
  (`passwords::key`), and the plugin's data notes which servers have one
  (`remote.remembered`), never the password; Forget Password removes it.
  Each keyring call is made on a thread of its own, the connection
  waiting for its answer or its Cancel (`Keyed::heard`): a keyring that
  asks to be unlocked waits for its own prompt, which the user may leave
  open. Tested against GNOME Keyring unlocked and locked
  (`tools/test/private-keyring.sh`, `locked-keyring.sh`: its prompt,
  GCR's, answered by xdotool on a display of its own), KeePassXC
  (`keepassxc-keyring.sh`: a database made from KeePass XML exposing its
  root group) and Wine's Credential Manager (`just test-windows`).
  A connection's password question is answered from the keyring first:
  Skwir's own, then one GVfs kept (libsecret's network schema, read
  only, never changed), the window asked once one is refused. A server's
  password is `Ask::password`: GVfs's question for one, ssh's prompts
  that name the login (`me@host's password:`); a key's passphrase, a
  code, rclone's configuration's are `Ask::secret`, asked each time.
  GVfs words its questions in its daemon's language: each is told by its
  whole text, in English or as GVfs's catalog for that language has it
  (`gvfs_catalog`: gettext's choice from the daemon's environment, its
  `gvfs.mo` under its program's `share` or its data folders, read in
  `/proc`; Skwir's own where the daemon is not read), never by what it
  asks beside (a proxy's password comes with a user too). Only a server's
  password may be kept, and only its user is the address's; a key's
  passphrase, a proxy's password, a verification code, and a question
  none of its words name are asked each time, never kept, a user asked
  with them answered with GVfs's own offer alone (a proxy's, never the
  server's); one known not to be the server's (a proxy's) that wants a
  user GVfs offers none for ends the mount unasked, the next tool tried
  (Skwir asks no user name).
  rclone takes a server's password obscured, in its environment alone
  (`RCLONE_SMB_PASS`…), after listing the server's top tells whether it
  needs one. ssh asks through `SSH_ASKPASS` = the `skwir` executable, which
  asks the window over the connection's own socket
  (`skwir_platform::askpass`): on Windows a named pipe of a name no one
  guesses, made the pipe's first, its one access entry the user's, local
  clients alone, opened by the askpass as a client the server can know
  but never act as; `gio mount`'s questions are read from its
  output (its prompts in English, `LC_MESSAGES=C`) and answered on its
  input; a password is `App::ask_secret`, a server Skwir cannot vouch for `App::ask_as`
  with `Asker::Connection`. KIO's are KDE's own (its password dialog,
  KWallet), which Skwir never sees: kio-fuse asks nothing, so where it
  fails `kioclient --interactive ls` lets KDE ask, then kio-fuse is asked
  again; over HTTPS KDE asks first (on a certificate not trusted kio-fuse
  waits for good), twice where the first failed. Never `stat`: its error
  box waits to be dismissed, then the window says it again.
- Test a connector against a server on this machine (`rclone serve`
  with the fixture's XDG folders: it keeps host keys in its cache), never
  a real one. ssh takes its home from the user database, never `$HOME`:
  a test gives it `-F /dev/null` and a `UserKnownHostsFile` of its own
  (`Sshfs`'s test fields), and a window check never accepts a host into
  the user's known hosts (try SFTP's questions there and remove the line
  after, or check through WebDAV and rclone); and never the session's GVfs: a GVfs of the test's own runs
  on a bus whose configuration lists GVfs's services alone, its runtime
  folder made in `/tmp` itself, never `$TMPDIR` (`nix develop` nests one
  of its own there), short enough for ssh's control socket
  `<runtime>/gvfsd-sftp/<40 hex>.<16>` (`short_runtime`), its ssh given
  no `SSH_AUTH_SOCK` and its server taking none of the user's keys
  (`crates/skwir/tests/remote_folders.rs`, `just remote-check`). That ssh
  still takes its home from the user database: it reads the user's
  `~/.ssh/config`, which may name an agent of its own (`IdentityAgent`)
  or send every host through another (a `ProxyJump` for `Host *` would
  send the test's login through a real server), and offers the user's
  default identity files, so many keys offered may end the login before
  its password (Go's ssh server, rclone's, allows six tries). A KIO
  of the test's own likewise (`PrivateKio`), Qt drawing nothing; what
  its bus started runs apart from it once the bus's helper ends, and is
  known by the runtime folder it was given, never by name. A WebDAV
  server of rclone's is changed through WebDAV, as another client would:
  rclone keeps what it listed, and with no cache (`--dir-cache-time 0`)
  its cleanups ran into each other and it stopped answering. Samba runs
  as the user (`OwnSamba`): `smbd` believes it is root (`uid_wrapper`),
  its user `tester` is the user and `nobody` its guest (`nss_wrapper`),
  on a port of its own; a share asking `tester`'s password, one a guest
  opens (KIO's password dialog no test answers).
- A test server's port comes from `skwir_core::testing::free_port`, which
  claims it for the test's process: the system's choice of a free port
  let go may be its choice for the next test asking too, whose server
  then cannot take it, and its client finds another test's server there.
  Its claim is a lock on a file named after the port: a file system that
  locks nothing stops the test (never a test waiting for good), and the
  files no process holds any more are removed as a process first asks.
- A test lets go of what it mounted before its server stops, once it is
  mounted (an address opened as added connects a moment later), and only
  its own server's (`let_go_of_mounts`, by its port: the tests' runtime
  folder is shared): a mount whose server is gone holds whatever looks
  into it, the next tests included.
- KDE's dialogs and KWallet are tried in a window on a display of its
  own, the bus started with that display so `kiod` and `ksecretd` draw
  there. KWallet 6.30 is `ksecretd` (wallets, the Secret Service) with
  `kwalletd6` over it: make `kdewallet` first through the Secret Service
  (`CreateCollection`, alias `default`, then its prompt), as a Plasma
  login leaves it; without one, KDE's password server asks for a wallet
  with no name and then hangs. A server's cut-off upload stays an entry
  in rclone's folder until it reads the folder again: a test that waits
  for what a refused copy left to be swept gives rclone a short
  `--dir-cache-time` (15 s), never 0.
- GVfs's AFC (an iPhone's) is tested against a stand-in device
  (`tools/test/afc-standin.py`, run by `tools/test/gvfs-afc.sh`): it
  answers usbmuxd's socket (`USBMUXD_SOCKET_ADDRESS`), lockdownd without
  TLS (its `StartSession` asks none), and AFC over a folder, logging each
  request. It sends what an answer carries after a bare header, as a
  device does: libimobiledevice reads the first part in one receive. Its
  pace is no iPhone's: ways are chosen there by the requests counted.
- kio-fuse as Plasma starts it (its bus hands the activation to
  `systemd --user`, `SystemdService=kio-fuse.service`) is tried with a
  manager of the trial's own: `systemd --user --unit=<an empty target>`
  in a scope given its cgroup (`systemd-run --user --scope -p
  Delegate=yes`), every XDG folder and the runtime folder its own, its
  bus its own `dbus.service` (`<listen>systemd:</listen>`,
  `--address=systemd: --systemd-activation`; a manager joins only a bus
  it runs). Every `systemctl --user` there runs with the trial's runtime
  folder alone (`env -i`), or it reaches the user's manager. A whole
  Plasma session runs so too, nested on Xvfb: `startplasma-wayland`
  (`systemdBoot=false` in the trial's `startkderc`), the bus's
  `standard_session_servicedirs` over KDE's packages alone, KWin's X11
  backend on Mesa (`__EGL_VENDOR_LIBRARY_FILENAMES` naming Mesa's: the
  NVIDIA driver draws nothing on Xvfb). Keys typed through the nested KWin
  arrive as others: give Skwir its address as its argument.
- A server that runs as root (unfs3 with rpcbind for NFS, netatalk for
  AFP) runs in namespaces of its own, user (root mapped to the user,
  subordinate ids beside it), network, mount and pid, with a GVfs of its
  own: every process ends with them (`tools/test/gvfs-nfs-afp.sh`, which
  `just remote-check` runs). A copy of `/etc` there drops ownership: kept,
  it lands on a subordinate id the user cannot remove. unfs3 splits a
  reply over 64 KiB into fragments, which GVfs's NFS client never reads:
  a large file down from NFS is timed against NFS-Ganesha's in-memory
  backend (it keeps a file's first 2 MiB), not tested.
- GVfs's AFP backend (1.60.3, and its main branch on 2026-10-23) dies
  now and then. It frees a request whose reply was read before its last
  write called back (SIGSEGV in `write_command_cb`), which a server on the
  same machine answers fast enough to do. It also changes its request
  hash from two threads, one without the lock (SIGABRT in
  `g_hash_table_remove`). Its mount goes with it, so a copy in flight
  fails with an I/O error, or says a folder it has just made is not one.
  The harness runs GVfs built with the fix for both
  (`tools/test/gvfs-afp-request-lifetime.patch`) until upstream has it.
  When a test through GVfs's bridge fails, look first in `coredumpctl` for
  a backend that died.
- A test that stops its own OpenSSH server mid-copy ends its listener
  before its sessions (sshfs reconnects at once, its new session not
  among those found), finds them in the kernel's lists of children (one
  pass over `/proc` per process let a loopback copy finish meanwhile),
  and hangs them up where rsync must keep its partial
  (`OwnSshd::stop_gently`). A file it reads back down was never sent
  through the mount: what went up may be in its cache, read whole
  whatever the server.
- A phone is written to only when someone runs `just mtp-check` with it
  plugged in (`tools/test/gvfs-mtp.sh`, over MTP, then as a camera over
  gPhoto2): a GVfs of its own in user, mount
  and pid namespaces, a folder of its own on the phone, removed after;
  never on a phone plugged in that no one offered, and never through the
  session's GVfs, which may hold it (one program at a time).
