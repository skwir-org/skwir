# What is Linux's: the Phase 5 checklist

What is still Linux-only, by subsystem: a survey of the tree on 2026-10-05
(ADR-035, `docs/PLAN.md` Phase 5). Each port step takes its items from here
and removes them when done, so what remains is what is left. Line numbers
are omitted: search for the function named.

What reads freedesktop's folders compiles on Linux alone (`skwir_core::xdg`,
ADR-035, 6), so `check-cross` names any caller elsewhere; what stays every
system's says why by its name (`type_database_dirs`, `tools`).

Everything compiles for Windows and macOS (`just check-cross`, part of
`just lint-all`), except the Poppler, MuPDF and DjVuLibre helpers, which
no package off Linux carries, and `skwir-ui` and `skwir` on macOS: gpui's
Metal backend generates its bindings from Apple's SDK (GitHub's Mac runner
builds both and runs their tests, `full.yml`'s `native` job). The media helper
is linted against GStreamer's own build for each system
(`tools/cross/clippy-media.sh`). The Windows build's tests run under Wine
(`just test-windows`).

| Mark | Off Linux, the code... |
| --- | --- |
| **(n)** | errors "not available on \<system\> yet" (`skwir_core::system::not_yet`) |
| **(u)** | answers unknown or nothing (a predicate with no error to give) |
| **(c)** | builds, but means something only on Linux |
| **(5b)** | needs the real machine (Phase 5b) |

"Under Wine" means it ran in the Windows build under Wine; "compiled only"
means it never ran.

## Parity

Each feature a user would name, and its state on each system, as the tree
stood on 2026-12-10 (479c148a). The aim is parity (AGENTS.md, "Every
system"): no system takes Linux's code on trust, and a gap either has the
system's own code or says "not available on \<system\> yet"
(`skwir_core::system::not_yet_words`). A change that adds a feature adds
its row here with a cell for each system; a port step changes its cells.

| State | Meaning |
| --- | --- |
| **built** | the system's own code, and a test that exercises it ran there: GitHub's native runner (the full workflow's `native` job, every test of the default members) or Wine (`just test-windows`) |
| **compiled only** | the system's own code, never exercised there |
| **not yet** | absent, and Skwir says so (`not_yet_words`), or the item is hidden on purpose with the gap recorded |
| **missing (silent)** | absent, and Skwir says nothing (an empty list, a place always empty, a setting with no effect, Linux's code finding nothing) |
| **n/a** | no meaning on that system (footnotes N1–N20) |

How the cells were read:

- **What ran.** The full workflow's last run whole on all three systems was
  0b042e45 (2026-12-06). Windows also passed on ae7dbfdd (2026-12-07). The
  Mac also ran on 7cd73882 (2026-12-07), with failures in lint and rsync.
  Work since then has not run on a Mac or on GitHub's Windows runner:
  similar pictures, `semantic`, model packs, a Mac's field keys (issue #38)
  and a Mac's Open With (issue #39). Windows' Wine run of 2026-12-09 covered
  some of it. The full workflow ran again whole on 1bab3cb8 (2026-12-11):
  the Open With rows are read from it, the others not yet.
- **Portable code.** Code that takes the same path on every system is
  **built** wherever its tests run.
- **A test must check.** Code that only runs inside the app, unchecked (a
  Mac's colors while `macos-reveal.yml` runs the window), is
  **compiled only**.
- **The window.** On Windows no window has ever drawn: Wine cannot, and the
  native job opens none. On a Mac, only `macos-reveal.yml` starts the window,
  and it checks the reveal alone. So a row whose substance is drawing follows
  the window's row.
- **Disagreements.** Where the docs and the code or CI disagreed, the code or
  CI won, and the docs were set right the same day.

### Files and identity

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| List a folder, identity and stat | built | built | built | `core/fs/dir.rs`, `fs/stat.rs`, `fs/win.rs`; ADR-036 | Windows: runner and Wine; 128-bit IDs (ReFS) never met |
| Folders watched for changes | built | built | built | `core/fs/watch.rs` | inotify, FSEvents, `ReadDirectoryChangesW` |
| A rename seen as a rename (row and selection follow) | built | built | built | `watch.rs` `RENAME_PARTNER`, `Dir::path_of` | Mac: pairing first ran in the 11th run |
| A folder moved while shown is followed | built | built | built | `watch.rs` (`IN_MOVE_SELF`; FSEvents' root watch; the folder holding it, Windows); `path_provider.rs` `follow_self` | Mac and Windows find where it went by its handle (`F_GETPATH`, `GetFinalPathNameByHandleW`), 2026-12-12, on their runners 2026-12-13; there it is watched again where it went, then read again, their watches being of paths (2026-12-13: a Mac's left at its old path said nothing of it removed after, on the runner; watched again, still nothing, a Mac giving a removed folder its last path, which is now asked to name the folder still; not run there since); 2026-12-14: watched where it went until it stays put, a folder held removed never taken for moved (Windows' `\$Extend\$Deleted`), a path that does not answer never taken for gone; Windows watches the folder holding it apart, for its name alone in any case, never reading the folder again for that one's overflow, which asks where the folder is; not known where it went, or not watched there, asked again 1, 5 and 30 s later; under Wine, which keeps a held folder at its old path, the tests stop after the rename; put in a trash (2026-12-14), said so where it was shown and followed still, shown again once brought back: by an Undo or Restore on every system, as a copy too from a trash on another filesystem (Linux's test, a btrfs subvolume; the test stops under Wine, whose Recycle Bin is not Windows'), by another program where its watch tells (Linux's test; a Mac and Windows not tried); on Windows, one read by its path (a USB disk Windows calls fixed) put in its Recycle Bin is said so, found among the bin's items by its identity, else by its records of what was put there from where it was (FAT, exFAT, which number a folder anew), a stick, a card and a share keeping none (2026-12-14; tried on Linux with a bin made up, not on Windows) |
| A folder shown moves with a folder above it | built | compiled only | built | `path_provider.rs` `told_moved`, `found_by_path`; `watch.rs` `watch_above` (Linux), `watch/above.rs` (Windows); FSEvents' root watch (Mac) | the user's call, 2026-12-14: a folder above moving is the folder shown moving, followed wherever the system can tell, said gone at the next read where it cannot. Skwir's own plans tell on every system and volume, however the plan and the folder shown spell it (through a link or none; on Windows and a Mac in any case, a Mac's in either Unicode form, `os_path::as_compared`: tested on Linux by the key Windows uses, and under Wine; a Mac not tried): each told as the step that moved it lands, not once its plan's other items moved (2026-12-15); a folder gone from where it was waits for a step under way that may say where it went (moving, renaming, swapping, putting in a trash or bringing back it or a folder above it), as long as it runs, before it is said gone, and one a plan moves to another volume (copied, then deleted) is shown where it went, the folder made there (tests on Linux). Linux watches each folder above but the root for its moves (inotify, an instance of their own, holding nothing): a folder held is found by its handle; one read by its path (a removable drive, a server) by its identity where it or a folder above it was renamed within its folder, or in its volume's trash, else said gone. A Mac follows a folder held (its test extended to a move elsewhere, not run there yet); one read by its path is found by its number, which its volume is asked (`fsgetpath`, `Dir::path_of`: APFS, HFS+; a test for the runner, not run there yet), else as on Linux. Windows watches each folder above the one holding the folder shown, the drive's root too, for the name of the one below it on the way (a watcher of Skwir's own, folders' names alone, one completion port and thread for all), its long name or its short (8.3) one, which a change's record may hold in its place (`GetShortPathNameW`, read as the watch starts, as the watch of the folder holding the one shown does; Wine makes short names up, and the test passes there, 2026-12-15), each holding its folder, kept by its volume and let go of on Eject (`let_go_on`), asked again once watched again, let go of at once, its handle closed, where the system stops letting its folder be read (being deleted, its access taken away), the folder below then asked where it is (2026-12-15, a test under Wine); one read by its path is found by its number (`OpenFileById`, NTFS); the watcher's test (renamed, let go of, watched again) and the test by number pass under Wine, 2026-12-14; the listing test of another program's move stops there after the rename (Wine keeps a held folder at its old path). Windows refuses to rename or move a folder while a folder below it is open, whatever the handle shares (Access denied, on the Windows runner's NTFS, 2026-12-15; FastFat's source refuses alike): the watch of the folder shown holds it open, as in 0.9.3, so while a folder is shown another program cannot rename or move a folder above it there, and its test stops where Windows refuses. Skwir's own plans let go first (ADR-149, amended 2026-12-15): before a step renames, moves, swaps, puts in a trash or removes a folder, the watches and the listings' folders at or below it are let go of, waited for 2 s at most, and taken up again where the step put it (held again where they were held), or where it was if the step failed (`path_provider::SteppedAway`, `watch::let_go_below`). Compiled and run under Wine (2026-12-15: nothing held nor watched below the folder as its step applies, shown, held and watched where it went, taken up where it was after a failed step, the columns view's middle folder renamed; the listing test of Skwir's own move now runs whole there), and on Linux with it turned on; not yet seen on the Windows runner, where Windows' refusal shows. Whether a step lets go of anything is a look a path, from counts of what is listed, held and watched at each folder and above (`fs::beneath`), so a plan of many files in a folder not shown lets go of nothing (a test of 2,000). Every watch is kept so, what plugins follow too (`fs::Settled`: Git's folders, the trashes, the places; Usage's, `fs::KeptWatcher`; a test on Linux of a watcher's watch let go of, watched again where it went and told by the path asked); the Git plugin follows a repository only while a pane shows it (ADR-134, amended 2026-12-15), so its git folders refuse another program's move only meanwhile. Gaps: a server's folder another machine moves (Linux, Mac: no watch of this machine sees it), said gone at the next read; on Linux, a folder read by its path (a removable drive, a server) whose folder above another program moves anywhere but within its folder, said gone; on a Mac and Windows, a folder read by its path on a volume that keeps no map of its files' numbers (FAT, exFAT, a server's, `ReFS` on Windows, probably: not tried), moved anywhere but within its folder |
| Hidden files (by name; by the system's mark) | built | compiled only | built | `fs/stat.rs`, `entry.rs` | Mac: no test sets `UF_HIDDEN`; Windows: `a_file_windows_hides_is_hidden` |
| Where hidden files go, how they look (issue #45, #46) | built | compiled only | compiled only | `location.rs` `HiddenPlace`, `SortKeyOf::tier`; `orders.rs`; ui `views/entry.rs` `HiddenLook`, `icons::Marks::dimmed` | what is hidden is `Entry::is_hidden` (the row above); on a Mac, hidden files shown first or last read a stat of every entry before the folder appears (`SortSpec::hidden_needs_stat`: `UF_HIDDEN` is known from a stat alone), compiled only; the tests run on Linux, not yet under Wine nor on a Mac |
| Created (birth) date | built | compiled only | compiled only | `fs/stat.rs` | no test reads it off Linux |
| A file being written is marked | built | compiled only | compiled only | `watch.rs` `WRITTEN_WINDOW`; `core/tests/written.rs` | tests are Linux's; told by writes there, not the close |
| Owners and groups | built | built | not yet | `platform/users.rs` | Mac: named by Directory Services' local node (`dscl`, 2026-12-11), `a_macs_own_account_is_named` on the runner (2026-12-13); Windows: Properties omits the rows (SIDs) |
| Permissions shown and changed | built | built | not yet | `core/op/access.rs`; ADR-058 | Windows: read-only attribute for agents only; Properties offers none |
| Access lists, capabilities, SELinux in Properties | built | compiled only | built | `platform/access.rs` | Mac: its ACL as `ls -le` says it (`acl_to_text`); Windows: each entry as Explorer's Security tab says it (Full control, Modify, Read & execute…), inherited ones apart |
| Disk usage (Usage) | built | built | not yet | `plugins/usage` | "Disk usage is not available on Windows yet" |
| Usage's reclaim marks (trash, caches) | built | compiled only | not yet | `usage/marks.rs` `Places::read`, `a_volumes_trash` | Mac: `~/Library/Caches`, the tools' `~/.cache`, `~/.Trash` and the user's folder in a volume's `.Trashes` (2026-12-12), reached only where the user can list `.Trashes`: where not, it shows unreadable and the user's trash there is not counted (not yet); Windows: the temporary folder where `%TMP%` or `%TEMP%` names it, never the home folder, a drive's top or the Windows folder (`temporary_folder`), and each drive's `$RECYCLE.BIN` named, tried under Wine, shown once Usage runs there (its row says it does not yet); a volume's trash (freedesktop's on Linux) known by its name at the volume's top alone, as the mount table in memory says |
| File names checked by the system's rules | built | built | built | `op::valid_file_name` | |
| Windows paths: a drive as one segment, `file:///C:/`, UNC URIs | n/a | n/a | built | `ui/address.rs`, `platform/uri.rs` | N1 |
| Settings and cache in the system's own folders | built | built | built | `core/folders.rs` | Mac: `macos-reveal` reads its settings there; Windows: Wine |

### Operations

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Copy, move, delete for good, with progress and Cancel | built | built | built | `core/op/builtin.rs` | Windows: `CopyFileExW` |
| What a copy cut short by a crash left is removed later | built | missing (silent) | missing (silent) | `op/staging.rs` `sweep`; `fs/volume.rs` `only_here` | a staging folder (`.skwir-copy-…`) a crash or a kill leaves is removed by the next copy or start only on a volume known to be this machine's alone, which is asked of Linux's mount table alone; elsewhere it stays, Convert To's and Reduce Size's too (found by Convert To's test on the runner and under Wine, 2026-12-31) |
| Undo and redo | built | built | built | `core/op` | property tests skip under Wine, run on the runner |
| Rename without replacing | built | built | built | `op/sys.rs` `renamed_noreplace` | Mac: its Unix tests run on the runner |
| Swap two names in one step | built | built | not yet | `op/sys.rs` `exchange` | Windows refuses by design ("cannot swap two names in one step"); bulk renames park a name |
| Bulk rename | built | built | built | `plugins/rename-bulk` | |
| Applications: listed and opened | built | compiled only | compiled only | `plugins/applications` `catalog.rs`, `platform/apps.rs`; ADR-183 | Linux: desktop entries, by the folders' precedence; Mac: the Applications folders' bundles; Windows: the Start menu's shortcuts, all users' and the user's, no Store application without one |
| Applications: installed from a file | built | not yet (`not_yet`) | not yet (`not_yet`) | `plugins/applications` `install.rs`, `steps.rs`, `flatpak.rs`, `system.rs`, `crates/package-worker`; ADR-183 | Linux: `AppImage` (type 2), tar and zip archives, Flatpak's files, for the user alone, Flatpak by a stand-in in the tests, its commands tried by hand (1.18.6); packages for everyone by apt, dnf or pacman through `skwir-package-worker`, each tried in a container (`tools/test/packages.sh`) and the password on Debian (`tools/test/pkexec.sh`); openSUSE's, Alpine's `.apk` and `.xbps` not yet, nor a system whose own files are read-only, said so |
| Applications: uninstalled | built | compiled only | in Windows' Settings | `plugins/applications` `uninstall.rs`; ADR-183 | Linux: what was installed for the user, and what a package brought, by its manager; Mac: the bundle to the Trash |
| A copy keeps attributes and the system's extras | built | built | built | `op/sys.rs` `copy_whole` | Mac: `clonefile` failed on the runner once, then fixed; Windows: alternate streams on the runner only |
| A download's mark kept by a copy | built | built | built | `xattr::kept`, `copy_whole` | Mac: extraction keeping quarantine is compiled only |
| A named pipe copied as a pipe | built | compiled only | n/a | `op/sys.rs` `make_fifo` | N2; the test is Linux's |
| A sparse file stays sparse | built | compiled only | n/a | `op/sys.rs` `is_sparse`, `next_data` | Mac: APFS's holes asked as Linux's (`SEEK_DATA`), the hole test to run on the Mac runner; a compressed file (`UF_COMPRESSED`) copied whole, and a volume that cannot say where data is (`EINVAL`, `ENOTTY`, `ENOTSUP`) read as all data, the first to run on the Mac runner (`ditto --hfsCompression`), the second compiled only; N3 |
| Write-through to a removable drive | built | compiled only | compiled only | `op/sys.rs` `written_through`, `flushed_as_closed`; `fs/volume.rs` | One rule on every system (`volume::by_hand`): a disk on USB, FireWire or a card's slot, or a medium that comes out; Thunderbolt's not. Mac: the disk's bus and medium as DiskArbitration describes them, each file synced as its next range is written, at the end the volume written out whole (`fsync_volume_np`, waited for: folders made, names placed, times set after) and the drive's own cache once (`F_FULLFSYNC`), the call to run on the Mac runner; Windows: Wine ran only the reopening fallback |
| A file too large for FAT refused before the first byte | built | compiled only | compiled only | `op/sys.rs` `largest_file` | |
| Links copied and made | built | built | compiled only | `op/sys.rs` `symlink_like` | Windows: needs a privilege; untested |
| Pause a plan (its tool held) | built | built | built | `platform/process.rs`, `windows.rs` `hold` | Windows: runner and Wine |
| Cancel ends a helper and what it started | built | built | built | `platform/windows.rs` `Job` | Windows: job object, runner and Wine |
| Compress and extract archives | built | compiled only | built | `archive-worker`, `plugins/archives`; ADR-041 | Windows: Wine; Mac: linked, never run |
| Smaller copies (Reduce Size) | built | built | built | `plugins/shrink`, `crates/shrink`; ADR-112 | portable |
| Copies in another format (Convert To, pictures) | built | compiled only | compiled only | `plugins/convert`, `crates/shrink` `convert`, `platform/convert_job.rs`; ADR-179 | portable: the engine is Skwir's own, run by the print helper as Reduce Size's is; tried on Linux alone |
| Convert To through ImageMagick (raw files, PSD, XCF) | built | compiled only | not yet | `plugins/convert` `route`, `platform/magick.rs` `converted`; ADR-179 | as ImageMagick's other uses: run only isolated, which Windows does not do yet; there such a picture is refused, named |
| Convert To through LibreOffice (office documents) | built | compiled only | not yet | `platform/convert_job.rs` `by_office`; ADR-179 | as the office previews: run only isolated (`preview::office`), which Windows does not do yet; there such a document is refused, the program named |
| Convert To through Pandoc (markup, word processors' documents) | built | compiled only | compiled only | `platform/pandoc.rs`, `convert_job.rs` `by_pandoc`; ADR-179 | Pandoc 2.15 and later runs in its own sandbox on every system; an older one only where the system isolates |
| Convert To through ffmpeg (sound, films) | built | compiled only | compiled only | `platform/media_job.rs`; ADR-179 | ffmpeg and ffprobe where installed, run as the previews run them; its encoders asked |
| Convert To, AVIF, HEIC and JPEG XL | built | compiled only | not yet | `magick.rs` `written`, `convert_job.rs` `by_system`; ADR-179 | Linux and a Mac: ImageMagick where its build writes them; a Mac: HEIC by `sips` too; Windows: WIC is not asked yet, and ImageMagick runs only isolated |
| Convert To through calibre (books) | built | compiled only | not yet | `convert_job.rs` `by_calibre`; ADR-179 | run only isolated, as LibreOffice; tried with a program standing in for `ebook-convert` alone (calibre not installed where it was built) |
| Convert To, pages as pictures (PDF, DjVu) | built | compiled only | compiled only | `convert_job.rs` `Pager`, `by_pages`; ADR-179 | Poppler's `pdftoppm` and DjVuLibre's `ddjvu` where installed, run as the previews run them; Homebrew and MSYS2 have both, tried on Linux alone |

### Trash

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Move to Trash | built | built | built | `op/sys.rs` `trash_item` | Mac: `trashItemAtURL` on the runner; Windows: the shell on the runner (Wine's trashes nothing) |
| Undo a trashing | built | built | built | `op` `Restore`, `records.rs` | Windows: the runner found and checked the `$I` fix |
| Trash place: list | built | built | compiled only | `platform/trash.rs` `trashes`, `Reading`; `core/op/mac_trash.rs`; `plugins/trash` | Mac (ADR-165): `~/.Trash`, the volumes' `.Trashes/<uid>`, iCloud Drive's; where from by Skwir's mark or Finder's `.DS_Store` (read tested on Linux, on a file made like Finder's), a record taken only where that file was written since the item came, never written nor removed (2026-12-12), and never by an item Skwir read with none that could speak of it, remembered in the cache once 30 s in the trash, a younger one decided at that age (2026-12-14); not told: an item Skwir first reads after Finder wrote its records again since it came, one read in the 30 s before it ended (or decided late, a Mac asleep meanwhile), a volume keeping no date added (FAT, exFAT), where such a record may still speak; refused, it asks for Full Disk Access; listed, read again and refused on the runner in a volume's trash a test makes (2026-12-13), `~/.Trash` never read by a test; Windows: records parsed from fixtures only |
| Restore from the Trash place | built | built | compiled only | `plugins/trash`, `builtin::restore_listed`; Windows: `sys::trash_restore`; Mac: `mac_trash::Listed` | Mac: by the item (`Restore`), its folder made again, or by its path alone from the plan's own listing; what nothing says the origin of is not restored, and says why, nor an item Skwir's mark says came from elsewhere; on the runner in a volume's trash a test makes (2026-12-13) |
| Empty the Trash | built | built | compiled only | `plugins/trash`, `mac_trash::unlock` | Mac: locked items said in the review, and unlocked once a lock refuses their deletion; what only an administrator may remove (another user's folders, locks the user may not clear) left for Finder, another user's files deleted (2026-12-12); locked items emptied on the runner (2026-12-13); Windows: the emptying test runs on a freedesktop fixture |

### Notes and tags

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Tags, rating, comment in attributes | built | built | n/a | `core/metadata.rs`, `tags/xdg.rs` | N4 |
| Notes beside files where attributes are refused (`._`) | built | built | built | `tags/appledouble.rs`, `core/companions.rs`; ADR-028 | Mac: `macos_apple_double.rs` on the runner; Windows: every volume, Wine and runner |
| Finder tags and comments | built | compiled only | compiled only | `tags/finder.rs` | Mac: runner tests write Linux's attribute names, never the Mac's own; Finder never asked |
| XMP sidecars, TagSpaces, tags in names | built | built | built | `plugins/xmp`, `tagspaces`, `name-tags` | portable |
| Tags shown by a dictionary's labels | built | compiled only | compiled only | `core/tag_labels.rs`, `tags/labels.rs`; ADR-175 | portable: files read, followed by `fs::Settled`; chosen in the system's own chooser |
| Tags ready in the files' menu, a row of colors | built | compiled only | compiled only | `tags/ready.rs`, `ui/menu.rs` `tag_dots`, `platform/finder_tags.rs`; ADR-182 | the row portable, its tags read and written by the stores; on a Mac the Finder's own names (`NSWorkspace.fileLabels`), compiled only, English where it does not say them, tested with names given; its color digit there and in `._` files, never seen in a Finder |
| A tag's pill says how many files have it (#68) | built | built | built | `tags/sidebar.rs` `files_said`; `registry::Place::tip`, `sidebar.rs` | portable: counted from the index in memory; a screen reader hears it after the name where one listens |
| A folder's notes the same on several machines, through a folder they share (#72) | built | compiled only | built | `plugins/notes-sync`; ADR-181 | portable: a walk through `fs::Dir`, the notes through the stores, the file replaced whole; Windows' tests under Wine |
| Tag counts and the tags index | built | built | built | `tags/count.rs`, `tags/index` | Mac: change times not trusted, so folders are read whole |
| Where a download came from (Properties) | built | compiled only | compiled only | `tags/finder.rs`, `tags/zone.rs`; ADR-023 | Windows: `Zone.Identifier`'s `HostUrl` and `ReferrerUrl`, read on demand (Wine keeps no alternate stream; the reading tested on Linux) |

### Places, volumes, bookmarks

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Home and the user's folders | built | compiled only | built | `platform/places.rs` `user_dirs` | Windows: `windows_lists_its_drives_and_the_users_folders`; where they are read once and kept (Linux: again once `user-dirs.dirs` changes; elsewhere on Refresh), Windows' known folders asked unverified, a folder on a server never looked at (2026-12-14) |
| User folders named as the system shows them | built | compiled only | compiled only | ADR-139, 16; `core/folder_names.rs`, `platform/folder_names.rs` | Windows: the known folders as Explorer names them (`IShellItem`'s display name); Mac: Finder's (`displayNameAtPath`); read once at start, while the core starts, not waited for with `core.folder_names` off and a second at most with it on, a folder on a server left out (its name on disk; 2026-12-14). Linux makes them in the user's language on disk: the setting says it does nothing there |
| Devices: drives with label and free space | built | compiled only | built | `places.rs` `mounts`, `ask_drives` | Mac: `/Volumes` by `getmntinfo`, no test; whether a drive is plugged in by hand, and on Windows its label, filesystem and BitLocker lock, are asked off the window's thread, where they can hold the asker; a drive never asked is asked before the sidebar first shows it where the scan may wait (the start, before the window is made; a worker), each drive on a job of its own, for the window's hold at most (150 ms), so the first sidebar names each drive rather than changing a moment later (ADR-163); one that answers later, or first scanned on the window's thread, shows as its letter alone and the plain drive until it does (2026-12-14; Wine: its C: asked alone and all together, named) |
| A drive plugged in appears at once | built | compiled only | compiled only | places plugin `follow_mounts`; `reach.rs` (kqueue) | Windows: the volumes' broadcast (`WM_DEVICECHANGE`, `devices.rs`) tells the table, whose followers the sidebar is among, a network drive mapped too (traced 2026-12-12, never a real drive) |
| Eject a drive | built | not yet | not yet | `places.rs` `unmount` | Eject is offered for udisks mounts only (recorded) |
| Let go of a drive another program ejects | built | compiled only | built | `platform/devices.rs`; `follow_unmounts` | Mac: DiskArbitration's approval asked, what Skwir holds let go of before it approves; Windows: runner and Wine, never a real drive |
| Mount a volume not mounted | built | compiled only | n/a | `places.rs` `mount`, `apfs` | Mac: locked APFS volumes only; N5 |
| Unlock an encrypted volume | built | compiled only | compiled only | `places.rs` `unlock`; ADR-088 | Mac: `diskutil` (parser tested everywhere); Windows: BitLocker's own dialog (Wine has none) |
| A folder comes back with its volume | built | compiled only | compiled only | `core/volumes.rs`; ADR-149 | |
| Bookmarks shared with the desktop | built | compiled only | compiled only | `places.rs` `bookmarks`, `bookmarks_file`; `finder_favorites.rs`, `quick_access.rs` | GTK's file (a Mac's GTK programs share it); Windows: Quick Access is Skwir's bookmarks, a folder added pinned and one removed unpinned, its file kept for addresses (`folders::bookmarks`); Mac: Finder's favorites shown, read-only, Skwir's own beside them (2026-12-12); Remove from bookmarks takes Skwir's own alone, by design, parity's one exception here: Finder's list is written only by calls Apple deprecated, and it is Finder's, so a favorite stays in the sidebar, which the toast says (2026-12-14); Finder's list parsed on every system's tests; both read on a thread of their own, never waited for, a pin told by `System.Home.IsPinned` (else its menu), a folder on a server neither looked at nor its menu asked (2026-12-14) |
| Recent files place | built | built | built | `platform/recent.rs` (`used`); `jump` | Mac: Spotlight's last used dates (MDQuery), as Finder's Recents: the query and its order checked on the runner (2026-12-13), whatever its Spotlight held; Windows: the Recent folder's shortcuts, as Explorer's Recent files, read from their bytes in their folder's lane (2026-12-12; under Wine, which marks no folder's shortcut), each read again only once written anew, off where the user's or an administrator's policy says; a list not read keeps what the place listed and says why (2026-12-12) |
| Jump to a folder (zoxide) | built | built | compiled only | `jump/zoxide.rs` | portable; a stand-in zoxide asked on Linux and the Mac runner (2026-12-13), the test Unix's; zoxide itself never asked by a test |
| A folder that is a place drawn as its place | built | compiled only | compiled only | `icons::PlaceIcons`, `system_icons::for_name` | issue #20 |
| A folder's own icon | built | not yet | not yet | `plugins/folder-icons`; ADR-156 | Change Icon… says so |

### Types, icons, applications

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| File types and kinds (`kind:`) | built | built | built | `platform/mime` (`uttype.rs`, `registry.rs`); ADR-037 | Mac: the runner found a UTType bug; `uttype::KINDS` has no test of its own |
| Packages shown and opened as one file | n/a | built | n/a | `uttype.rs`; ADR-158 | N6; Mac: types checked on the runner, opening by `/usr/bin/open` compiled only |
| Icons from the system | built | compiled only | built | `platform/system_icons.rs` | Windows: runner and Wine (stock icons a stub there) |
| Open with the default application | built | compiled only | compiled only | `platform/open.rs` | Mac `/usr/bin/open` is never asked by a test; Windows: the shell's default verb (`ShellExecuteExW`) on its thread; a file no application takes asks which in Windows' Open with dialog, as Explorer does; under Wine, a file not there refused and the dialog asked (stood in for, then refused as one is open), nothing opened by a test |
| Open With: the applications listed | built | built | built | `platform/apps.rs`, `apps/mac.rs`, `apps/windows.rs` | each system's test ran on GitHub's runner (1bab3cb8, 2026-12-11; Wine's shell lists none); opening with one is compiled only; a menu fills in once the system answered; Windows asks the file's own extension, as Explorer |
| Always use for (set the default) | built | compiled only | compiled only | `apps.rs`, `apps/windows.rs` | Windows: its own Open with dialog chooses it (no program may), no Undo; the Always box as Windows offers it; other files selected open only where the default changed |
| Default file manager setting | built | not yet | n/a | `open-with/src/file_manager.rs`; ADR-140 | Mac: row hidden, `NSFileViewer` set by hand (guide); N7 |
| Run a program | built | built | compiled only | `platform/program.rs`; ADR-159 | Mac: a script run in its folder on the runner (2026-12-13), Run in Terminal compiled only; Windows: a `.exe` is no program by its bytes, and any file may run |
| Files dropped on an application open with it | n/a | compiled only | n/a | `open.rs` `open_with_package` | N6 |

### Thumbnails and previews

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Pictures (JPEG, PNG, TIFF, WebP, JPEG XL, raw) | built | built | built | `platform/picture.rs` | portable |
| HEIC and AVIF | built | built | compiled only | `platform/heif.rs`, `heif-worker`; ADR-148, ADR-174 | Linux: libheif; Mac: ImageIO, isolated as Skwir runs it (its tests on the runner, 2026-12-21; a full-size photo on a real Mac never tried); Windows: WIC, with Microsoft's HEIF, HEVC and AV1 extensions (none on the runner, none under Wine: a PNG decoded through WIC there); where a family decodes nothing, or a photo fails, the system's thumbnail previews it |
| Pictures Skwir does not decode, previewed | built | built | compiled only | thumbnails plugin's `Pictures`; ADR-174 | Linux: `.thumbnailer` files, then ImageMagick; Mac: Quick Look's thumbnail, then ImageMagick (a HEIC drawn by Quick Look on the runner, 2026-12-21); Windows: the shell's (none under Wine or on the runner for HEIC); a picture Skwir failed to decode too |
| The system's thumbnails | built | built | built | `thumb_providers.rs`, `system_thumbs.rs` | Linux: `.thumbnailer` files; Mac: Quick Look, a HEIC on the runner (2026-12-21); Windows: the shell asked on the runner |
| Share generated thumbnails | built | n/a | n/a | `platform/thumb_providers.rs`; thumbnails plugin | N17; Mac and Windows keep every thumbnail shown (the system's too) in Skwir's own cache, within 512 MiB, a sixteenth of it for the failures it remembers (some 8,000: past them, a file nothing draws is asked of the system again), the setting not offered (2026-12-11); a preview's first picture is one kept, asked of the caches on every system (`Thumbnails::cached`, 2026-12-12) |
| Previews of encrypted drives kept sealed | built | compiled only | compiled only | `core/sealed.rs`, `core/fs/confidential.rs`, `platform/encrypted_volumes.rs`; ADR-172 | Mac: `diskutil` FileVault volumes, `hdiutil` encrypted images, FUSE vaults (parsers tested everywhere); Windows: BitLocker by the shell's property, VeraCrypt by its device (run under Wine, which has neither). Files encrypted one by one (fscrypt, EFS) kept in memory: fscrypt checked, EFS compiled only |
| Encrypted files: card, Show Contents, Encrypt, Decrypt Here | built | compiled only | compiled only | `plugins/encryption`; ADR-172 | age and GnuPG as installed. A passphrase reaches age's `batchpass` plugin at descriptor 3, which Windows cannot give yet: there age's passphrase files say `not_yet`, its key files and GnuPG's work |
| Signatures in Properties | built | compiled only | compiled only | `plugins/encryption/src/signature.rs`; ADR-172 | GnuPG's `.sig` and `.asc`, read by its status lines; minisign not yet |
| Vault folders | built | compiled only | compiled only | `plugins/encryption/src/vaults.rs`; ADR-172 | gocryptfs mounted under the runtime folder (Mac: macFUSE), on Windows `not_yet`; Cryptomator's handed to Cryptomator on every system; New Vault… not built; its password remembered in the system's keyring |
| Disk images as volumes | built | compiled only | compiled only | `platform/places.rs` `attach_image`, places plugin; ADR-172 | Linux: udisks' loop device, LUKS unlocked, `.iso` and `.img` alone (`not_yet` for others); Mac: `hdiutil` (its plist parsed in tests everywhere); Windows: the system's own verb mounts ISO and `.vhdx`; VeraCrypt handed to VeraCrypt; a passphrase remembered in the keyring by the image's UUID, forgotten from the image's menu |
| Edit an encrypted file | built | compiled only | compiled only | `plugins/encryption/src/edit.rs`; ADR-173 | the copy in the runtime folder: memory on Linux, the user's temporary folder elsewhere |
| PDFs (PDFium) | built | compiled only | built | `pdf-worker`; ADR-041 | Windows: Wine loaded `pdfium.dll` |
| Poppler and MuPDF readers | built | not yet | not yet | `poppler-worker`, `mupdf-worker` | no package off Linux carries them; said as not found |
| Documents open at the page they were left at (#90) | built | compiled only | compiled only | `core/reading_progress.rs`, `plugins/reading-progress` | a file known by its number and when it was made, by its path where a mount's numbers do not last |
| DjVu | built | built | built | `djvu-worker`; ADR-061 | djvu-rs's helper drew, read and searched a document on the Mac and Windows runners (2026-12-13); Windows: `--probe` under Wine; DjVuLibre's helper is Linux's |
| Office documents (LibreOffice) | built | compiled only | not yet | `platform/preview.rs`, `sandbox.rs`; ADR-039 | Mac: `sandbox-exec` never run; Windows: refused without isolation |
| ImageMagick conversions | built | compiled only | not yet | `platform/magick.rs` | as LibreOffice |
| Pandoc documents | built | compiled only | compiled only | `documents/pandoc.rs` | own `--sandbox`; runs alone on Windows |
| Audio and video | built | compiled only | built | `media-worker`; ADR-076 | Windows: package check plays under Wine; Mac: bundle never run |
| A film's frames as the decoder made them (NV12, converted by the GPU) | built | not yet | not yet | `media-worker`, `ui/media.rs`; gpui 0123; ADR-180 | wgpu draws images in planes; Metal and Direct3D 11 draw none yet, so their windows say so (`Window::draws_planar_images` false) and their films cross as BGRA, as before: playing works, at the old cost |
| Text, code, Markdown, tables, books, email, comics, fonts, math, hex | built | built | built | preview plugins, `tree-sitter-worker`, `math-worker` | portable |
| Mermaid diagrams | built | not yet | not yet | `mermaid-worker` | pure Rust, but in neither package; once carried there, its words need the system's fonts as fallbacks, which only fontconfig names today (`diagram::Faces::of`) |
| A diagram copied as a picture | built | compiled only | compiled only | gpui's clipboard | Linux through gpui's 0109 (Wayland's offer compiled only, X11 checked); macOS's pasteboard and Windows' clipboard write an image in gpui as it is; the diagrams themselves wait for the helper there |
| 3D models turned in the window | built | compiled only | compiled only | gpui patch 0033; ADR-067 | Windows: its Direct3D pass ran under Wine outside gpui's renderer |
| Git state | built | built | built | `git-worker`, `plugins/git` | |
| Games of the launchers installed | built | compiled only | compiled only | `plugins/games`, `ui/games_view.rs`; ADR-184 | Steam, Heroic and Epic off Linux; Steam by its native, Flatpak and Snap folders, Heroic, Lutris, Bottles and RetroArch on Linux; not yet: GOG Galaxy, Ubisoft Connect, a Steam on Windows outside Program Files (the registry names it) |
| Maps and geotags | built | built | built | `plugins/geo`, `map-tiles` | portable |
| Printing | built | compiled only | compiled only | `platform/print.rs`; ADR-111 | Linux: portal (a stand-in in tests, GTK's by hand) |

### Processes, terminal, editors

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Terminal panel | built | built | compiled only | `plugins/terminal` | Mac: PTY tests on the runner; Windows: ConPTY never run |
| The terminal and the pane follow each other | built | built | compiled only | `terminal/tests/session.rs`; `process::working_dir`, `process::Programs` | Mac: `proc_pidinfo` runs in the session tests on the runner; PowerShell keeps its location apart from its process's folder on every system (pwsh on Linux too, seen 2026-12-14): what Skwir starts it with (a plain `-Command`) says where it is each time it waits for a line (`PSConsoleHostReadLine`, PSReadLine's, in 5.1 and 7 alike, which no prompt replaces; the prompt where PSReadLine is not loaded), in Skwir's own OSC with a key only the session knows, handed in its environment, and a number (`prompt::Told`): what it prints (a file, another shell's prompt, OSC 9;9) never moves the pane, and what the last command left in `$?` is read as it left it; where its language is constrained (an AppLocker or App Control policy) nothing is installed and the pane does not follow it; the pane following it and a `Set-Location` typed when the pane moves (Linux: pwsh 7.6 in the session tests, which `just test-all` runs with pwsh from nixpkgs; a prompt set later followed too); Windows: never run in a window; with no shell set, PowerShell, named since 2026-12-14, followed so since 2026-12-14 (compiled only: whether the system's ConPTY passes Skwir's OSC on is not seen; where it does not, the pane does not follow it; Windows PowerShell 5.1 never run); `cmd` (set by the user) is followed both ways, its folder read from its memory (under Wine too), a `cd` typed while it runs no console's program (a job holds what it starts, a build server left running on a console of its own too, which stops the terminal following until it ends; telling it apart by its console's host was tried on the Windows runner on 2026-12-15, where a program started on the test's own console was told another host, so it was taken back; Wine's job counts nothing) |
| Open a terminal here | built | compiled only | compiled only | `platform/open.rs` `terminal` | Mac: `open -a`; Windows: Windows Terminal or a console |
| Run Command… on the selection | built | compiled only | not yet | `plugins/shell` | Windows says so and hides the item (runner test) |
| Copy paths for a shell | built | built | built | `shell.copy_paths` | Windows: quoted for PowerShell and cmd alike (double quotes, single where a name holds `$` or a backtick) |
| Custom actions | built | built | compiled only | `plugins/custom-actions`; ADR-152 | tests are Unix's |
| Other file managers' actions read | built | n/a | n/a | `custom-actions/src/others.rs` | N8 |
| Edit names in `$EDITOR` (edit-as-buffer) | built | compiled only | not yet | `plugins/edit-as-buffer` | Windows says not yet (no POSIX shell reads `$EDITOR`, 2026-12-11); Mac's end-to-end test is ignored |
| Vim keys: go to folders (`g c`, `g d`…) | built | built | built | `plugins/vim`; `core/folders.rs` | `g c` is `~/.config` on Linux and a Mac, where the tools keep theirs (`xdg::tools`), Windows' `%APPDATA%` (`folders::configuration`, 2026-12-12); vim's test under Wine, and in the Mac job |
| Converters isolated | built | compiled only | not yet | `platform/sandbox.rs`; ADR-039 | bubblewrap, `sandbox-exec`, an AppContainer to come |

### Search and indexes

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Search by walking (name, type, date, size, `content:`) | built | built | built | `plugins/query` | |
| Filters, the lens, exclusions | built | built | built | `core/name_match.rs`, query plugin | portable |
| skwird's index answers a name search | built | built | compiled only | `plugins/skwird`; `skwir/tests/skwird_search.rs`; ADR-150 | Mac: a stand-in engine; tests are Unix's; no real engine asked off Linux |
| Removable drives in skwird (asked once when plugged) | built | built | compiled only | `skwird/src/volumes.rs` | stand-in engine, never a real drive |
| The system's index as a hint (plocate, Spotlight, Windows Search) | built | compiled only | compiled only | `query/plocate.rs`, `query/system_index.rs`, `tags/hints.rs` | Mac: Spotlight for tag searches and names (`mdfind -onlyin -name`); Windows: Windows Search's OLE DB provider for names (2026-12-12), answering nothing under Wine; each a hint, the walk going on, a name's asked beside it and given up on as it ends (2026-12-14); off Linux the Plugins page calls plocate missing |
| Baloo tag hints | built | n/a | n/a | `tags/hints.rs` | N9 |
| Index of contents and the harvest | built | built | built | `plugins/index`, `plugins/fulltext`; ADR-090, 091 | tests pass on both runners |
| The index's "While idle" pace | built | compiled only | built | `index/src/run.rs`; `platform/machine.rs` | Mac: the load, `IOKit`'s power source, the kernel's memory pressure; Windows: the processors' busy time, the power line, the low memory signal |
| The harvest at the lowest priority | built | compiled only | compiled only | `core/harvest.rs` `lower_this_thread` | Mac: background quality of service; Windows: the thread's background mode |
| Index while Skwir is closed | built | compiled only | compiled only | `index/src/closed.rs`, `service_entry.rs`, `idle.rs` | launchd and the Task Scheduler never ran an entry |
| Search by meaning | built | built | built | `plugins/semantic`; ADR-094 | since 2026-12-08: Wine on 12-09, the Mac and Windows runners on 2026-12-13 (AVX2's scoring on Windows') |
| Model packs fetched and checked | built | built | built | `platform/packs.rs`; ADR-093 | Windows: Wine; the Mac and Windows runners (2026-12-13) |
| Cleaners: duplicates, empty folders, stale downloads | built | built | built | `plugins/cleaners`; ADR-095 | |
| Similar pictures | built | built | compiled only | `cleaners/src/similar.rs`, `index/src/looks.rs` | since 2026-12-08; end-to-end tests are Unix's, run on the Mac runner (2026-12-13) |
| Clean Up: the cleaners in a folder's menu and Usage's toolbar (#58) | built | built | built | `cleaners/src/clean_up.rs`, `usage.rs` `ask_clean_up`; `registry::submenus::clean_up`, `MenuSource::fills` | nothing of a system's own: the menu's items are answered from memory; Usage's button shows where Usage runs (not Windows yet, its row above); seen in a window on Linux alone (2026-12-28) |
| Timeline | built | built | built | `plugins/timeline` | |

### Remote folders

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Connect to an SSH server | built | compiled only | compiled only | `remote/sshfs.rs`, `ssh_mount.rs`; ADR-077, 078 | Mac: macFUSE or FUSE-T (none on the runner); Windows: SFTP via rclone and WinFsp |
| rclone remotes mounted | built | compiled only | compiled only | `remote/rclone.rs`, `winfsp.rs`; ADR-086 | Mac: a macFUSE mount is not recognised (PLAN) |
| rclone configuration forms | built | compiled only | built | `rclone_config.rs` | Windows: rclone's own release under Wine |
| GVfs and KIO addresses | built | n/a | n/a | `remote/gvfs.rs`, `kio.rs`; ADR-081 | N10 |
| The system's own shares | n/a | compiled only | compiled only | `remote/system_shares.rs`, `platform/shares.rs` | N11. Code read, never run: Mac's SMB and NFS go to fstab (no Eject); Windows' shares the session is connected to are listed (`reach.rs` `connections`) and disconnected (`shares::disconnect_unc`) |
| Servers found nearby | built | not yet | not yet | `remote/nearby.rs`; ADR-084 | place hidden; `nearby:` says not yet |
| Where servers are kept (Skwir's or KDE's list) | built | n/a | n/a | `remote/servers.rs` | N18; Mac and Windows keep Skwir's list, the choice not offered and KDE's folder never read (2026-12-11) |
| Passwords in the keyring | built | compiled only | built | `platform/secrets.rs`; ADR-082 | Windows: Credential Manager under Wine; Keychain has no test |
| Remembered passwords listed and forgotten | built | compiled only | compiled only | `ui/remembered.rs`, `core/remembered.rs`, `platform/secrets.rs` `names`; ADR-172, 16 | Settings › Privacy, named as the keyring names them: Linux the Secret Service's labels (Unlock Keyring where it is locked); Mac the Keychain's label (set from now on: one kept before is unnamed); Windows the credential's comment; Forget asks first everywhere |
| A touchscreen: a tap clicks, two open, a finger scrolls, a long press opens the menu, a finger drags a slider, a divider or the window by its title bar | built | n/a (no touchscreens) | compiled only | gpui 0121, 0122, 0124, 0125 | gpui's recognizer, fed by Wayland's `wl_touch`, XInput 2.2 and Windows' `WM_POINTER`; a long press no element claims is a right click, before a tooltip; sliders, dividers and the title bar take a finger's drag as the pointer's (`touch_drags`); not yet by touch: a band drawn over files, files or tabs dragged, a window resized by its edge, a zoomed picture moved both ways at once (one way at a time); X11's window opened with touch selected (Xvfb), no touchscreen here to try it |
| A pinch zooms (views, pictures, pages, text, the map, a 3D model) | built | compiled only | compiled only | `elements::zoom_wheel`, `reader_scroll::PinchTurn`, `elements::map`, `elements::model`; gpui 0120 | gpui reports a touchpad's pinch on each system (Wayland's and XInput's gestures, macOS's magnify, Windows' Direct Manipulation); tried by a test's events only, no touchpad here |
| A folder is shown by pictures from inside it (the grid) | built | compiled only | compiled only | `thumbnails::covers`, `Shell::thumb_or_cover`, `stand_ins` | the folder read through `fs::Dir`, its pictures made by each system's own providers; a folder's own icon kept where ADR-156 reads one (Linux's `.directory`; macOS's and Windows' own icons not read yet, so a cover may stand for them there) |
| A search's hit says where its words matched in a document, opened there | built | compiled only | compiled only | `fields::Matched`, `FieldProvider::parts`, `Detail::Matched` | the same matcher on every system; the pages are those each system's readers of the text give (ADR-178) |
| Archives found by the tags of their pages, opened there | built | compiled only | compiled only | `keys::PART_TAGS`, `platform/archive/tags.rs`, `notes::MemberNotes` | read by the archive helper each system has (ADR-186) |
| Secrets kept from swap and core dumps | built | compiled only | compiled only | `core/secrets.rs`; ADR-176 | memsafe: `mlock` and `mprotect` (Linux also leaves them out of core dumps and wipes them in a child), `VirtualLock` and `VirtualProtect` on Windows; a page refused kept on the heap, wiped; Apple silicon's 16 KiB pages not tried |
| Passwords asked through Skwir (askpass) | built | built | built | `platform/askpass.rs` | Mac: the socket's tests only |
| A server that stops answering holds only its lane | built | compiled only | compiled only | `core/fs/reach.rs` | Windows: `GetDriveTypeW` tested; `share_of` tested under Wine for a share's path in either case, a mapped drive's share from the table's own connections, never asked at a lookup |
| Disconnect (Eject) a remote | built | compiled only | compiled only | `remote/mounter.rs`, `remote/system_shares.rs` | Windows: rclone's mounts, and the session's shares (`WNetCancelConnection2W`, never run) |
| Connect at login | built | compiled only | compiled only | `remote/login.rs`, `service_entry.rs`; ADR-087 | entry files tested everywhere; `launchctl` and `schtasks` never run |
| Network mounts other programs made, listed | built | compiled only | compiled only | `reach.rs` (`connections`), `remote/system_shares.rs` | Windows: the session's connected shares (`WNetOpenEnumW`, on a thread of its own as the table is read), a mapped drive known by its share |
| Copies within one rclone mount done on the server | built | compiled only | compiled only | `remote/rclone_copy.rs` | Windows: rclone's remote control on its loopback port (`uploads::control_of`) |
| Set Up Key Login | built | compiled only | compiled only | `remote/keys.rs` | |
| Servers read again when another program changes them | built | built | built | `remote/sources.rs` | |
| Phones and cameras (MTP, gPhoto2, AFC) | built | not yet | not yet | `remote/gvfs_devices`; ADR-096 | hidden, gap recorded |
| A phone KDE's kmtpd holds | built | n/a | n/a | `kmtp-worker`; ADR-097 | N12 |

### The window and the desktop

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Side-by-side folder groups in the grid | not yet | built | not yet | `ui/src/elements/uniform_grid.rs`, `ui/src/views/grid.rs` | Small groups may share a row. Each keeps its own heading and fold control. |
| The window opens and draws | built | built | compiled only | `ui/src/lib.rs`; gpui patches 0034, 0035 | Mac: `macos-reveal.yml` (a native build; the release app made on Linux never ran); Windows: Wine draws none |
| Title bar drawn by Skwir | built | compiled only | compiled only | `ui/src/title_bar.rs`; ADR-138 | the default there is the system's bar |
| The sidebar and the preview over the files (#87) | built | compiled only | compiled only | `ui/src/panel_layout.rs`, `ui/src/shell/panels.rs` | portable; looked at on Linux alone |
| Colors from the desktop, followed | built | compiled only | built | `platform/desktop_style.rs`; ADR-071 | Windows: read on the runner and Wine, followed under Wine |
| Colors a desktop writes for its applications (`desktop-colors.toml`) | built | n/a | n/a | `platform/desktop_colors.rs`; ADR-071, `docs/desktop-colors.md` | a shell drawn over a compositor (Mandara) writes it in the session's runtime folder; macOS's and Windows' colors are the system's (the row above), which no shell replaces |
| Interface font and text size from the desktop | built | compiled only | built | `desktop_style.rs`; ADR-117 | |
| Font lists: Latin and monospace families | built | compiled only | built | `platform/fonts.rs` | Mac: Core Text's families, by their character sets and monospace trait; Windows: DirectWrite's |
| A folder's names' fonts ready before it is shown | built | n/a | n/a | `core/glyphs.rs`, `location::EventSink`; gpui 0104; ADR-120, 9 | N19; Linux: the characters no font read draws, of the names and their metadata's texts, have their languages ranked (in rounds, as many at once as the cores but one) and their fonts read on a worker before the names are passed on (a few bringing no character new pass at once), a preview's text on the worker reading it (core's tests with a stand-in; gpui's with fontconfig and fonts of their own) |
| Languages and formats from the system | built | compiled only | built | `platform/locale.rs`; ADR-139 | |
| 12- or 24-hour clock | built | compiled only | built | `desktop_style.rs`, `windows.rs` | Windows: following a change compiled only |
| First weekday from the locale | built | compiled only | built | `platform/calendar.rs` | |
| Right-to-left text | built | compiled only | compiled only | gpui patches 0069, 0070, 0084 | |
| Standard shortcuts (Cmd on a Mac) | built | built | built | `ui/src/keymap.rs` | tables only, never pressed |
| A text field's keys as the system's | built | compiled only | built | `ui/src/input.rs`; issue #38 | Mac table since 2026-12-09 |
| Option as a Mac's drag copy modifier | n/a | compiled only | n/a | `ui/src/dnd.rs` | N13 |
| Shortcuts on layouts without Latin letters | built | compiled only | compiled only | gpui patch 0076 | gpui's own naming off Linux |
| Drag files out to other programs | built | compiled only | compiled only | gpui patches 0001, 0092, 0102 | Linux: Wayland only, X11 hands none out (silent); Windows: an OLE drag source of the files' list and their paths as text, offered to copy (0102, 2026-12-12; its source's test under Wine) |
| Drop files from other programs | built | compiled only | compiled only | `ui/src/dnd.rs` | |
| Promised drops (Ark, file promises, virtual files) | built | compiled only | compiled only | gpui 0093–0096; ADR-161 | Windows: the writer ran under Wine |
| Files on the system clipboard | built | built | built | `ui/src/clipboard.rs`; gpui 0024, 0099, 0100, 0105, 0107; ADR-062 | Another application's cut Skwir moved is emptied from the clipboard while it holds it still (Linux, Windows; 2026-12-14; a Mac says no cut); Windows: a cut pasted ends both ways ("Paste Succeeded", 2026-12-12), and one pasted by copying it for Skwir to delete has its originals removed by Skwir, only what the cut held as it was made, read then on a worker (nothing where the paste ended first; no time compared with a clock, so FAT and a server's clock are alike, 2026-12-14), the program hearing it with a window up or none, the command Windows' alone and no agent's or script's (delete-on-paste, 2026-12-14; Linux's file managers move a cut themselves, a Mac's pasteboard says no cut: decision 7); gpui's round trip under Wine, which tells no other application, and on the Windows runner (2026-12-13), Explorer untried; Mac: gpui's pasteboard tests on the runner (2026-12-13), on a pasteboard of their own, names kept byte for byte (Foundation's path conversions decompose them), Finder untried; files have no Cut there, as in Finder: Move Item Here (Option+Cmd+V) moves what was copied, Skwir's or Finder's, and Paste copies (2026-12-14, ADR-062, 7; compiled only, its tests run on the Mac runner); Skwir's copy moved or renamed by a plan of the window, applied whole, is written on the pasteboard again where it went while the pasteboard holds it, as Finder's references follow their files (compiled only); 100,000 files took 5 to 6 s to copy there, on the window's thread, and another process 10 s to paste them (gpui 0105, ADR-062, 9; promised URLs tried and dropped, not pasted within 300 s) |
| A picture or a text pasted as a new file | built | compiled only | compiled only | `ui/src/clipboard.rs`; gpui 0126; ADR-062, 10 | Linux: on Wayland and on X11 (through Xwayland), pictures of 6 MB byte for byte; Mac and Windows: the paste and its step are the same code, compiled and linted for both (2026-12-31), its tests run under Wine, the trash's Undo aside; a Mac's pasteboard is read on the main thread, text first; Windows' read off it, text first, the picture asked for only where there is none |
| Screen kept awake (slideshow, film) | built | compiled only | compiled only | gpui patches 0023, 0101 | Mac: an activity of the process keeping the display on (0101, 2026-12-12); Windows: a power request of the window's (0023, 2026-12-14); both say why, in the user's words |
| Screen reader | built | compiled only | compiled only | AccessKit in gpui | |
| Several windows | built | compiled only | compiled only | `ui/src/finishing.rs`; ADR-122 | Mac: `macos-reveal` opens them, unchecked |
| Window placement remembered | built | compiled only | compiled only | gpui patch 0051 | Linux: X11 (Wayland keeps size only) |
| Show in folder for other programs | built | built | not yet | `platform/file_manager.rs`; ADR-140 | Mac: 11 cases on GitHub's runner; Windows: `--file-manager` says not yet |
| Other programs' Open and Save dialogs | built | n/a | n/a | `platform/chooser.rs`; ADR-141 | N14 |
| A second launch hands over to the running Skwir | built | built | built | `platform/handover.rs` | Windows: the pipe only, no window opened from it |
| Desktop notices | built | compiled only | compiled only | `platform/desktop/` | |
| Work finishing after the window closes | built | compiled only | built | `desktop/mod.rs`; ADR-115 | Windows: tray icon, session end and sleep held (runner) |
| Media keys | built | not yet | not yet | `plugins/mpris` | registered on the free desktops only |
| The shelf shared with the desktop's | built | n/a | n/a | `plugins/shelf/src/desktop.rs`; ADR-185 | where the desktop serves `sh.mandara.Shelf1`; the shelf itself is portable code. macOS and Windows have no such shelf (N20) |
| Menu bar | n/a | compiled only | n/a | `ui/menu_bar.rs` | N15; Finder's layout (Skwir, File, Edit, View, Go, Window, Help), each item a command of the window with its key, by its topic (ADR-100), 2026-12-12; 2026-12-14: called as F1 calls its action (its arguments' form), the winning key shown, keys that move or type and a mode's own left out; chosen by its key, run only where the key would run it, clicked, where the window is (gpui's 0106 tells them apart); a chord with Cmd stays the window's in the terminal (the layout and those tests on Linux); an item that cannot act now dimmed, by its keys' conditions on the active pane, as Skwir's own menus leave it out (gpui's 0108, `keymap::acts_on_the_pane` tested on Linux) |
| Metered connections respected | compiled only | compiled only | compiled only | `platform/network.rs` | Linux: no recorded call to a real portal; Mac: `nw_path_monitor`'s expensive or constrained path; Windows: the network list's cost |
| Proxies from the variables (`https_proxy`…) | built | compiled only | built | `platform/http/proxy.rs`; ADR-142 | tested through a local proxy, on Linux and under Wine |
| Proxies from the system's settings | compiled only | compiled only | compiled only | `platform/http/proxy.rs`; ADR-142 (2026-12-14) | Linux: the desktop's portal, its answers read in tests, never a real one asked; Mac: hyper-util's reading of the dynamic store, the HTTP and HTTPS proxies alone (no exceptions, no SOCKS); Windows: the Internet settings read by Skwir, both forms of `ProxyServer` and the exceptions parsed in Linux's tests, the registry never set; no configuration script (PAC) nor one the network offers (WPAD) on a Mac or Windows |

### Agents, scripts and plugins from outside

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Agents and scripts reach the window | built | built | built | `plugins/control/src/channel.rs`; ADR-043 | Windows: the pipe the user's alone, its client checking the server's account (2026-12-11; Wine keeps no accounts apart) |
| `skwir cmd` and `skwir mcp` | built | built | compiled only | `skwir/src/cli.rs`, `control/src/client.rs` | Mac: `skwir mcp`'s bridge compiled only |
| Plugins from outside: discovery, Plugins page | built | built | built | `crates/extend` | |
| WebAssembly modules | built | built | compiled only | `extend/tests/modules.rs`; ADR-046 | `cfg(not(windows))`: Wasmtime's tests do not run under Wine |
| Plugins that run as programs | built | compiled only | not yet | `sandbox::plugin`; ADR-045 | Windows says so in the converter's words |
| Where plugins and model packs are kept | built | compiled only | compiled only | `core/folders.rs` `installed`, `grammars`; `extend/src/lib.rs` `folders`, `platform/packs.rs`, `geo/places.rs` `installed` | The system's folder (a Mac's Application Support, Windows' local application data), the map's places file and the grammars' folder too, the user's repositories and `languages.toml` (Windows' in the roaming `%APPDATA%\skwir` until 0.9.3, moved from likewise); 0.9.3's `~/.local/share/skwir` moved from at each start, before plugins are looked for (`skwir::at_start`, 2026-12-12), what stays named in a notice whose Show opens its folder (on standard error without a window), what is in use said to move at the next start, which moves it (on Windows a refusal of access only where the item's own open to be deleted finds it held: a refusal that lasts is said unmoved), the grammars moved name by name like the rest, nothing removed, what stays said (2026-12-14); the move tested on Linux and under Wine, its tests on the Mac runner too |

### Updates and packaging

| Feature | Linux | macOS | Windows | Where | Note |
| --- | --- | --- | --- | --- | --- |
| Daily check for a new version, What's new | built | built | built | `plugins/updates`, `platform/channel.rs`; ADR-142 | none for a copy Homebrew or a Linux package manager updates |
| Updated while it ran: a restart finishes it | built | compiled only | compiled only | `platform/process.rs` `updated_to`, `started_program`, `plugins/updates`, `ui.restart`; ADR-142 | Restart starts the program's file again, the windows and tabs kept for that start alone; the program's place taken by another build (a package manager, an installer, an `AppImage`'s image replaced, Homebrew replacing the app, its link followed); its version asked `--version`, a Mac's app's read from its `Info.plist` (a program just downloaded is not run unasked); tried on Xvfb. Windows' installer closes Skwir before it replaces it; a Nix profile's program never changes place, so its update is not seen |
| Patches for copies others update | built | n/a | n/a | `crates/delta`, `tools/release/patches.py`; ADR-169 | Linux's tarball alone: the Mac app and Windows' installer are updated by their own means |
| Linux packages (deb, rpm, AUR, AppImage, Nix) | built | n/a | n/a | `packages.yml`, `tools/package` | N16 |
| Linux on arm64: AppImage and tarball | built | n/a | n/a | `tools/package/appimage/aarch64/`, `foreign.py`, `packages.yml` `appimage-aarch64`; ADR-171 | cross-built here, tried on GitHub's `ubuntu-22.04-arm` runners (check.py, passed 2026-12-21: helpers, PDFs, pictures, a film, operations, the window); never with a GPU, nor on an arm64 machine of ours; no `.deb`, `.rpm` or `skwir-bin` for arm64 yet; skwird carried once its release publishes arm64 |
| Windows zip and installer | n/a | n/a | built | `tools/package/windows.sh`, `windows-check.sh`; ADR-074 | Wine: installs, answers, removes; never on Windows |
| macOS app, disk image, Homebrew cask | n/a | compiled only | n/a | `tools/package/macos.sh`, `macos-check.sh`; ADR-075 | the cask job installs it on a runner and starts nothing |

### Footnotes (n/a)

- N1. Linux and macOS have no drive letters or UNC paths.
- N2. Windows keeps no named pipes in folders.
- N3. On Windows every copy is the system's (`CopyFileExW`), which decides what becomes of holes.
- N4. Windows keeps no attributes Skwir uses (`xattr::kept_in` answers no). Notes go beside the file (next row).
- N5. Windows mounts every drive itself, with a letter.
- N6. Only a Mac shows folders as packages (applications, `.rtfd`).
- N7. Explorer cannot be replaced for the shell's own folders (PORTING 7).
- N8. Dolphin's, Nautilus's and Nemo's actions live in freedesktop folders. Finder's Quick Actions and Explorer's verbs would be features of their own.
- N9. Baloo is KDE's index.
- N10. GVfs and kio-fuse are Linux desktops' daemons. Off Linux they are listed as "on Linux only", not in not-yet words.
- N11. Linux mounts shares with sshfs, GVfs, KIO, rclone or fstab: no system connector is needed.
- N12. kmtpd is KDE's. The helper's `--probe` says so off Linux.
- N13. Ctrl is the copy modifier on Linux and Windows. Only a Mac uses Option.
- N14. NSOpenPanel and Windows' common item dialog cannot be replaced by another application. `--portal` says not yet and the Settings row is hidden.
- N15. Only a Mac has a global menu bar.
- N16. Each system's packages are its own rows.
- N17. Only a Linux desktop shares a thumbnail cache between programs (freedesktop's). A Mac's and Windows' own thumbnails are the system's, cached by it.
- N18. KDE's network folders are its desktop's, on Linux.
- N19. Core Text and DirectWrite find a character's font themselves as a line is laid out: nothing ranks fonts for a language there. What a first line in a script costs there was not measured.
- N20. A shelf of the desktop's own is some Linux desktops'. Neither system has one, nor a session bus to ask.

### Summary

Rows: 209 (counted 2026-12-31).

| State | Linux | macOS | Windows |
| --- | --- | --- | --- |
| built | 195 | 73 | 73 |
| compiled only | 2 | 107 | 84 |
| not yet | 1 | 9 | 25 |
| missing (silent) | 0 | 1 | 1 |
| n/a | 8 | 16 | 23 |

What separates each system from parity:

- **macOS:** 118 rows are not built. Of those, 107 are compiled only: they need a Mac, or a test on GitHub's Mac runner.
- **Windows:** 110 rows are not built. Of those, 83 are compiled only, and most need a window that draws.

The rows built 2026-12-12 (STATUS-LOG) closed every silent cell; built off Linux, most are compiled only until GitHub's runners run them. The full workflow ran every test of the default members on both runners on 2026-12-13 (run 49082777997): the cells whose tests exercise the system's own code there are built since.

### Missing (silent)

**Linux (0).** Two Linux cells are partial though rated built: dragging files out works on Wayland only (X11 hands none out, unsaid), and the window's placement is remembered on X11 only. Metered connections and proxies from the system's settings are the two Linux rows compiled only.

**macOS (1).** What a copy cut short by a crash left stays.

**Windows (1).** What a copy cut short by a crash left stays.

### Cells to confirm

- **Built versus compiled only for portable code.** I rated portable code built where its tests run on the runners. Some of those tests pass by skipping when a tool is missing (rclone, pandoc, zoxide, `sandbox-exec`'s availability), so a few built cells may be weaker than they look.
- **Work since the last whole run.** The last whole run on all systems was 0b042e45 (2026-12-06). Mac cells for code changed since then rest on tests that have not run there yet: the keymap of ADR-164 ran on 7cd73882; Open With's listing ran on 1bab3cb8 (2026-12-11), with the rest of that run not yet read into these cells.
- **Mac hidden flag and birth time.** The stat reading them runs in every Mac test, but no test checks either, so I rated them compiled only.
- **Helpers not carried off Linux** (HEIC, Poppler, MuPDF, Mermaid). Rated not yet: Settings says the helper is not found, which is not the not-yet words. A user may take that to mean "install it".
- **Windows' Show in folder and default file manager.** Rated not yet (said) and n/a. ADR-140 calls the first "not attempted", and Explorer's own verbs cannot be replaced.
- **Swap on Windows.** Rated not yet. It is refused by design, with words of its own that do not say "yet".
- **Phones off Linux.** Rated not yet because the gap is recorded and the place hidden. A typed `mtp://` gives "Linux only" reasons, not not-yet words. Windows' Portable Devices are no folders.
- **The system's shares.** The Mac fstab capture and Windows' shares listed and disconnected come from reading the code. Neither ran.
- **Finder tags on Windows.** Rated compiled only. I did not confirm whether the AppleDouble reader takes Finder tags from a Mac's `._` files there.
- **Run on Windows.** `program::of_reader` knows no PE executable, and `is_executable` is true for any file. Whether Run on a `.exe` works was not traced.
- **3D models on Windows.** Rated compiled only, though the Direct3D pass ran under Wine outside the window.
- **Metered connections on Linux.** Rated compiled only: no recorded call against a real portal, though released copies make it.
- **Write-through on Windows.** Rated compiled only rather than missing: Windows' own quick-removal policy writes such drives through, and Skwir flushes each copy, untested.
- **A drive plugged in on Windows.** Rated compiled only: traced 2026-12-12, the volumes' broadcast tells the mount table, whose followers the sidebar is among, a network drive too; never with a real drive.

## Where each system's code goes

- `core/src/fs/dir.rs`: a folder held open, listed and stat-ed by name
  (`Dir`). Unix: a descriptor (getdents on Linux, readdir on macOS).
  Windows: one shared handle, listed through the IDs its records carry
  (`fs/win.rs`, ADR-036).
- `core/src/fs/stat.rs`: `stat_at` per system (statx on Linux, fstatat on
  macOS, a handle's records on Windows); `id_of`, `identity` and `changed`
  for a path whose metadata is in hand.
- `core/src/fs/win.rs`: Windows' file calls; the one core module allowed
  `unsafe` for them.
- `core/src/fs/xattr.rs`: extended attributes. Windows answers as a volume
  that keeps none (true). macOS uses the Linux names (`user.*`), which is
  wrong (section 5).
- `core/src/op/sys.rs`: what operations ask of the system.
- `core/src/os_path.rs`: names from bytes (`from_bytes`, `from_bytes_ref`),
  exact on Unix and on Windows (WTF-8).
- `core/src/system.rs`: the system's name and `not_yet`.
- `just test-windows` (`tools/cross/test-windows.sh`): the Windows build's
  tests under Wine, every crate's in turn given no arguments
  (`test-windows-each.sh`), and in `release-check` since 2026-11-24
  (ADR-053). A test needing what Wine lacks says so and passes
  (`under_wine`, core's tests). Wine keeps its fonts outside the prefix:
  the harness puts its TrueType faces in the prefix's Fonts folder, where
  Windows keeps them and printing reads them. What a run puts in the
  prefix and the target folder goes in place by a rename, only when it
  changed, as several runs share them.

## 1. Identity and metadata

Done (step B):

- Identity, listing and stat on Windows (ADR-036); `identity` and `changed`
  read by path there.
- macOS birth time.
- Hidden by the system's mark (`Entry::hidden`): Windows' attribute from the
  listing and a stat, a Mac's `UF_HIDDEN` from a stat. `fs::is_hidden` for
  `read_dir` walks reads Windows' attribute only.
- Core's tests compiled for Windows pass under Wine (166, 2026-10-05).

Left:

- Wine has no 128-bit directory records: the 64-bit fallback ran, the
  128-bit path and its folding did not (ADR-036, 5b).
- Windows: a stat opens the file, so hydrating 100,000 rows costs 100,000
  opens. The listing's records already carry size and times, unused.
- A search batches a folder's files per walking thread (`query`
  `Deferred`). Under Wine, where stats are slow, 100 files of one folder
  reached the metadata providers in 12 calls instead of at most 10
  (`tags_are_matched_in_batches_per_folder` skips there). Check on Windows;
  sharing batches between threads would fix it.
- `op/entry_ref.rs` `find_in_parent`: on Windows every entry of the folder
  is a candidate (`std`'s listing has no ID).
- Usage (`usage/worker.rs` `meta`): Unix only; **(n)** "Disk usage"
  elsewhere (`Scanner::list_root`). Windows needs allocation sizes and link
  counts from a handle.
- `platform/src/users.rs` **(c)**: `/etc/passwd`, `/etc/group`, on a Mac
  Directory Services' local node (`dscl . -list /Users UniqueID`, the
  files where it does not answer), `users::mode`; shown in `ui/properties.rs`, loaded in `ui/shell.rs`. Windows
  entries carry no mode or owner (`keys::MODE`, `UID`, `GID` unset), and
  Properties omits those rows (step E: owners by SID).
- `platform/src/access.rs` **(c)**: POSIX ACLs, capabilities, SELinux.
- `core/src/op/access.rs` **(c)**: on Windows `set_access` sets the
  read-only attribute (the owner's write bit) and refuses a group; with
  no mode on Windows entries, Properties offers neither (ADR-058), so
  the words `set_access.describe` says of the attribute
  (`said_on_windows`, ADR-137) reach only an agent for now. It
  changes an item by its path, checked to be the item stat-ed and no
  link just before (`op::sys::access::Held`): a link put there between
  the two is followed, where Unix holds the item itself.
  `fs::count` counts each name of a file of several there (`std` gives
  no link count), and `stat::flags` reads compressed, encrypted and
  read-only from the attributes.
- Hidden by name alone **(c)**: `query/plocate.rs`, `tags/index.rs`,
  `tags/count.rs`; on macOS the `read_dir` walks (`fs::is_hidden`).

## 2. Paths

Done (step B):

- Windows' name rules (`op::valid_file_name`).
- `PATHEXT` (`os_path::find_program`).
- Canonical paths without `\\?\` (`os_path::canonical`, every caller but
  Linux's device code).
- The home folder read one way (`os_path::home`; `~\` on Windows).
- `file:///C:/` and `file://server/share` URIs (`platform/uri.rs`, also used
  by the SQLite readers).
- A drive and its root as one trail segment (`ui/address.rs`).

Left:

- `core/src/os_path.rs`: on Windows, bytes that are not WTF-8 are replaced
  (WTF-8 itself is exact). `is_executable` is true for any file off Unix
  **(c)**.
- `"/"` as a fallback: `ui/terminal.rs`, `places/lib.rs`,
  `platform/apps.rs`, `op/builtin.rs` (several), `op/order.rs`.

## 3. Operations (`core/src/op/sys.rs`, `builtin.rs`)

Done (step C):

- Windows: rename without replacing (`MoveFileExW`, under Wine). A swap is
  refused as a conflict, since Windows cannot exchange two names in one
  step; bulk renames park a name instead.
- A copy made by the system where it keeps more than the bytes
  (`copy_whole`):
  - Windows: `CopyFileExW`, with progress, Cancel and alternate streams (a
    download's mark). Under Wine, except the streams, which Wine lacks.
  - macOS: `clonefile` when attributes are kept (compiled only).
- macOS keeps every attribute a copy should, Finder's included, except two
  the system sets (compiled only).
- macOS copies pipes with `mkfifo` (compiled only).

Left:

- macOS rename without replacing and swap (`renameatx_np`): run by the
  operations' Unix tests on GitHub's Mac runner.
- Write-through (`Pace`, `sys::write_range`, `Dir::sync_volume`) is built
  on a Mac (compiled only), onto a volume `fs::volume::is_removable` calls
  so (section 6); Windows writes a removable drive through itself and
  Skwir flushes each copy as it closes (`sys::flushed_as_closed`).
  - Linux hands the drive each window of bytes (`sync_file_range`), waits
    for it a window later, and writes the volume out (`syncfs`) once per
    plan and where moves wait to remove their originals.
  - Constraint: committing a volume or flushing a drive's cache costs about
    the same however little was written. On Linux, `syncfs` every few MiB
    held a copy onto a USB hard drive to 7 MiB/s where the drive takes 80.
    So neither `F_FULLFSYNC` nor `FlushFileBuffers` may be paid per window
    or per file.
  - Windows: `CopyFileExW`, then `FlushFileBuffers` on the copy's own
    handle as it ends, and on each folder of it before a move removes
    its original (`flush_names`), onto a drive `GetDriveTypeW` calls
    removable. To check: whether that writes the other files' names out
    on FAT and exFAT.
  - macOS: a file synced (`fsync`) once the drive holds its next range;
    the volume written out whole once per plan (`fsync_volume_np`,
    waited for), then the drive's cache once (`F_FULLFSYNC`).
  - Neither measured on a USB hard drive.
- Links copied (`symlink_like`): Windows makes a folder link as a folder
  link; it needs a privilege. Untested.
- Windows: the staging folder keeps the access it inherits; read-only is
  the only permission opened and restored (`opened_to_owner`).
- The property tests (`apply_then_undo_restores_the_tree`) skip under Wine,
  whose shell does not trash what an undone copy trashes.
- `platform/file.rs` `rewrite` **(c)**.

## 4. Trash

Done (step D):

- One module, `core/src/op/records.rs`, knows where a trash keeps an item
  and what it records: freedesktop's `files/x` and `info/x.trashinfo`;
  Windows' Recycle Bin `$R` item and `$I` record (both record versions,
  parsed on Linux from fixtures).
- `in_trash`, `trash_info_of`, restoring a part, and taking a file out and
  putting it back read either. A plan keeps a record as bytes (a freedesktop
  record serializes as text, as before).
- The platform lists each local drive's bin for the user's SID
  (`platform/windows.rs`, `trash::trashes`), so `trash:` shows it.
- Trashing and restoring a whole item go through the `trash` crate (the
  shell on Windows).

Left:

- Under Wine none of the Windows side runs: Wine's Recycle Bin is the
  freedesktop trash and its shell does not trash (trash tests skip there).
  On GitHub's Windows runner trashing and its undo run (they found the
  `$I` record fix of 2026-12-02); the record format and the listing ran on
  Linux, on fixtures.
- macOS: `trashItemAtURL` trashes an item (`op/sys.rs` `trash_item`) and
  Skwir marks it with where it came from; undo keeps the resulting path
  (`Restore::item`, companions in `Restore::landed`) and moves them back
  (compiled only). `trash:` lists Finder's trashes (ADR-165,
  `op/mac_trash.rs`): where an item came from is Skwir's mark, else
  Finder's record in the trash's `.DS_Store`, read only; refused (no Full
  Disk Access), the place says so and opens that page of System Settings.
  Restore moves the item back; Empty Trash deletes the items itself,
  locked ones unlocked once said and refused, what only an administrator
  may remove left for Finder. A
  `Restore` naming its path alone (an agent's plan) finds the item in the
  plan's own listing (`mac_trash::Listed`, as Linux's `trash_list`). All
  compiled only; the readers and the listing tested on Linux.
- Windows: the `trash` crate does not say which `$I` record it wrote, so
  undoing a trash restores the latest item from the path, not its own
  (Linux names its record, ADR-054). A replace undone (a name taken,
  "Replace") then brings back the copy it just put in the trash; the
  original stays there. Finding the record after trashing (the newest from
  the path) would fix it.

## 5. Attributes and notes stores

- `core/metadata.rs` `user.xdg.tags`, `tags/xdg.rs` (Dolphin's names): macOS
  attributes have no `user.` namespace **(c)**.
- `tags/finder.rs` **(c)**: Finder tags as Linux sees them; the native name
  is already under `cfg(target_os = "macos")`.
- `tags/appledouble.rs`, `core/companions.rs`: `._` files.
  `platform/filesystem.rs` `statfs` magic is Linux's: elsewhere it names
  no volume where a Mac's `._` files are read, and change times are
  never trusted **(u)**.
- On macOS a `._x` is the system's where its volume keeps attributes in
  `._` files (`companions::system_keeps_attributes`, `xattr::native_in`,
  ADR-028 amended 2026-11-29): on FAT and exFAT the kernel renames and
  removes it with its file, so Skwir carries it only on a local APFS or
  HFS+ disk (a file another system left there) or where macOS refuses
  them. Its tests copy, rename and delete on a FAT image
  `hdiutil` mounts and on the Mac's own disk
  (`core/tests/macos_apple_double.rs`), run by the full workflow's macOS
  job since 2026-12-03.
- Windows refuses every attribute (`xattr::kept_in` answers no for every
  folder), so AppleDouble applies on every volume: an edit goes to the
  store the folder already uses, else a `._` file, with Windows' hidden
  mark (`fs::hidden`). Run under Wine (2026-11-08); not on Windows.
- xmp, tagspaces, name-tags: portable.

## 6. Volumes, places, bookmarks (step F)

Done:

- Windows: devices are the local drives, fixed and removable (never a
  network drive or a disc, which can hang the caller), each with label,
  letter, filesystem, removable flag and free space (`platform/windows.rs`,
  under Wine).
- macOS: the root and the volumes under `/Volumes` the Finder shows
  (`getmntinfo`, compiled only), each drawn removable by its disk's bus
  and medium (`fs::volume::device_removable`), as Linux and Windows draw
  theirs.
- The user's folders are the system's off Linux (Windows' known folders,
  asked unverified; a Mac's by `dirs`), under Wine.
- Encrypted volumes (ADR-088), compiled only. macOS: the APFS volumes
  `diskutil apfs list -plist` says are locked are listed, unlocked with
  the passphrase on `diskutil apfs unlockVolume`'s input, remembered in
  the Keychain (the parser tested everywhere). Windows: a drive BitLocker
  keeps locked is told by `FVE_E_LOCKED_VOLUME` and opened through
  Explorer's Unlock Drive verb (`unlock-bde`), Windows' own dialog, which
  remembers; Wine has no BitLocker (its drives are never locked, tested).

Left:

- Eject and mount off Linux **(n)**: no command (DiskArbitration,
  `IOCTL_STORAGE_EJECT_MEDIA`); `Mount::udisks` is false there. A Mac's
  APFS volume unlocked is mounted by `diskutil`; only locked ones are
  listed unmounted.
- Whether `diskutil apfs unlockVolume` runs from Skwir's window without
  Full Disk Access, and whether `bdeunlock.exe` shows on Windows Home
  **(u)**: untried (ADR-088).
- Removable drives off Linux (`fs::volume::is_removable`, compiled
  only), by Linux's rule since 2026-12-14 (USB, FireWire, a card's slot,
  or a medium that comes out; no Thunderbolt drive): a Mac asks
  DiskArbitration for the bus of the disk the volume is mounted from
  (whether an APFS volume's names its physical disk's is for the Mac
  runner to say: the rule's test runs there); Windows asks the disk's
  storage driver for the bus of a drive it calls fixed, by the volume
  mounted at its letter or in a folder of another drive, so a USB hard
  drive Windows calls fixed is flushed as its copies close, let go of
  when asked, asked about once when plugged and drawn removable in the
  sidebar, as on a Mac and Linux. Where a path's drive is mounted is
  found among the mounts listed once in five seconds, never by a walk of
  its folders per file. Both systems' answers can wait on a daemon or a
  driver, so the sidebar's are asked on its worker and drawn once found
  (under Wine the rule's numbers, its mount manager's list, and a path
  found among mounts a test gives are tried: Wine mounts no drive in a
  folder). Windows' default policy for external drives (quick removal)
  already keeps their writes out of its cache. How each writes through:
  section 3.
- Bookmarks off Linux **(c)**: Finder's favorites (read-only) and
  Windows' Quick Access (pinned and unpinned) are read on a thread of
  their own, which nothing waits for; a pin or an unpin is waited for
  five seconds at most. Neither is tried on its system: Wine has no
  Quick Access.
- `plugins/places` watches `/dev/disk/by-uuid` and `/run/media/$USER`
  **(c)**, absent elsewhere. On Windows the panes follow a drive plugged in
  or let go of (`WM_DEVICECHANGE`, `platform/devices.rs`), but the sidebar
  lists it only at its next rescan.
- Linux's own: `core/fs/volume.rs` (sysfs, mountinfo),
  `platform/places.rs` (udev, `lsblk`, udisks on the system bus,
  `flush`'s `syncfs`).
- `vim/lib.rs` **(c)**. The Recent place reads each system's list
  (`platform/recent.rs`, `used`): `recently-used.xbel` on Linux,
  Spotlight's last used dates on a Mac (compiled only), the shell's
  Recent folder on Windows (its shortcuts read under Wine). Each says
  where its list comes from when it is empty; a list it could not read
  (Spotlight slow to answer, the shell not answering, the file unreadable)
  leaves what the place listed, the error said beside it.
- Remote folders (ADR-077): `fs::reach` reads `getfsstat`'s `MNT_LOCAL`
  on a Mac and a share's path or a mapped drive (`GetDriveTypeW`) on
  Windows, compiled only. The system's own shares are a connector
  (`remote::system_shares`, first off Linux; `skwir_platform::shares`):
  Windows' SMB and WebDAV (through its WebClient) by their UNC path,
  connected with `WNetAddConnection2W`; macOS's SMB, AFP, NFS and WebDAV
  mounted by NetFS under `/Volumes`; their addresses' parsing tried under
  Wine, the calls compiled only. sshfs needs a FUSE: on macOS macFUSE or
  FUSE-T (looked for; mount points in the user's own temporary folder,
  macOS having no runtime folder). A Mac's mount table names no FUSE
  mount by its program: Skwir's own sshfs mounts are known by its record
  of them, the user's by an sshfs `ps` lists with the mount's source and
  point (`ssh_mount::started_by_user`), so rsync and sftp reach them (ADR-078,
  17), Homebrew's rsync tried after the system's openrsync, which refuses
  Skwir's options (`os_path::find_programs`); compiled only, as GitHub's
  runner has no macFUSE. rclone mounts with one where there,
  else through `rclone nfsmount` (its NFS server, the system's mount),
  compiled only. On Windows rclone mounts through WinFsp (ADR-086) in a
  folder of Skwir's local application data (`%LOCALAPPDATA%\skwir\remote`,
  never a drive letter), started with no window and left running, its
  remote control on the loopback behind a login made for it (kept beside
  the folder while it lives), asked to quit to let go of it; the core
  knows its mounts by their being mount points there
  (`fs::reach::mounts_in`). Compiled and its parts unit-tested; WinFsp is
  a driver Wine lacks, so nothing is mounted under Wine. rclone's remote
  control on the loopback and the configuration's forms' session are
  tried under Wine with rclone's own Windows release, pinned
  (`tools/test/rclone-windows.sh`, `just test-windows`): Wine has no Unix
  socket (`WSAEAFNOSUPPORT`). sshfs does not run on Windows. GVfs, KIO's
  kio-fuse (ADR-081) and fstab are Linux's, and so are phones and
  cameras among the devices (ADR-096: GVfs's volume monitors, its MTP,
  gPhoto2 and AFC): Windows reaches a phone through its Portable Devices,
  which are no folders, and macOS has no MTP; an iPhone's files there
  would be a connector of its own. A phone KDE's kmtpd holds is reached
  through Skwir's helper (`skwir-kmtp-worker`, ADR-097), Linux only too:
  elsewhere it answers `--probe` that it cannot work. The askpass is a named pipe
  on Windows (`skwir_platform::askpass`): rclone's own Windows release
  asks an encrypted configuration's password through `skwir.exe` under
  Wine; Windows' own OpenSSH running it as `SSH_ASKPASS` is not tried
  (Wine has none), nor the pipe's access entry refusing another user.
  Eject asks what uses a mount of `/proc` on Linux, of `lsof` on a Mac
  (compiled only). A paused plan holds its tool: `SIGSTOP` to its group
  on Unix, each thread of its job's processes suspended on Windows
  (under Wine).

## 7. Types, icons, applications (step E)

Done:

- Skwir's own folders per system (`core/src/folders.rs`): `~/Library/…` on
  macOS, `%APPDATA%`/`%LOCALAPPDATA%` on Windows, XDG on Linux.
- Keyring: Windows' Credential Manager (under Wine's); macOS's Keychain
  (compiled only).
- The terminal to open: on Windows, Windows Terminal or a console of its
  own, and a program run in a console that ends with it (kept open,
  PowerShell given it encoded); on macOS `open -a`, a program run from a
  script the terminal opens, which says its process and status so that
  its end is waited for (`open::script`, tried on Linux with a shell for
  the terminal; compiled for macOS) **(5b)**.
- First weekday from the locale: Windows' `GetLocaleInfoEx` (under Wine),
  macOS's `NSCalendar` (compiled only).
- Types (ADR-037): the system's registry first (`platform/mime/uttype.rs`,
  UTType, compiled only; `platform/mime/registry.rs` over
  `windows::classes`, under Wine), shared-mime-info behind it. Its reader is
  vendored to build on Windows; its compiled files ship in the macOS and
  Windows packages, built from `vendor/shared-mime-info`
  (`tools/package/mime-database.sh`).
- Icons (2026-10-06): the system's own off Linux
  (`platform/system_icons.rs`). A file's by extension, or its own where the
  system draws each such file differently (Windows' `.exe`, `.lnk`, `.ico`;
  a Mac's packages, ADR-158); a folder's, user folder's and volume's by
  path; the trash and drives as stock icons. Windows: the shell's system image list
  (under Wine, whose stock icons are a stub: no trash icon). macOS:
  `NSWorkspace` and `NSImage` (compiled only).

Left:

- macOS types never ran: the `UTType` calls and the table reading
  conformances as kinds (`uttype::KINDS`) are unverified **(5b)**.
- Packages (ADR-158): which folders a Mac shows as one file
  (`uttype::is_package_extension`, by the type declared for an extension
  among `com.apple.package`'s) and their types (`uttype::package_type`,
  `x-uti/` for one with no MIME name) are checked on a Mac by the full
  checks' macOS job; their opening by `/usr/bin/open`, and files dropped
  on an application by `open -a`, are compiled only; the rest runs on
  Linux with a test standing in **(5b)**. Elsewhere no folder is a
  package.
- A type in a sentence on Windows is the registry's own name for it
  ("PNG File"), so Open With would say "Open PNG File files with"; a
  type no system names is said by its extension ("PNG"), never its id.
  Not seen on Windows: Wine's registry names few types **(5b)**.
- A printed listing's PDF is named after its place with `: * ? " < > |`
  as dashes on Windows, which refuses them in a name.
- System icons never ran on the systems **(5b)**: whether AppKit's icons
  and images answer off the main thread, as documented; the small icons of
  Windows' jumbo list; a folder with its own icon (not asked: every folder
  is drawn as a folder).
- `platform/apps.rs` **(c)**: desktop entries, `mimeapps.list`, the locale,
  `Exec` codes. On a Mac (issue #39, `apps/mac.rs`, compiled only): the
  bundles of its applications folders, named as Finder names them and
  drawn with their own icons; which open a type, and its default, as
  Launch Services answers (`NSWorkspace`, macOS 12; listing them ran on
  GitHub's Mac runner, 1bab3cb8, 2026-12-11), asked on a worker
  once a type a catalog (`Catalog::from_system`, its logic tested on
  Linux; the menu, which answers from memory, asks ahead, and an open
  menu fills in once answered, `MenuSource::revision`); started by
  `open -a`; Always use for sets the system's default
  (`setDefaultApplicationAtURL:toOpenContentType:`), Undo setting the one
  before again (none before: no Undo). Open itself stays the system's
  opener there, which keeps a file's own application (Get Info). The
  full checks' macOS job asks a runner's Launch Services
  (`a_macs_applications_open_its_types`).
  On Windows (`apps/windows.rs`, 2026-12-10; listing ran on GitHub's
  Windows runner, 1bab3cb8, 2026-12-11, opening and the dialog compiled
  only): the shell's
  handlers (`SHAssocEnumHandlers`) of the file's own extension, as
  Explorer asks (`.jpeg`, not JPEG images' `.jpg`:
  `Catalog::from_system_by_names`), those it recommends first, then every
  other it registers (what Other Application… lists); the types a file's
  type is a kind of (plain text for a Rust source) by the extension their
  files are named by, listed as related. Windows lists no applications
  ahead, so the catalog keeps each as it is named (`Late`), and what
  named it (its logic tested on Linux). The default is the one
  `AssocQueryStringW` names for the file's extension (program or Store
  identity). Open With opens files through the application's handler
  for their own extension, else for one it was named for, given the
  files' data object (`IAssocHandler::Invoke`), else as its program,
  started with the files (`Catalog::launch`). Open itself (Enter, a
  double click) is the system's opener, as Explorer's is: ShellExecute's
  default verb (`open::open_path`, `ShellExecuteExW`, every address it is
  given too), the shell speaking DDE or starting a `DelegateExecute`
  handler itself where the type's verb asks; nothing is asked of the
  catalog for it, no program comes between, and what Windows would say
  in a box of its own comes back as Skwir's notice; where no application
  takes the file's type, Windows' Open with dialog asks which, as
  Explorer's "How do you want to open this file?" does, opening it with
  what is chosen there, its Always box as Windows offers it. A program
  cannot choose a default since Windows 8: Always use for, and
  Properties' Change…, show Windows' own Open with dialog for the file
  (`SHOpenWithDialog`), over the window in front when it is Skwir's;
  Skwir then says what opens the files, with no Undo.
  Always use for opens the file there, its Always box as Windows offers
  it: opening with an application never changes the default unless the
  user ticks it. The dialog opens the first file and says not with what:
  the others open with the new default only where the default changed,
  else they are left and that is said. Properties' Change…, which asks
  for the default alone, ticks the box and fixes it, as Explorer's own
  Change… does. Every shell call is made on one thread, `skwir-shell`, a
  single-threaded apartment that serves them in order and hands its
  messages on for the program's life, so a handler that goes on after
  `Invoke` (DDE, `DelegateExecute`) finds it; what goes wrong comes back
  as a code and a text (`windows/shell.rs`). The dialog, modal until the
  user closes it, is shown on a thread of its own, `skwir-dialogs`, an
  apartment that lives on alike (the file it opens may be opened by
  DDE), so the shell's serves on meanwhile: menus fill in, Properties
  answers, other files open. One dialog at a time: a second is refused
  while one is open, and said. Wine runs both threads
  (`the_shells_thread_serves_every_call_in_order`,
  `the_shell_serves_on_while_a_dialog_is_open`) and the refusal
  (`one_open_with_dialog_at_a_time`), but its `SHAssocEnumHandlers`
  lists nothing, so the full checks' Windows job asks a runner's shell
  (`windows_applications_open_its_types`); opening with a handler and
  the dialog are compiled only.
- Show in folder for other programs (ADR-140, `platform/file_manager.rs`,
  the FileManager1 object in `handover.rs`): the bus service is Linux's
  alone. macOS open URLs use the shared file-and-package normalizer on
  workers, then the UI's launch queue. Files in one parent are selected
  together; ordinary folders open themselves. The bundle declares a
  non-default `public.item` Viewer for sandboxed reveal senders. Choosing
  Skwir as `NSFileViewer` is manual and optional
  ([guide](guide.md#macos-show-in-finder)). The 11 cases of
  `macos-reveal-check.py` passed on macOS 15 and on a Mac with macOS
  27.2 (2026-11-28, by its author); GitHub's runners run them in an app
  built from the tree (`.github/workflows/macos-reveal.yml`, with the
  full checks), the one macOS check here that runs Skwir's window.
  This does not replace Finder's
  desktop or system dialogs, and does not set the default for folders
  (the tested macOS 27 APIs refuse `-50`, including for Finder).
  Explorer cannot be replaced for the shell's own on Windows.
  `--file-manager` errors
  "not available on \<system\> yet" **(n)**; `file_manager::follow`
  follows nothing **(u)**. The pipe's message carries what to select
  (its second version), its tests under Wine.
- Other programs' Open and Save dialogs (ADR-141,
  `platform/chooser.rs`, `platform/portals.rs`, `ui/chooser.rs`,
  `ui/dialogs_setting.rs`): Linux's alone, by nature (macOS's
  `NSOpenPanel` and Windows' common item dialog cannot be replaced by
  another application). `--portal` errors "not available on \<system\>
  yet" **(n)**; nothing serves the back end and the Settings row is not
  declared **(n)**; the window's code compiles everywhere (`Choosing`,
  core's `Admits`), unused there. What a dialog chooses is added to the
  desktop's recently used files on Linux alone (`platform/recent.rs`,
  ADR-144, 7: `recent::remembered` answers none elsewhere **(u)**). gpui's
  `WindowOptions::foreign_parent` is read on X11 and Wayland alone
  (patch 0085), and so is `WindowOptions::tag`, what every window is for
  (`main window`, `file chooser`; patch 0089).
- Owners: Windows entries carry none (SIDs not read). macOS's are uids named
  by Directory Services' local node (`dscl`, 2026-12-11, compiled only;
  `a_macs_own_account_is_named` for the Mac job), which lists the user's
  accounts that `/etc/passwd` misses; the terminal's login shell, where
  `$SHELL` names none, is its `UserShell` too.

## 8. Thumbnails and isolation

- `platform/thumbnails.rs`: the freedesktop cache **(c)**; private
  elsewhere. `thumb_providers.rs` `.thumbnailer` files **(c)**.
- `platform/sandbox.rs` (ADR-039): bubblewrap on Linux. macOS:
  `sandbox-exec` with Skwir's profile, compiled, never run; whether
  LibreOffice, Pandoc, ImageMagick and the decoders start under it, and what
  the profile must let through, is for a Mac **(5b)**. Windows: nothing; an
  AppContainer is to be built and tried on the machine **(5b)**.
  - Without isolation LibreOffice (`platform/preview.rs`) and ImageMagick
    (`platform/magick.rs`; `convert` is a system tool on Windows) are
    refused. Pandoc (`documents/pandoc.rs`) runs in its own
    `--sandbox` (2.15 or later) on every system, and alone where the system
    isolates nothing.
- HEIC and AVIF (ADR-148, ADR-174, `platform/heif.rs`): one helper,
  `skwir-heif-worker`, decoding with libheif on Linux (the AppImage and
  its tarball carry a libheif built for them), ImageIO on macOS and WIC
  on Windows, carried by every package. A family's types are read where
  the helper, run as Skwir runs it, decodes a picture of it (`probe`);
  elsewhere the system's thumbnail stands for them, in the preview too
  (`Pictures`). WIC decodes them only with Microsoft's extensions, which
  neither Wine nor GitHub's runner has: there the helper is tried on a
  PNG (`windows-check.sh`, `tests/system.rs`). JPEG XL and the JPEG in a
  raw file are Rust's, read everywhere.
- System thumbnails (ADR-041, `platform/system_thumbs.rs`), at the Generate
  stage after Skwir's decoder: Quick Look on macOS (it drew a HEIC on
  GitHub's runner, 2026-12-21); the shell's `IShellItemImageFactory` on Windows (under Wine,
  whose shell draws none **(5b)**).
- PDFs (ADR-041): the packages carry PDFium; its helper finds it beside
  itself or in a Mac bundle's `Frameworks` (the Windows helper loaded the
  pinned `pdfium.dll` that way under Wine). PDF thumbnails and converted
  office pages are drawn by the engine (`document::first_page`); `pdftoppm`
  only where there is none.
- DjVu (ADR-061): djvu-rs's helper, in Rust, is in the macOS and Windows
  packages (Windows': its `--probe` answers under Wine; both drew, read
  and searched a document on GitHub's runners, 2026-12-13); DjVuLibre's
  links a library those packages do not carry,
  so it is Linux's alone.
- The Windows package (ADR-074) is made on Linux, a zip and a per-user
  installer of one folder (`tools/package/windows.sh`), and tried under
  Wine (`tools/package/windows-check.sh`): its programs answer, it installs
  and leaves nothing once removed. Its window is not drawn there (Wine's
  DirectWrite has no font sets) **(5b)**. Built on Linux, gpui compiles its
  shaders as the renderer starts (vendor patch 0034).
- The macOS package (ADR-075) is made on Linux too, for Apple silicon,
  against Apple's SDK (`just macos-sdk`): `skwir.app`, signed ad hoc,
  zipped and in a disk image (`tools/package/macos.sh`), looked over by
  `tools/package/macos-check.sh` (its programs, libraries and seal); never
  run **(5b)**. gpui makes its Metal bindings for the target and compiles
  its shaders as the renderer starts (vendor patch 0035). Everything above
  marked "compiled only" for macOS is now linked as well.
- Archives (ADR-041): the archive helper is in both packages, libarchive
  linked into it statically (`tools/package/libarchive.sh`, nixpkgs'
  sources built with the packages' compilers: Zig for Windows, xmac's
  clang for macOS, which gives its own zlib, bzip2, iconv and Expat). On
  Windows it opens an archive by its path's UTF-16 (libarchive's `_w`
  calls), asks the C library for UTF-8 (`.UTF-8`, `LC_CTYPE` 2), reads a
  tar's and a cpio's names as UTF-8 and writes a ZIP's in UTF-8, flagged
  so; a ZIP's or a RAR's unflagged names are read in the OEM code page, as
  Windows' archivers write them. Under Wine its tests and the archives
  plugin's pass (their trash steps skipped), and the package's check makes
  and lists each format skwir makes. macOS's is linked, never run: which
  of its system libraries' symbols macOS 12 lacks, if any, is unknown
  **(5b)**.
- Audio and video (ADR-076): the media helper Linux has, with GStreamer's
  own build of 1.28.8 carried, cut down to what it plays with
  (`tools/package/gstreamer.py`): every decoder of FFmpeg's (gst-libav, 211
  of them) behind the system's (Direct3D 11, VideoToolbox), and GStreamer
  kept apart from any the user installed (`carried_gstreamer`: its plugins,
  scanner and registry). Windows: the helper in `gstreamer\bin` among the
  libraries (`helper_folders`); under Wine the package's check plays H.264
  and AAC, VP9 and Opus through it (FFmpeg's decoders: Wine has no
  Direct3D or Media Foundation decoder). macOS: GStreamer a framework in
  the bundle's Frameworks, the helper's rpath; looked over, never run
  **(5b)**. Turning subtitles off while paused stalled in some runs under
  Wine, never on Linux **(5b)**.
- Left for the machines (ADR-041): LibreOffice on macOS under
  `sandbox-exec` (found where it installs itself, `process::required`).

## 9. Processes, terminal, editors (step H)

Done:

- Windows: a helper and everything it starts are held in a job object and
  ended together on a cancel or a timeout (`platform/windows.rs` `Job`,
  under Wine).
- Whether a process runs is asked of each system (`process::runs`), so a
  running instance's cache folders are never swept off Linux (they were, by
  `/proc`).
- The shell's working folder is read on macOS too (`process::working_dir`,
  `proc_pidinfo`), run by the terminal's session tests on GitHub's Mac
  runner.
- The `cd` line is written for PowerShell and `cmd` too (tested on Linux).
- Windows' terminal (ConPTY through alacritty): compiled, never run in a
  window. Who has the terminal and where the shell is were **(u)** there,
  so the pane and the shell did not follow each other (a shell's own
  report, OSC 9;9 or 7, would say where it is). Its shell also keeps the
  folder it stands in from being removed or moved there (ADR-136). Built
  2026-12-12, as planned with the user (2026-11-14): where the shell is,
  read from its process (`NtQueryInformationProcess`, its parameters' current
  directory, as Process Explorer and psutil read it; read under Wine);
  whether it waits at its prompt, by a job it is put in that ends
  nothing (`process::Programs`) running nothing but it, or no console's
  program (a window's program it starts counts as waiting; a command the
  shell runs itself too, and what is typed then waits for it). With
  both, the pane and the shell follow each other, and the
  terminal keeps its folder through `fs::kept_open`: a plan taking it,
  or a folder above, has a waiting shell `cd` to the nearest folder the
  plan leaves; with a program running there, nothing is typed and the
  plan fails as it would for any program holding the folder.

Left:

- Programs off `PATH` (ADR-041), compiled only: on macOS Homebrew's and
  MacPorts' folders are searched after `PATH` (`os_path::find_program`; an
  application started from the Finder has only the system's folders);
  LibreOffice is found where it installs itself on macOS and Windows
  (`process::required`).
- `platform/process.rs`: a child joins its job just after it starts (std
  cannot start it suspended); whatever it starts in that instant escapes
  the job.
- `line_channel.rs` exit 127 **(c)**; `platform/media.rs` (Unix).
- `plugins/shell`, `plugins/edit-as-buffer` **(c)**: `/bin/sh` wrappers,
  `$SHELL`, `$EDITOR`, `$XDG_RUNTIME_DIR`. On Windows edit-as-buffer says
  it is not available yet (`editor_argv`): a POSIX shell reads `$EDITOR`
  as git does, and Windows has none (2026-12-11).

## 10–15. The rest

- **The title bar** (ADR-138, decision 8): on every system, compiled
  only on macOS and Windows **(c)**: Windows' caption buttons skwir draws
  and Windows presses (Snap Layouts over Maximize), macOS's traffic lights
  moved into skwir's first row, either switched on an open window (gpui
  patch 0066); beside the tabs, a caption whose double click opens a tab
  (patch 0068). Never drawn yet: no Mac here, and no gpui window under
  Wine.

- **Media keys** (step I): `plugins/mpris` is registered on the free
  desktops only. A Mac's Now Playing and Windows' media controls (SMTC) are
  not written (`skwir_core::playing` is the seam).
- **Hints** (step I): Spotlight answers a tag search or a search by name
  on a Mac (`mdfind`, Finder's tags; compiled only), Windows Search a
  search by name (2026-12-12). A name is asked beside the walk, which
  waits for neither (2026-12-14); a tag before it, Spotlight given two
  seconds.
  `query/plocate.rs` **(c)**, `tags/hints.rs` Baloo **(c)**.
- **Free-desktop shared files**, read through `core/xdg.rs` **(c)**:
  thumbnails, trash, apps, mime, thumbnailers, icons, places; jump, tags,
  vim, geo, edit-as-buffer. Absent elsewhere, so read as nothing.
- **Fonts**: `mupdf-worker/fonts.rs` `fc-match` **(c)**. What Skwir
  draws itself (a drawing's text, a book's page, a print job) reads the
  system's fonts as fontconfig's index names them
  (`platform/system_fonts.rs`) **(c)**; a Mac and Windows read every
  font in their font folders the first time one is asked (fontdb's
  scan; the window asks Core Text and DirectWrite there). Each system's UI
  fonts after Inter (step J, done, never run): Helvetica Neue and Menlo on a
  Mac; Segoe UI and Cascadia Mono or Consolas on Windows. The font
  settings (ADR-073) offer every family the text system lists there:
  `platform/fonts.rs` asks fontconfig which write Latin and which are
  monospaced, and resolves its aliases **(c)**; a Mac Core Text (each
  face's character set and monospace trait, compiled only) and Windows
  DirectWrite (each family's first face, `IsMonospacedFont`, read under
  Wine), 2026-12-12; fontconfig's aliases stay Linux's. Automatic there is the system's interface
  font (ADR-117, 2026-11-05; `platform/desktop_style.rs`; GTK's and Qt's
  colors and fonts are read apart on Linux alone, `TOOLKITS`, and a
  settings file brought from Linux choosing `gtk` or `qt` reads as
  Automatic elsewhere): a Mac's
  (`.AppleSystemUIFont`, San Francisco, at its 13 px; nothing to follow)
  **(c)**, Windows' message font (`SystemParametersInfoW`, Segoe UI) at
  WinUI's 14 px times its Text size (`TextScaleFactor`, where Windows
  keeps what `UISettings.TextScaleFactor` reads), both followed through
  the registry's change notices (`windows::style`; tried under Wine,
  whose message font is its own). Code stays Skwir's own there, JetBrains
  Mono, which the bundles carry with Inter (ADR-118), neither system
  naming a monospace font. Fonts from offers Automatic and Skwir's own.
  Their colors (ADR-071, step 5, 2026-11-05) **(c)**: macOS's are those
  AppKit draws its own windows in (`NSColor`'s semantic colors, each
  appearance's, Increase contrast's when it is on), read again when the
  window's look changes or it is activated, AppKit telling only its own
  windows of a change; Windows' are its accent (`UISettings`) and, while
  a contrast theme is on, that theme's system colors (`GetSysColor`),
  followed in the registry (tried under Wine, which answers its blue
  accent and no theme). Colors from offers Automatic and the palettes.
- `alloc/lib.rs` ELF constructor (Linux); `skwir/gpu.rs` sysfs **(c)**.
- **Keys** (step J, done): the standard shortcuts are `secondary` (Cmd on a
  Mac, Ctrl elsewhere; Linux unchanged); bindings are compared as GPUI reads
  them (`keymap::normal_keys`); key caps say ⌘ and ⌥ on a Mac; the
  pointer's Ctrl gestures (Ctrl+click, Ctrl+wheel, a band kept) are Cmd
  there. Ctrl is kept on a Mac where macOS reserves Cmd or gives it another
  meaning (Cmd+H hides an app, Cmd+Space is Spotlight, Ctrl+arrows switch
  Spaces), for the terminal's keys and Ctrl+Tab. A text field's keys are a
  Mac field's there (issue #38, `input::bindings_for`, its table tested on
  Linux): Option goes by words, Cmd to the line's ends (Cmd+Backspace
  deletes to the start), and Control-A, E, B, F, H, D and K act as in
  every Mac field; never pressed on a Mac. `check-cross` compiles skwir-ui
  for Windows alone; GitHub's Mac runner builds it and runs its tests.
- **The screen kept awake** during a slideshow or a film is gpui patch
  0023: Wayland's idle inhibitor and X11's screen saver, tried on Linux;
  Windows' power request (display and system required, with why), its
  test under Wine, where it does nothing; a Mac's activity (0101),
  compiled only.
- **Files on the clipboard** (ADR-062, amended) are gpui patch 0024,
  Wayland's and X11's; 0099, Explorer's (`CF_HDROP`, "Preferred
  DropEffect" a move for a cut, the text), a data object of Skwir's,
  read on a worker, each name once as UTF-16 units, the files Skwir's
  while the clipboard holds that object; a cut pasted ends both ways, as
  Explorer's delete-on-paste has it: the application that pastes Skwir's
  cut says "Paste Succeeded" a move on it, and Skwir says so on the
  clipboard's object once its plan moved another's cut (2026-12-12);
  where the application that pastes Skwir's cut copied it for Skwir to
  delete, gpui hands Skwir the files (`on_clipboard_files_to_remove`)
  and Skwir removes the originals, only what the cut held as it was
  made (`CutHeld`, read on a worker as the cut is made: identities and
  times, compared with none of a clock's), the move's end, heard by the program with a window up or none, the
  command (`clipboard_cut_pasted`) registered on Windows alone and never
  run for an agent or a script (2026-12-14); 0107
  empties the clipboard of another's cut once Skwir moved it, while it
  holds it still: on X11 dated by the owner's `TIMESTAMP`, on Wayland
  while the offer read is the clipboard's, at the next keyboard focus
  where no window had it (the offer told by its files, cut: a new cut of
  the same files made elsewhere meanwhile is emptied too, which loses
  nothing; Wayland says nothing that tells them apart), on Windows after
  the telling;
  0100, Finder's (a `public.file-url` item a file, the first
  with the text). `ui/clipboard.rs` is the same on every system. A Mac's
  pasteboard says no cut (Finder moves at paste time, Option held): files
  have no Cut there, and Move Item Here (Option+Cmd+V, `clipboard_paste`
  with `move`) moves what was copied, in Skwir or Finder (2026-12-14).
  Finder's copies are references that follow their files; Skwir's names
  paths, so a plan of the window that moved them, applied whole, writes
  them again where they went while the pasteboard holds Skwir's
  (`clipboard::Written`). A Mac tells no change of its pasteboard: Skwir looks as it
  comes to the front, writes or reads it, and reads it on the window's
  thread, where gpui reads text; Finder's references are handed to
  Skwir as they are (0103), which follows them in their volume's lane,
  one to a file deleted said gone. A file's URL is written and read
  there byte for byte: Foundation's path conversions decompose a name
  (`l’été` came back otherwise on GitHub's Mac runner, 2026-12-13).
  gpui's round trip runs under Wine (`just gpui-check-windows`), "Paste
  Succeeded" said on Skwir's object included; telling another
  application cannot be tried there (Wine's clipboard object takes
  nothing said to it): the full workflow's Windows job runs gpui's
  clipboard tests on a real Windows (`check.py gpui_windows`), which
  passed there 2026-12-13, telling another application included.
  Explorer pasting Skwir's files, and Skwir Explorer's, are untried, read
  from Microsoft's documentation. The full workflow's Mac job runs gpui's
  pasteboard tests (`check.py gpui_macos`), which passed there
  2026-12-13, on a pasteboard of their own, Finder untried; it says how
  long 100,000 files take, on the window's thread: 6.0 s to copy (0.09 s
  their URLs, 0.96 s their items, 4.99 s to put them on the pasteboard),
  1.5 s to read back; another process's paste of them took 10 s there
  (`paste_from_another`, gpui 0105). Skwir pastes its own copy from
  what it copied since, reading no URL back (ADR-062, 9). Promised URLs
  (each given as a reader asks) were tried that day and dropped: the
  copy took 1.7 s, but another process's paste did not end within
  300 s. Virtual files
  Explorer copies (a phone's, a file inside a zip) are not read: a paste
  says there is nothing to paste.
- **Drag and drop**: a drag leaves the window as gpui hands it to the
  platform, on Wayland, macOS and Windows; on Wayland under Skwir's icon
  (gpui patch 0001), on macOS under the icons of the files' types, on
  Windows with the system's cursors (0102, compiled only). X11 hands no
  drag out yet. A drag's copy modifier is Ctrl; a Mac's
  is Option (step J, not done).
- **3D models turned in the window** (ADR-067) are gpui patch 0033: wgpu's
  pass on Linux, Direct3D 11's and Metal's from naga's translation of the
  same shader. Direct3D's pass ran under Wine (its d3d11 on Mesa's
  llvmpipe, `just gpui-check-windows`), but not through gpui's renderer,
  whose own shaders Wine cannot compile; whether a model turns in the
  window on a real GPU, and how fast, is for the machine **(5b)**. Metal's
  is compiled only (gpui_apple, with an empty shader library standing in
  for gpui's own) **(5b)**. WARP, Windows' software rasterizer, gets the
  still, as lavapipe does.
- **Agents and scripts** (ADR-043): on Windows the window listens on a named
  pipe named by the user's SID (`plugins/control/src/channel.rs`), tried
  under Wine (`tests/pipe.rs`, `channel::tests`), which keeps no accounts
  apart. Each instance has a DACL of the user alone
  (`skwir_platform::windows::pipe::Private`, as the askpass's and the
  handover's), and a client says nothing before it finds the user's own
  process serving the pipe (`pipe::served_by_this_user`); a pipe another
  account made first is refused on both sides, never taken for Skwir's
  (2026-12-11). Another account kept out is not tried anywhere (Wine has
  one, GitHub's runner one too). On macOS
  the socket is in the user's own `$TMPDIR`, run by the channel's tests on
  GitHub's Mac runner.
- **Plugins from outside Skwir** (ADR-045, ADR-046): a module runs the same
  everywhere (Wasmtime; run on Linux and GitHub's Mac runner, compiled
  only for Windows, where its tests are left out).
  A program is isolated by bubblewrap on Linux and `sandbox-exec` on macOS
  (`sandbox::plugin`, compiled only), and does not run on Windows, which has
  no isolation yet (ADR-039): it says so (`system::not_yet`).
- **Bench**: the raw listing is the system's own (readdir and fstatat on
  macOS, `std::fs` on Windows), compiled, never run; its budgets are
  Linux's (step L).
- **Words in every language** (ADR-139): the window's languages are the
  system's, the formats' locale (numbers, dates, the order of names,
  paper) the region's: on macOS `NSLocale` (its preferred languages, the
  app's own first, and the current locale), compiled only **(5b)**; on
  Windows the display languages and the user's locale
  (`GetUserPreferredUILanguages`, `GetUserDefaultLocaleName`), under Wine,
  which answers from the Unix locale it runs in. The desktop's 12- or
  24-hour switch (`platform/desktop_style.rs`): macOS's
  `AppleICUForce24HourTime` and `AppleICUForce12HourTime`, compiled only;
  Windows' short time format (`LOCALE_SSHORTTIME`), its region's key
  followed **(5b)**. Names are ordered by ICU4X on every system, by the
  region's collation there. Right-to-left text: DirectWrite's runs by
  their level (gpui patch 0070) and its reading direction, Core Text's
  base writing direction (0084), compiled only **(5b)**: Wine's DirectWrite
  selects no font, so gpui_windows's text tests do not run there.
  Shortcuts on layouts without Latin letters (0076) are Linux's; what
  Windows and macOS name a key typed on one is gpui's own, never tried.
  The forms of Chinese characters are the system's choice there (0074 is
  cosmic-text's), and the warning naming a font to install is Linux's
  **(c)**. The screen reader is told the window's language through
  AccessKit (0073), heard on no system yet. macOS's bundle declares each
  language offered, drafts included (`.lproj`), not made since French and
  Chinese were drafted; its Window menu is found by a flag (0083), in the
  menu bar Skwir builds in Finder's layout (`menu_bar.rs`, compiled only).
  User folders are shown by the names Explorer or Finder shows
  (ADR-139, 16; `core.folder_names`, compiled only).
  Windows' installer stays English.
- **Metered connections** (ADR-142): `skwir_platform::network::metered`
  asks Linux's portal (`NetworkMonitor.GetMetered`), a Mac's path
  monitor (`nw_path_monitor`: an expensive or constrained path) and
  Windows' network list's cost (`INetworkCostManager`), the last two
  since 2026-12-12, compiled only.
- **Proxies** (ADR-020, ADR-142 amended 2026-12-12): `skwir_platform::http`
  asks, for each connection, the `https_proxy` variables where set, else
  the system's settings: the desktop's portal on Linux
  (`ProxyResolver.Lookup`), hyper-util's reading of a Mac's dynamic store
  and Windows' Internet settings, read by Skwir (both forms of
  `ProxyServer`, and `ProxyOverride`; 2026-12-14). A Mac's reading takes
  the HTTP and HTTPS proxies alone, not the exceptions nor the SOCKS
  proxy; neither reads a configuration script (PAC, WPAD). The
  variables' path ran on Linux and under Wine; no system's settings were
  asked.

## Tests that run on Linux alone

Step A gated them `#[cfg(unix)]` (links, modes, scripts standing in for
programs, names that are not UTF-8, attributes, Usage's walk) or
`#[cfg(target_os = "linux")]` (pipes, the freedesktop trash, Baloo, the type
database, icon themes). Each port step that gives a system the code turns
the matching tests on for it.

## Hardest first

1. Identity, stat and listing (step B).
2. The trash (step D).
3. The type database off Linux (step E, ADR-037: done).
4. The converters that need isolation (step G, ADR-039: macOS and Pandoc
   done, Windows on the machine).
5. Volumes and places (step F).
6. The copy engine's semantics (step C).
7. The terminal (step H).
8. Process trees on Windows and `PATHEXT` (steps B, H).
9. Byte paths in what is stored and serialized (step B).
