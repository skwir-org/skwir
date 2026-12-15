# ADR-149: A folder comes back with its volume

Status: accepted, 2026-11-22, on the user's answers (asked that a pane
showing a folder that is not there because its volume is not mounted
show it again once the volume is mounted, a middle click on the volume
in the sidebar for instance, and only when the folder is under the volume
mounted; chose the general way proposed, the clearer message and the
button). Built on Linux the same day. Amended that evening, on the
user's answers once other file managers were read (decisions 4, 7 to
12): Skwir's own Eject and Disconnect leave the panes where they are;
a folder on a volume the user may let go of is held by nothing between
reads; what other programs announce they unmount is let go of first,
Skwir's own work there named with Cancel; Eject names that work rather
than blaming another program; a server typed in the address field
offers Connect too; a GVfs folder let go of is told. Amended again that
night, on the user's go (decisions 13 to 16): a server that stops under
its mount is said lost as a folder of it fails, with Connect where its
files still show; nothing is read unasked on a volume let go of; what
udisks unmounts unannounced is let go of as it begins; Windows' removable
drives are read by their path (their watch still holds them, corrected
after review). Amended 2026-12-15, on the user's decision (decision 17):
before a step of Skwir's own moves or removes a folder, Windows lets go of
what Skwir holds below it, as Eject does.

## Context

- **A pane whose folder could not be shown stayed so** until F5 or its
  button: a folder lost while shown ("This location could not be
  opened", Try again), one not there when opened (a tab kept on a drive
  not plugged in, Back to a folder of a server disconnected: "This
  folder no longer exists", Go to the parent folder). Mounting its
  volume, from the sidebar or anywhere, changed nothing in it.
- **Try again listed what was deleted.** A folder's listing kept the
  directory it held open once it was lost: a refresh listed that
  descriptor, a folder deleted showing as empty, never the folder made
  again at its path.
- **A folder held open kept its filesystem.** A drive pulled out, or a
  server's mount let go of lazily (udisks after a drive is pulled out,
  `umount -l`), leaves its filesystem alive while a descriptor holds it:
  the folder's watch never says it went, the pane showing its files as
  they were, and the filesystem staying until the pane goes elsewhere.
- **A mount made on a folder shown** (an empty mount point) was not seen
  either: the watch is on the folder underneath.
- **The table of mounts is followed already** (`reach::follow`, ADR-077:
  the kernel's word, settled 250 ms), by the places and remote plugins
  for the sidebar.

## Decision

1. **The panes follow the mounts** (`skwir_core::volumes`,
   `App::volumes_changed`): the table's points (`reach::points`), and
   the folders a plugin knows mounted that the table does not list (a
   GVfs bridge's, `Registry::remotes`, which the remote plugin tells as
   it publishes one more or one fewer), seen once as the app starts
   (corrected after review: on a worker, a mount made before it ran was
   taken into that first sight, never acted on) and again at each change,
   on a worker, acted on in the order seen, out of any lock. A change is the points holding a mount
   they did not hold when last seen and those no longer holding one they
   did, from memory: nothing of the paths shown is read to find it. A
   mount is told apart by what it is (`reach::Mount::id`: Linux's number
   in the table with its device, type, source and root), never by how
   many a point holds (corrected after review): a drive let go of and
   another mounted in its place within one change is both. A mount on an
   automount point, or below an indirect map's (autofs: systemd's
   automount units and their idle timeout, `/net`, macOS's `/net`), let
   go of by its automounter is no volume going (corrected after review):
   looked up again, it is mounted again, so its folders stay shown, read
   by their path, their watch ended with the filesystem (inotify's
   `IN_UNMOUNT`, which reads no path, a lookup mounting it), and opened
   anew once it is mounted again (`reach::on_demand`). A plugin's
   folder is told let go of only while that plugin is on (amended,
   decision 12): one turned off lets go of what it knows, not of the
   mounts.
2. **At or below a mount made, a pane's folder is opened again from its
   path** (`OpenLocation::reopen`), whoever made the mount: the sidebar,
   `udisksctl` in a terminal, an automounter, a remote's program. A
   folder that could not be shown shows; an empty mount point something
   was mounted on shows what was mounted, its entries before taken out
   as the new are listed (no empty frame). What a pane holds open counts:
   the folder shown, those kept beside it (the columns view's, the
   folders opened in place); a tab not shown yet opens what is there
   once it is. A mount let go of never opens a folder again: the folder
   under a mount point would show as the drive empty. Opened again only
   where its path leads to another folder now than the one it holds, or
   its watch ended (corrected after review): one opened since the mount
   was made (the sidebar's Mount shows it as it is done) is left as it
   is, never listed twice; looked at in its lane. What is asked to be
   read of it meanwhile is answered by the folder opened, never dropped
   with the one let go of, as every hydration answers.
3. **Below a mount let go of, a folder lets go of what it held there and
   says so** (`OpenLocation::volume_gone`, `Failure::Left`): its entries
   go, its directory and its watch are closed in the shared lane (so the
   filesystem can go), and it says its drive was unmounted or removed, or
   its server disconnected, and that the folder shows again once it is
   back. A folder deleted while shown is `Failure::Missing` (was a retry)
   and lets go of its directory too: a refresh opens the folder again
   from its path, never the directory that went. A deletion told after
   the volume's going does not say over it.
4. **What the pane says** (`placeholder::failure`):
   - its volume gone: "This folder is no longer available", why, and Go
     Home (amended: Home whatever the pane showed before, as the step
     before may be on the same volume);
   - **a volume or server not open now that was at or above it**
     (`Registry::reopens`, the nearest; amended, was `Place::reopen`):
     what its owner says ("USB is not mounted", "nas is not connected",
     "The connection to nas is lost"), "This folder is on it, and shows
     here again once it is back." (the system's words for a connection
     lost), and two buttons: its own ("Mount USB", "Unlock USB",
     "Connect to nas"), which runs its command with `pane` and `below`,
     the folder's path below where it was, then Go Home. While its owner
     works on it, what it does ("Mounting…") in place of its button. A
     folder refused stays refused.
   - The places plugin offers it for a volume not mounted that it saw
     mounted this run, at that point (by the volume's key, ADR-034's
     `volume:<uuid>`); the remote plugin for each server whose mount it
     saw this run, kept or typed in the address field (amended), and for
     a mount whose connection is lost. Only this run: nothing is kept for
     later (ADR-000, 3), and no mount point is guessed from a label.
5. **`below`**: `places.mount`, `places.unlock`, `places.open_locked`
   and `remote.connect` take a folder below what they open, by its names
   alone (`Reopen::below` refuses a root or `..`): once mounted, that
   folder is shown in place of the step that could not show it
   (`navigate_in_place`), or read again where it is shown already; a
   server's below its mount's address (`remotes::address_below`), which
   connects and redirects there.
6. **Windows** tells no drive mounted by a table: a folder not there is
   opened again as a window comes to the front (`App::reopen_missing`),
   failing again as it failed.
7. **Skwir's own Eject and Disconnect leave the panes where they are**
   (amended; they went home, as Nautilus, Nemo, Thunar's tab shown and
   Dolphin after its own eject do): `App::release` lets go of what is
   held below the mount (`OpenLocation::hold_nothing`: a folder's listing
   reads by its path from then on) and goes on showing it, the pane
   saying so once the volume goes (decision 4: Mount or Connect, Go
   Home), as a tab not shown yet already did. What cannot hold nothing
   (a location that cannot say) goes home as before, or closes beside
   the folder shown.
8. **A folder on a volume the user may let go of is held by nothing
   between reads** (amended; `fs::volume::lets_go`: a remote, a drive
   that can be unplugged, or one mounted for the user, under
   `/run/media` or `/media`, macOS's `/Volumes`): opened for each read,
   so an unmount by any program, announced or not (`udisksctl`,
   udiskie), is never refused as busy because of it, as with Dolphin,
   Thunar, Nemo and PCManFM (Nautilus holds the folder shown and lets go
   only for its own unmount). Its watch, which holds no mount, keeps its
   identity known: renamed within its folder it is found there and
   followed; moved elsewhere it is gone (`Failure::Missing`). A folder on
   any other volume is held, followed wherever it moves on it.
9. **What another program announces it unmounts is let go of first**
   (amended; `places::follow_unmounts`: GIO's `MountPreUnmount`, sent by
   GNOME's Eject, Nautilus and `gio mount -u`; Solid's
   `teardownRequested`, by Dolphin and KDE's device notifier), as Thunar
   does: `App::release`, as for Skwir's own Eject. For `LETTING_GO`
   (10 s) the windows let go of what shows a file there (a document's or
   an archive's helper, what plays, ending as at its end) and a terminal
   shell there goes home, following or not (`Input::Leave`), as
   Dolphin's terminal does; shown again where the volume stays. Skwir's
   own actions there (a copy) are never cut unasked: they hold the
   volume, and a toast names them with Cancel (`cancel_in`); the other
   program says the volume is busy (GNOME's dialog retries every 2 s).
   What unmounts without announcing it is not told, save udisks's own
   (decision 15); Linux only.
10. **Eject names Skwir's own work there** (amended): a drive's Eject is
    refused while an action of Skwir's is under way on it, naming it
    (`Executor::refuse_under_way`, which Disconnect asks too), rather
    than after 3 s as "another program is using it"; `force` (an
    agent's, a script's) cuts it.
11. **The offers are a list of their own** (amended:
    `Registry::reopens`, owner-tagged, withdrawn on disable): a server
    typed in the address field has no sidebar place, and offers Connect
    all the same.
12. **A bridge's folder let go of is told** (amended): the remote plugin
    tells the core as the GVfs folders it publishes change, and one it
    publishes no more while it is on is let go of as a mount is.
13. **A server that stops under its mount is said lost as a folder of it
    fails** (amended again): sshfs keeps its mount when its server dies,
    its `reconnect` failing at each call with an input/output error, so
    no mount goes and the pane went on showing the files it had read, F5
    saying only "Input/output error". A folder shown on a remote that
    fails now asks its plugin at once whether the mount answers
    (`App::ask_failed_remotes`, as the window coming back does, once in
    5 s a mount, in its lane); the mount's root is listed, never stat-ed
    (a stat may be answered from what the kernel keeps), and an
    input/output error is a connection lost as `ENOTCONN` is. Said lost,
    it is offered (decision 4: "The connection to nas is lost", Connect,
    which mounts it again): above the files a pane still shows too, in
    its banner, with the same button.
14. **Nothing is read unasked on a volume let go of** (amended again):
    for `LETTING_GO` no thumbnail is asked there and those asked are
    dropped or stopped (`Thumbnails::cancel_under`), and Usage stops
    walking there, walking again once it ends where the volume stays.
15. **What udisks unmounts unannounced is let go of as it begins**
    (amended again): `udisksctl` and udiskie announce nothing on the
    session bus, but udisks's own jobs are seen on the system bus by
    anyone (`filesystem-unmount`, its block devices in `Objects`, then
    `Completed`): Skwir lets go as it begins (`App::release`). udisks
    has begun by then, so what held the volume may make that try
    refused (busy); refused with no desktop's notice before it (GNOME's
    dialog retries by itself) while a pane shows a folder there, a toast
    says Skwir no longer uses it, to unmount it again if nothing else
    does (Skwir cannot tell whose hold it was). What Skwir is
    unmounting itself is its own Eject's to say.
16. **Windows' removable drives are read by their path** (amended
    again): a drive Windows calls removable (`GetDriveTypeW`: a USB
    stick, a card reader) is read by its path, as Linux's are (decision
    8); a USB disk Windows calls fixed is held. macOS's `/Volumes` was
    already. Its folder's watch still holds it (corrected after review):
    Windows' watch (`ReadDirectoryChangesW`, notify's) keeps a handle on
    the folder watched for as long as it watches, where Linux's inotify
    and macOS's FSEvents hold nothing, so Windows' Eject finds the drive
    in use while a pane shows a folder there, and goes on once the pane
    goes elsewhere. Amended 2026-11-24: Windows' Eject goes through
    while a pane shows a folder there. A hidden top-level window of the
    platform's (`devices`, on its own thread, started by the places
    plugin's `follow_unmounts` as GIO's notices are on Linux) is
    registered for the notices of a handle on the root of each drive a
    folder watch is on (`DBT_DEVTYP_HANDLE`; removable, fixed or a disc,
    never the system's drive nor a network's). Asked to remove it, or
    to lock or dismount its volume, it tells `Announced` (`App::release`),
    lets go of the watches there, waiting until Windows closed them
    (`watch::let_go_on`, the watches kept by volume in `watch/kept.rs`),
    and of the folders held there, 2 s at most, then answers. Refused or
    cancelled, the watches are watched again, each folder read again,
    and the drive registered anew; removed, its watches are told their
    folders went. Windows' drives are its table's points, told apart by
    their volume name and told by the volumes' broadcast
    (`reach::drives_changed`): a folder on a drive removed says so
    (`Failure::Left`) and comes back with it. Tried under Wine with the
    notices handed to the window, never with a drive removed. A watch
    let go of tells nothing more (its own token cancelled before its
    watcher drops), and what reads a folder there asks
    `watch::letting_go` first: changes are not applied and hydrations are
    answered unread until the rescan it is told once watched again
    (after the review of 2026-11-24). macOS's notice of an unmount to
    come (DiskArbitration's approval) is still not followed: compiled
    only.
17. **Amended 2026-12-15: a step of Skwir's lets go of what is held below
    the folder it moves, on Windows.** Windows refuses to rename, move or
    remove a folder while anything below it is open, whatever the handle
    shares (Access denied, on GitHub's runner's NTFS; FastFat's source
    refuses alike), and Skwir holds each folder it shows twice there (its
    listing's folder, its watch; the folders above it are watched too):
    while a folder was shown, in a pane, a tab, a column of the columns
    view or opened in place, no plan of Skwir's could rename, move, trash
    or delete a folder above it. So before a step renames, moves, swaps,
    puts in a trash or removes a folder, what Skwir holds at or below it
    is let go of, through this decision's way, by folder rather than by
    volume, from one place (the executor's follower of its steps,
    `Stepped::Applying`, in `path_provider::SteppedAway`): the watches
    there end (`watch::let_go_below`, a watch made there meanwhile
    waiting), the listings there hold nothing and read nothing, and the
    step waits until Windows closed them, 2 s at most, as Eject does, then
    applies (failing as before where something is slower). Once it has
    landed, each watch is watched again where the step put its folder,
    each listing read again there (a rescan, as what changed meanwhile was
    not told) and held again if it was held; a folder removed or put in a
    trash is told so; a step that failed or was cancelled takes everything
    up again where it was. On Windows alone: Linux's inotify and macOS's
    FSEvents hold nothing, and a folder held there blocks nothing. By its
    path, whatever its volume: a network share's server refuses alike, and
    nothing there is read while the step runs. What plays and a
    document's or an archive's helper were let go of already, as a plan
    begins (ADR-136), found under what the plan names as the system
    compares names. Another program's move of a folder above one Skwir
    shows is still refused, and the terminal panel's shell, a process of
    its own, still holds its working folder.

    Whether a step lets go of anything is a look a spelling of what it
    moves, never a walk: the listings, the folders held and the watches
    are each counted at their folder and every folder above it
    (`fs::beneath::Beneath`), as the system compares names, kept as each
    comes, moves and goes. Where nothing is at or below, the step marks
    nothing and lets go of nothing: a plan of a hundred thousand files in a
    folder not shown costs that look a step, and the folder holding them
    resolved once. A folder first opened below just as that look found
    nothing may hold it as the step applies, which fails then as before:
    accepted, as a look that waited for every opening would cost each step.

    Every watch is kept so, not a folder shown's alone: what a plugin
    follows (`fs::Settled`: Git's repositories' git folders, the trashes,
    the places, a remote's sources, a member a preview stands for's
    folder, the platform's settings) and Usage's tree (`fs::KeptWatcher`,
    a watcher of notify's whose watches are kept) are let go of by a step
    and by Eject alike, and watched again after, told to read again, by
    the path each was asked for. notify's watchers are made in `fs::watch`
    alone: clippy refuses their constructors elsewhere. The Git plugin
    follows up to 32 repositories it was asked of, shown or not: on
    Windows their git folders are held against another program's move
    while it follows them (Skwir's own steps let go of them).

## Considered

- **Refreshing on the sidebar's click or middle click** (the user's
  first idea): only Skwir's own mounting, and only from there. Following
  the table covers every program that mounts, and leaves the click
  meaning what it means.
- **Re-listing on any change of the table**: a stat of every folder
  shown, a remote's included, for a container's mount; and a folder
  shown again under a mount let go of as the empty folder beneath.
- **A folder deleted and made again at its path** (`rm -rf build &&
  mkdir build`), watched for at the deepest folder above that is there:
  another case than a volume's, left out.
- **Going home on Eject, or closing the tab** (amended), what most file
  managers do: the pane that stays says why, offers to mount it again and
  home, and comes back by itself.
- **Holding no folder open anywhere**: a folder on a fixed disk moved by
  another program elsewhere on it would no longer be followed, where no
  unmount is asked of it anyway.
- **Asking a remote whether it answers on a timer** (amended again): a
  read across the network every few seconds for each server, where a
  folder that fails says it already, and the window coming back asks.
- **Following udisks's jobs only where Skwir shows the volume**: the job
  names its devices, which are mapped to mount points from memory; a
  volume no pane shows is let go of at no cost (nothing is held there).

## Consequences

- `OpenLocation` gains `volume_gone` (nothing by default), `reopen`
  (`refresh` by default) and `hold_nothing` (false by default); a
  location listing through another (the trash's folders, the query
  plugin's within) hands them on.
- `Failure::Left`; `ListingError::missing` and `left`.
- `Registry::reopens` and `registry::Reopen`; the placeholder's buttons
  are invocations.
- `App::release` no longer navigates what can hold nothing;
  `App::letting_go`, `LETTING_GO`; the terminal's `Input::Leave`;
  `Executor::cancel_under`, `refuse_under_way` and the `cancel_in`
  command; `places.unmount`'s `force`.
- A mount let go of and made again within one settled change is both
  (corrected after review: counted, it was taken as the one before, a
  folder held there holding the filesystem let go of): its folders are
  let go of, then opened again. On macOS a mount is told by what is
  mounted (its source and type), so the same drive mounted again at once
  is taken as the one before.
- What shows a file on a volume announced is let go of for 10 s: an
  unmount refused (busy) leaves the preview closed that long, its
  thumbnails not made and Usage not walking that long.
- `App::ask_failed_remotes`; the remote plugin's `cut_off`;
  `Thumbnails::cancel_under`; `places::UnmountNotice` (`Announced`,
  `Begun`, `Refused`), followed on the system bus too; `fs::volume::
  is_removable` on Windows.
- An unmount by `udisksctl` of a volume a preview's helper or a terminal
  shell holds may be refused once: udisks had begun when Skwir was told.
  The toast says to try again, which succeeds.
- Two ways back that stayed where the pane stays (found by the remote
  folders' tests): a kept listing that failed is opened anew, never
  shown as it was (`Pane::take_kept`), and an address's location that
  redirected is closed as the pane follows it, so connecting again
  connects (`App::follow_redirect`); before, a pane sent home hid both.
- Decision 17 (2026-12-15): `Stepped::Applying`, told before a step
  applies; `watch::let_go_below` and `take_up_below` (`Kept` keeps where
  each watch's folder is, moved where a step put it); the folders a step
  lets go of, which a listing reads nothing below; `fs::beneath::Beneath`,
  what counts the listings, the folders held and the watches at and above
  each folder; `fs::KeptWatcher`, on which `Settled` is built;
  `fs::let_go_before_steps` turns it on anywhere for tests. A step on
  Windows that moves or removes anything asks one look a spelling, from
  memory, and resolves the folder holding it once a run; one with a folder
  held or watched below it waits until they are closed, 2 s at most. Tried
  under Wine and on Linux with it turned on (Wine lets a folder with
  handles below it be renamed, so the refusal itself shows on the Windows
  runner alone).
