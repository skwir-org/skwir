# Changes

## 0.13.0 (unreleased)

### New

- **Your distribution's packages in Applications.** On Debian, Fedora,
  Arch and the systems made from them, drop a `.deb`, an `.rpm` or a
  `.pkg.tar.zst` on Applications to install it with apt, dnf or pacman,
  after your administrator's password. The review first says what else
  would be installed, updated or removed with it, whether it is older than
  what you have, and whether anybody signed it. A package that cannot be
  installed, or that others still need, says so before any password.
  `Delete` uninstalls it.
  This needs Skwir installed by your distribution's package too. Thanks to
  @theHamdiz (#85).
- **Documents open at the page you left.** A thin bar under each says how
  far you read it, in every view. Read to its end, a document opens at its
  first page again. Nothing is remembered of files on encrypted drives, and
  Settings › Plugins › Reading progress turns it off. Thanks to
  @HibernalGlow (#95).
- **Find comics by the tags of their pages.** `page:#beach` finds the
  comics and other archives with a page tagged so, `page:(#beach #sunset)`
  those with one page that has both. The Matched column says which page,
  and the preview opens there. A search for `#beach` alone finds what it
  did before, and says the page too where an archive it found has one. Tags
  are read where TagSpaces keeps them, inside the archive. Thanks to
  @HibernalGlow for the idea (#91).
- **The sidebar and the preview can float over the files**, rather than
  take their room: More › Sidebar over the files, Preview over the files. A
  pin on the panel puts it back beside them, and `Escape` closes it. In a
  window too narrow for the sidebar, `F9` now opens it over the files.
  Thanks to @HibernalGlow (#94).

### Improved

- **Groups you fold stay folded**: in your tabs at the next start, in the
  folders that remember their order, and in saved searches. Thanks to
  @HibernalGlow (#93).
- **Searching files that have many tags takes less memory**: about a
  quarter less for 20,000 files with 20 tags each. Thanks to
  @HibernalGlow (#92).
- **The Arch packages suggest `gst-plugin-va`**, which lets Intel and AMD
  graphics decode films: on one laptop, it took the player from 83 % of a
  core to 49 %. Thanks to @tstmax67 (#71).

## 0.12.0 (2027-01-01)

Skwir 0.12.0 converts files to other formats, shows a folder by the
pictures inside it, says where a search matched in a document, and plays
films with far less CPU on Linux. It also works with touchscreens and
touchpad pinches.

### New

- **Convert To.** A file's menu makes a copy in another format beside
  it: pictures, documents, a PDF's pages as pictures, sound, films and
  books, by Skwir itself or the programs you have installed (ImageMagick,
  LibreOffice, Pandoc, ffmpeg, calibre). Your original is untouched, and
  Skwir tells you what the new format could not keep. A setting leaves
  out where pictures and films were taken. Thanks to @snowballons (#57).
- **Folder covers.** In the grid, a folder's icon shows its cover
  picture, or the first pictures inside it, laid on its front as a pile,
  a fan or one picture. A setting chooses pictures from inside, its
  cover only, or its icon, and another how they are laid. Thanks to
  @HibernalGlow (#67).
- **Where a search matched.** A search of documents' text says on which
  page, slide, sheet or chapter each file matched, in a Matched column,
  and a preview of pages or slides opens there. The index of contents, if
  you use it, reads your PDFs once more for it. Thanks to @HibernalGlow
  (#69).
- **Tags one press away.** The menu of files and folders has a row of
  colored tags: Red, Orange, Yellow, Green, Blue, Purple and Gray, ready
  from the start, and the tags you pinned before them. A press gives the
  tag to everything selected, a second takes it back, and pointing at one
  says what it does. A tag you already have is given as you spell it. On a
  Mac they are the Finder's own tags, by the names it gives them. Settings
  › Tags and notes › Tags in the files' menu chooses which are there, or
  none. Thanks to @theHamdiz (#81).
- **Paste a picture or a text as a file.** Copy a picture in your
  browser, take a screenshot or copy some text, then press Ctrl+V or
  choose Paste in a folder: Skwir makes a new file there, named after
  what it is and when you pasted it, such as `Pasted image 2026-12-30 at
  09.05.07.png`, and selects it. Undo takes it back. Copied files paste
  as before. Thanks to @theHamdiz (#74).
- **Games.** The games Steam, Heroic, Lutris, Bottles and RetroArch
  installed, together in the sidebar's new Games: large covers, the one
  you played last on top with Play, those you played recently, and all of
  them, by launcher, name, last played, play time or size. Each starts
  through its launcher. On Windows and a Mac, Steam's, Heroic's and
  Epic's. It starts off: Skwir offers it once if it finds a game
  installed, and it is in Settings › Plugins. Thanks to @theHamdiz (#82).
- **Applications.** A new place in the sidebar shows the applications on
  this computer as icons: open one from there. On Linux, drop or paste an
  AppImage, a Flatpak or an archive holding a program there to install
  it, for you alone. You see first what each one is, what it replaces and
  what it would open, and Undo takes it away again. Uninstall is in its
  menu; on a Mac it moves the application to the Trash. On Mandara, it is
  the same as Mandara's own installer. It is tried on Linux, and built
  for macOS and Windows. Thanks to @theHamdiz (#83).
- **Clean Up** from any folder's menu and from Usage: find duplicates,
  similar pictures and empty folders there. Thanks to @snowballons
  (#58).
- **One shelf with your desktop.** With Mandara's next version, its
  floating shelves and Skwir's shelf hold the same files: drop a file on
  either and it is on both, and one you rename in Skwir stays there.
  Files of an encrypted drive stay on Skwir's alone. Any desktop can
  offer the same. Thanks to @theHamdiz (#84).
- **Touch.** On a touchscreen, tap to click, tap twice to open, drag a
  finger to scroll or to move a slider, a divider or the window, and
  press long for the menu (Linux and Windows). A touchpad's pinch zooms
  views, pictures, pages, text, the map and 3D models. Thanks to
  @tstmax67 (#59).
- **Remembered passwords** are listed in Settings › Privacy, and in the
  menus of a vault and a disk image, to forget each one.
- **Notes on several machines.** Keep a folder's tags, ratings and
  comments the same on all your machines, with your tags' colors and
  pins, through any folder they share: Syncthing's, a WebDAV server's, or
  a git repository with one command to set. The latest change of each
  stands. Sync Now shows what changes first; Sync automatically does it
  while Skwir is open, and History undoes it. Or keep an XMP sidecar
  beside every file you tag, which sync tools carry with the file. Thanks
  to @HibernalGlow (#72).

> **Touch is new.** It was built without a touchscreen to try it on:
> tell us how it goes.

### Improved

- **Films play with far less CPU on Linux.** Frames go from the decoder
  to the GPU as it made them: at 1080p on our test machine, the window
  used half the CPU it did, and with a hardware decoder the player a
  third. Thanks to @tstmax67 (#71).
- **Secrets stay out of swap.** Passwords and the keys of encrypted
  drives are kept in memory the system never swaps to disk, and on Linux
  left out of core dumps (tried on Linux; built for macOS and Windows).
  Thanks to @mortezashojaei (#65).
- **More wallets kept from agents**: Nano's, Sparrow's, Wasabi's,
  Electrum-LTC's, Electron Cash's and Daedalus's. Thanks to @dhyabi2
  (#61).
- **Agents see fewer names.** An agent asking which passwords Skwir
  remembers is no longer told the names your keyring gives them.
- **Small folder groups share a grid row.** Thanks to @HibernalGlow
  (#70).
- **A tag's tooltip** says how many files have it. Thanks to
  @HibernalGlow (#68).
- **Russian**: priority messages reviewed. Thanks to @mqrkin (#54).

### Fixed

- Going back to a tab no longer reloads its search or Usage. Thanks to
  @HibernalGlow (#62, #66).
- Tags, ratings and comments kept in a sidecar can be changed again on a
  WebDAV folder opened through GNOME's GVfs.
- A copy or a move into a folder mounted by rclone always waits until the
  server has every file: one could be taken for sent a moment too soon.
- Open Terminal Here opens the terminal you chose for your desktop.
  Thanks to @bulatwhu (#60).
- Extracting an archive reports its progress by the bytes read. Thanks
  to @mqrkin (#55).
- Files arriving with an older date are placed right in a folder sorted
  by date. Thanks to @mqrkin (#56).
- In the AppImage, zsh in the terminal panel no longer takes every
  command for the AppImage itself. Thanks to @cbenz (#73).
- Thumbnails and Convert To work again with ImageMagick 7.1.2-38 and
  later, which refused the formats Skwir allowed it by their name alone.
- A command run in a terminal is waited for on Linux whichever terminal
  it is, even one that hands it to a window already open.
- Converting or reducing a file of an encrypted drive makes its copy on
  that drive, never in the clear in Skwir's cache.
- Skwir started by the desktop (its file dialog, Show in Folder) no
  longer crashes where it is given the display of an earlier session: it
  opens on the one that answers, and so do the programs you open from it.
  Thanks to @mqrkin and @Beehtrix (#75, #79).
- Skwir's file dialog for other programs could stop answering on Linux,
  by a fault in the library it speaks to the desktop with
  (RUSTSEC-2026-0752): updated.

## 0.11.0 (2026-12-22)

Skwir 0.11.0 works with encrypted files, drives and vaults, comes for
arm64 Linux, and reads HEIC and AVIF pictures on macOS and Windows with
the system's own decoders.

### New

- **Encrypted files, with age or GnuPG.** A file's preview says what
  opens it. See what it holds, encrypt a copy of any file from its menu,
  or edit what it holds in its usual application: each save is encrypted
  again. Your original stays where it was, and Skwir offers to move it to
  the Trash. Quitting while you edit such a file asks first.
- **Encrypted drives keep their secrets.** The thumbnails and previews
  Skwir keeps of their files are encrypted too, and those files are in
  no index and shown to no agent.
- **Vaults and disk images.** Unlock a gocryptfs vault (on Linux and
  macOS) or open an ISO or a disk image, LUKS ones included, and it
  shows among your drives. Your keyring can remember the password, if you
  ask. Cryptomator vaults and VeraCrypt files open in their own
  applications.
- **Agents never decrypt, unless you let them ask.** A new setting, off,
  lets AI agents connected to Skwir ask to decrypt or edit a file. You
  allow each request and type any passphrase yourself.
- **Signatures.** A file signed with OpenPGP says in Properties by whom,
  and whether it changed since.
- **arm64 Linux**, as an AppImage and a tarball. Asked for by Mandara.
- **Russian**, a draft of every message. Thanks to @mqrkin (#50). A
  Russian speaker's review is welcome.
- **Tags in your language.** Choose dictionaries, and each tag shows its
  translation; files keep the tag as it is.
  Thanks to @HibernalGlow (#52).

> **Encryption is new.** It was tried on Linux only, with age, GnuPG,
> gocryptfs and LUKS images. On macOS and Windows it is built but has
> not been run yet. Handing a vault to Cryptomator or a file to
> VeraCrypt, and GnuPG files whose passphrase GnuPG asks for itself,
> have not been tried on any system. On Windows, age files with a
> passphrase and gocryptfs vaults do not work yet, and Skwir says so.
> There and on macOS, a readable copy is on the system disk while you
> view or edit an encrypted file; on Linux it stays in memory.
> Keep a copy of anything important, and tell us what you find.

### Improved

- **HEIC and AVIF on macOS and Windows** are read by the system's own
  decoders, at full size (AVIF from macOS 13; on Windows, with
  Microsoft's free HEIF and AV1 extensions, and HEVC's for HEIC). Thanks
  to @HibernalGlow (#51).
- **skwird 0.4.0**, the index of names: it no longer grows and slows day
  after day. One grown so is put right at its first save. Skwir's
  Windows, macOS and x86-64 tarball packages carry it, and its `apt` and
  `dnf` repositories list it.

### Changed

- **Coming from 0.9.3 on macOS or Windows?** Start 0.10.0 once first: it
  moves your plugins, model packs and map places (on Windows, bookmarks
  and grammars too) where Skwir now keeps them. 0.11.0 no longer does.

### Fixed

- **The sidebar keeps its order** when a drive, a server or a tag in it
  changes.
- **The arrows no longer stop at a film.** In peek and the file viewer,
  Up and Down always go to the next file. Left and Right do too until you
  play or click the film, then they seek; Ctrl (Cmd on a Mac) with Up and
  Down sets the volume. Thanks to @fireirohuncle (#53).
- **A drive ejected while you look at it** no longer leaves the preview
  on "Loading…".
- **Under a desktop's colors** with a strong outline (Mandara's,
  Omarchy's), buttons, dropdowns and filter pills have a faint frame
  again. Fields, sliders and switches that are off keep the strong edge.
- **A search of your home folder** is named properly in French, and in
  Italian and Portuguese with the Places plugin off.

## 0.10.0 (2026-12-19)

Skwir 0.10.0 is the first release made together with Mandara, the
desktop that ships it as its Files app. It also starts sooner on Linux,
brings much of what Linux alone had to macOS and Windows, and draws
Mermaid diagrams.

> [Mandara](https://mandara.sh/) is "a beautiful, fast
Linux desktop built with care for its resources": a native Rust Wayland
desktop shell, design-first and spring-animated, on 11 compositors,
Linux and FreeBSD, in 21 languages.

### New

- **Made with Mandara.** Skwir wears the colors Mandara writes, follows
  them as they change, and restarts itself to finish an update. Each
  release now publishes small patches for Mandara's updater and signs
  its checksums. Thanks to @theHamdiz (#47).
- **Back to a search is instant.** It shows as you left it, then runs
  again in place.
- **Mermaid diagrams** read on their page; open one alone to zoom in,
  copy it or save it as PNG or SVG.
- **Hidden files are dimmed**, and can go first or last. Thanks to
  @tstmax67 (#45, #46).
- **Keep your tabs.** The first time you quit with several tabs, Skwir
  asks whether to keep them. Thanks to @Mak1319 (#48).
- **macOS and Windows catch up.** Files go between Skwir and Finder or
  Explorer through the clipboard, a Mac's Trash lists, restores and
  empties, and Recent, bookmarks, folder names and a Mac's menu bar
  follow the system's.
- **Folders that move are followed.** What you are looking at follows
  when a folder above it moves, by Skwir or another program, into the
  trash too.

### Improved

- **Quicker start with many fonts installed**: Skwir reads only the
  fonts it draws. Thanks to @tstmax67 (#43).
- **No two-second wait for a laptop's sleeping GPU.** Thanks to
  @bulatwhu (#43).
- **Smoother on Wayland, lighter on the GPU**, with Mandara's gpui
  patches: a large paste no longer freezes the window, and each window
  takes about 10 MB less. Thanks to @theHamdiz (#47).
- **Copies through a link into a network folder** go as fast as copies
  within it, and requests go through your proxy.

### Fixed

- **Your GTK accent is kept** over the portal's blue. Thanks to
  @benabraham (#42, #44).
- **A .deb opens with Linux Mint's installer**, and an application that
  fails to open a file says so. Thanks to @bulatwhu (#43).
- **Three Wasmtime advisories** in the plugin helper, by Wasmtime
  48.0.12.

### Changed

- **On a Mac, files have no Cut**, as in Finder: Cmd+C, then
  Option+Cmd+V moves. Scripts pass `move` to `clipboard_paste`.
- **Hidden files are dimmed when shown**: Settings › Folders and views ›
  How hidden files look brings the old look back.
- **An SFTP address with no folder** opens where a login starts, as ssh
  does.
- **The AppImage needs the system's fontconfig and FreeType.**

---

**Install**: [instructions](README.md#installing) for each distribution,
the AppImage and the tarball. Windows and macOS builds come too, not yet
run there: please [try them and tell us](docs/HELP-WANTED.md).

**Already on Skwir?** Your package manager updates it, and Mandara
updates its copy from Studio → About.

### All changes

- **Fonts read as needed**
  ([ADR-002](docs/adr/002-ui-budgets-revisited.md) and
  [ADR-120](docs/adr/120-a-folder-appears-whole.md), amended; #43): on
  Linux the window read every font installed before it opened, which
  took seconds after a boot where thousands are installed. It now asks
  fontconfig: a family's files are read once it is asked for, and a
  character no font read draws is looked up once a language, as Pango
  does. What Skwir draws itself (drawings, books, print jobs) reads them
  as needed too. On the machine measured, a cold start read 5 font
  files (13.7 MiB) where it read 375 (124 MiB), and its first frame
  came in 127 to 160 ms where it came in 304 to 352. The fonts a
  folder's names and details need in other scripts are made ready on a
  worker as the folder is read, before it is shown, several languages at
  once on a machine of several cores, and a preview's text likewise: on
  a folder named in eight scripts, the window's thread worked 27 to
  35 ms where it worked 41 to 52, its longest draw 8 to 12 ms where it
  was 25 to 35; a file in a new script added to the folder shown holds
  up nothing. Where
  fontconfig cannot be loaded, every font is read as before. The
  AppImage and the tarball read fonts through the system's fontconfig
  and FreeType, as every program there does
  ([ADR-052](docs/adr/052-portable-appimage.md), amended), and no
  longer carry their own. Thanks to @tstmax67 for it.
- **A sleeping GPU's driver left out** (ADR-002, amended; #43): on a
  laptop with two GPUs on Linux, the second runtime-suspended, its
  Vulkan driver woke it as Skwir listed the GPUs, 1.94 s on a reporter's
  RTX 2060, for gpui to draw on the GPU the screen is on anyway. A
  vendor whose every card sleeps with no screen connected, read without
  waking it, now has its driver left out, unless every card sleeps, a
  variable asks for a GPU (`DRI_PRIME`, `__NV_PRIME_RENDER_OFFLOAD`,
  `MESA_VK_DEVICE_SELECT`, `__VK_LAYER_NV_optimus`, `ZED_DEVICE_ID`) or
  Skwir draws in software. Not yet tried on such a laptop. Thanks to
  @bulatwhu for it.
- **Opening with an application on Linux** (#43): Linux Mint's package
  installer, given the `file://` address Skwir passed, said "File not
  found" and quit, so a .deb opened from Skwir did nothing. An
  application's `%u` and `%U` are now given paths wherever a file has
  one, as GLib gives them, and an address only where its entry asks for
  one (`X-GIO-NoFuse=true`); a line you typed and another file manager's
  actions keep their addresses. An application started to open files
  that ends in failure, at once or later, now says so ("… failed: it
  ended with status 1"), where it said nothing; so does a Mac's. Not
  yet tried on Mint. Thanks to @bulatwhu for it.
- **A GTK sheet's accent**
  ([ADR-071](docs/adr/071-the-desktop-s-colors-and-font-skwir-s-own-controls.md),
  amended; #42, #44): on niri with a Stylix `gtk.css`, the portal's
  stock blue replaced the accent the user's GTK 3 sheet names, which
  every GTK application there wears. An accent the sheet names, itself
  or through another definition, is now kept with its selection over
  the system's, under Automatic and GTK alike. GTK 4's sheet names none
  that can be read. Thanks to @benabraham for the report and the fix.
- **A folder shown, wherever it goes**: a folder above the one shown
  that moves is now followed. Skwir's own plans tell the folders below
  what they moved as each step lands, on every system and volume, a move
  to another drive included; another program's move is told by the
  system's watches wherever they can tell it. Where the system cannot
  tell where it went, the folder is said gone. Put in a trash, by Skwir
  or another program, a folder shown was shown inside the trash: its
  pane now says "This folder was moved to the trash.", and shows it
  again once it is brought back (Undo, Restore).
  On a Mac and Windows, a folder shown that moves is followed as on
  Linux, its tests run on GitHub's runners; a folder above it moving is
  tried under Wine on Windows, compiled only on a Mac. Windows refuses
  to rename or move a folder while a folder below it is open, as it did
  in 0.9.3, and the folder shown is held open by its watch and its
  listing ([ADR-149](docs/adr/149-a-folder-comes-back-with-its-volume.md),
  amended): before a step of Skwir's renames, moves, trashes or deletes a
  folder, Skwir now lets go of what it holds at or below it, 2 s at
  most, as Eject does, and takes it up again where the step put it, so
  Skwir's own moves go through (tried under Wine, not yet on Windows
  itself). What plugins watch (Git's folders, the trashes, the places,
  Usage) is let go of alike, by these moves and by Eject, and a file
  playing is let go of before a plan takes it however the plan spells
  its folder's case. Another program's move of a folder above one Skwir
  shows is still refused. The Git plugin follows a repository only
  while a pane shows it, no longer the last 32 it was asked of
  ([ADR-134](docs/adr/134-a-folder-s-files-marked-with-their-git-state.md),
  amended): on Windows, a repository browsed earlier no longer stops
  another program from moving or deleting it.
- **Files on the clipboard of a Mac and Windows**
  ([ADR-062](docs/adr/062-files-on-the-system-clipboard.md), amended):
  Copy and Cut put files on the system's clipboard on Linux alone, and
  a paste of what Finder or Explorer copied found nothing. Windows now
  reads and writes Explorer's formats, and a Mac Finder's items, its
  references followed to their paths away from the window, names kept
  as on disk. On Windows a cut ends both ways: Explorer pasting Skwir's
  cut ends it, and Skwir pasting Explorer's tells Explorer. An
  application that pastes Skwir's cut by copying the files (a zip
  folder, a phone) asks for the originals to be deleted: Skwir now
  removes them for good, at once, with no review and no Undo, but only
  what the cut held as it was made, read as it was cut; what was
  written, added or moved in since stays, and is named. Activity says
  the move. Only Skwir's own cut is so ended, once, and no agent or
  script can ask it. Skwir's files stay on the clipboard after it
  quits. On a Mac, files have no Cut, as in Finder: Cmd+C, then
  Option+Cmd+V (Move Item Here, in the context menu and the menu bar)
  moves what was copied, Skwir's or Finder's, and Finder moves Skwir's
  copy likewise; Cmd+V copies. Files Skwir copied that it then moves or
  renames are written on the pasteboard where they went.
  `clipboard_paste` takes `move` on every system. gpui's clipboard
  tests ran on GitHub's Mac and Windows runners; pasting in Finder or
  Explorer is not yet tried, and a Mac's keys and menus are compiled
  only.
- **The clipboard on Linux** (ADR-062): another application's cut that
  Skwir pasted is emptied from the clipboard once moved, while it still
  holds just those files, as on Windows. A paste in a window no longer
  moves the cut of a window closed since, once other files were copied
  elsewhere.
- **A Mac's Trash place**
  ([ADR-165](docs/adr/165-a-macs-trash-is-read-from-skwirs-mark-and-finders-records.md)):
  it listed nothing. It now lists Finder's trashes (`~/.Trash`, each
  volume's, iCloud Drive's), each item from where Skwir's mark or
  Finder's own records say it came, an item neither speaks of by its
  name alone. Restore puts an item back, making its folder again, and
  says why for one whose origin is not known; a restore and its Undo
  act on the item itself, never another of its name. Empty Trash
  unlocks locked items once a lock refuses, and leaves to Finder only
  what an administrator must remove. Where macOS refuses the trash, the
  place asks for Full Disk Access, with Open Privacy Settings. Skwir
  never writes nor removes Finder's records. Listing, restoring and
  emptying ran on GitHub's Mac runner, in a trash a test makes;
  `~/.Trash` itself is not yet tried.
- **Recent on a Mac and Windows**: the place and Jump's recent files
  read the desktop's list, which nothing writes there, so they were
  empty. A Mac now lists what Spotlight says was used in the last 30
  days, as Finder's Recents (its query checked on GitHub's Mac runner);
  Windows the files of its Recent folder's shortcuts, as Explorer's
  Recent files, none where you or an administrator turned the list off
  (tried under Wine). On every system, a list that cannot be read keeps
  the files shown, and says why.
- **Bookmarks with the system's**: on Windows Quick Access is Skwir's
  bookmarks: its pinned folders listed in its order with Explorer's
  names, a folder bookmarked is pinned and one removed unpinned, with
  Undo. A Mac's sidebar shows Finder's favorites,
  read-only, beside Skwir's own: removing one says Finder's sidebar
  keeps it. Each is read on a thread of its own, never waited for.
  Compiled only.
- **A Mac's menu bar**: a Mac's window had only gpui's Window menu. It
  now has Finder's: Skwir, File, Edit, View, Go, Window and Help, each
  item one of the window's commands with its key, dimmed where it
  cannot act now, and Services in Skwir's menu; ⌘Q, ⌘W and the rest work
  while the terminal panel has the keyboard. Compiled only. On every
  system, Quit and Close Window now act while a dialog, the palette or
  Settings is open, as the window's close button does.
- **Folders by the names your system shows**
  ([ADR-139](docs/adr/139-words-are-data-said-in-the-reader-s-language.md),
  amended): Explorer and Finder show the folders they make in your
  language (`Desktop` as "Bureau"); Skwir showed their names on disk.
  Rows, tiles, columns, the trail, titles and the sidebar now show and
  order them by the system's name, and a search or a filter finds
  either; paths, copies, renames and Properties keep the name on disk.
  Settings › General › Show folders by the names your system shows, on
  by default, takes effect at the next start; on Linux it does nothing,
  your folders being made in your language on disk. Compiled only: no
  Mac, and no Windows in another language, tried.
- **Searches by name ask the system's index**: off Linux a search by
  name walked every folder below its root, the system's index unasked.
  Windows Search and Spotlight are now asked beside the walk, on a
  thread of their own and cancelled with the search; what they name is
  taken as they answer, and the walk goes on for what they miss.
  Compiled only.
- **The terminal panel**
  ([ADR-019](docs/adr/019-terminal-panel.md)): PowerShell keeps its
  location apart from its process's folder, so the pane never followed
  it, on any system. Started from the panel, it now says where it is by
  a report of Skwir's own, keyed for the session, which nothing printed
  can forge (tried with PowerShell 7.6 on Linux). On Windows the panel
  and the pane now follow each other: cmd's folder is read from its
  memory, PowerShell's from its report, and a `cd` is typed only while
  the shell runs no program. Not yet tried on Windows.
- **Links into a network folder**
  ([ADR-083](docs/adr/083-a-copy-onto-a-camera-is-written-in-place.md),
  [ADR-077](docs/adr/077-a-remote-folder-is-a-mount-skwir-knows-is-remote.md),
  [ADR-086](docs/adr/086-servers-configured-in-the-tools-own-configurations.md),
  amended): a link in your home into a tablet's or a server's folder
  (`~/tablet`) was taken for this machine's. Copies to and from it now
  go by the tools they go by in the folder itself (rsync, rclone, GVfs,
  KIO), in batches; a move there is a copy to another volume; Move to
  Trash there, from the folder, a search or a script, asks to delete
  for good, as in the folder itself, where it failed; Replace deletes
  there only as its question said; a stopped plan waits for its server.
  Work reading through such a link runs in its server's lane, so a
  server that stops answering holds no other, and what a copy brings
  from two servers is read from each on its own. A link inside a
  server's folder that leads back to this machine is no longer said
  kept in the server's trash, where Move to Trash deleted it for good.
  Copies on the server of an rclone mount made again with other options
  no longer name the remote mounted before, and a user folder on a
  server that stops answering no longer holds the sidebar. Tried
  against servers run on this machine.
- **Proxies and metered connections**
  ([ADR-142](docs/adr/142-a-new-version-is-told-where-nothing-else-tells-it.md),
  amended): the update check, map tiles and the model of meaning went
  through no proxy, so each failed on a network that lets requests out
  only through one. Each connection now takes the proxy the
  `https_proxy` variables name, else the system's settings (the
  desktop's portal on Linux, a Mac's and Windows' own), HTTP or SOCKS,
  TLS kept end to end. The variables were tried through a local proxy
  on Linux and under Wine; no system's settings with a real proxy. A
  metered connection is now told on a Mac and Windows too (compiled
  only).
- **Drives plugged in by hand**: one rule on every system says which
  drives a copy writes through, file by file, and the sidebar draws
  removable: a disk on USB, FireWire or a card's slot, or a medium that
  comes out; never a drive inside the computer, a Thunderbolt one or a
  laptop's eMMC. On Windows a USB hard disk is now one, as a USB stick
  was, and a drive's label and BitLocker lock are asked away from the
  window, where a sleeping disk or a disc held it. A Mac now writes such
  a drive through, the volume written out whole at a copy's end, keeps a
  sparse file's holes, copies a compressed file whole, and lets go of a
  drive another program ejects rather than keep it "in use". Compiled
  only on a Mac; Windows' rule tried under Wine.
- **Where Skwir keeps what is installed, on a Mac and Windows**
  ([ADR-035](docs/adr/035-phase-5-built-on-linux.md),
  [ADR-045](docs/adr/045-plugins-from-outside-as-programs.md) and
  [ADR-093](docs/adr/093-models-from-providers-the-system-s-own-first.md),
  amended): plugins from outside, model packs and the map's places are
  kept in the system's folder (`~/Library/Application Support/skwir`,
  `%LOCALAPPDATA%\skwir`), no longer in `~/.local/share/skwir`. Each
  start moves what 0.9.3 kept there, name by name, nothing removed and
  nothing replaced; Windows' bookmarks go to `%APPDATA%\skwir`, merged
  with any there, and built grammars to `%LOCALAPPDATA%\skwir`. What
  stays is named in a notice, whose Show opens its folder, or on
  standard error for `skwir cmd` and `skwir index`; what is in use moves
  at the next start. Tested under Wine; not yet tried on a Mac.
- **Linux's own settings** (ADR-035 and ADR-086, amended): Share
  generated thumbnails wrote into `~/.cache/thumbnails` on a Mac and
  Windows too, a folder nothing else reads there, never trimmed.
  There Skwir now keeps the thumbnails it draws in its own cache, within
  512 MiB, cleared with it, and a preview's first picture is one kept;
  the setting is Linux's. Where servers are kept no longer offers KDE's
  network folders on a Mac and Windows: servers kept there are to be
  added to Skwir's list again.
- **On a Mac, too**: owners and groups are named by Directory Services,
  where they showed as numbers (checked on GitHub's Mac runner). A drop
  takes Finder's keys, Option to copy, Command to move, both to link,
  and its menu shows them. Properties show a file's access list;
  Settings' font lists, empty there, list the system's fonts; a film or
  a slideshow keeps the display on; indexing gives way to the machine's
  load, battery and memory pressure, at the system's lowest priority;
  Usage marks `~/Library/Caches` and your trashes as freeable. The rest
  is compiled only.
- **On Windows, too**: files drag out to other programs. Properties say
  where a download came from, and show a file's access list. Copy paths
  quotes them as PowerShell and cmd read them. The shares other
  programs connected appear among the servers, and copies within one
  rclone mount are made on the server. Settings' font lists, empty
  there, list the system's fonts. Indexing gives way to how busy the
  processors are, the power line and low memory, at the background
  priority. The display kept on for a film or a slideshow says why
  (`powercfg /requests`). Vim's `g c` goes to `%APPDATA%`, and Edit as
  text says it is not available on Windows yet, where it failed. Access
  lists, Copy paths, the fonts, `g c` and Edit as text ran under Wine or
  on GitHub's Windows runner; the rest is compiled only.
- **The channel for agents and scripts on Windows**
  ([ADR-043](docs/adr/043-agents-and-scripts-drive-the-window.md)): its
  pipe could be opened by any account, and one another account made
  first was taken for your Skwir. It is now yours alone, named by your
  account, and a script checks who serves it; another account's is said
  so. A busy channel no longer has `skwir cmd` run a command without
  the window. Tried under Wine, which keeps no accounts apart.
- **Windows Skwir opens keep the last order**
  ([ADR-130](docs/adr/130-groups-and-the-sort-from-one-list-of-criteria.md),
  amended): the switch, under Settings › Folders and views, was "New
  windows keep the last order"; it rules the window Skwir starts with
  and one it opens for another program, while New Window and Open in
  New Window take their pane's order either way. A folder that
  remembers its own order, a search by meaning and the Folders pane no
  longer set the order the next window takes.
- **Usage** marks a volume's trash as freeable only where it is yours,
  at the volume's top: a copy of a drive kept in a folder holds a trash
  that nothing empties.
- **Keeping your tabs, asked once**
  ([ADR-122](docs/adr/122-windows-of-one-program.md), amended; #48):
  what opens at startup stays a folder unless you choose otherwise, so
  the first time you quit, or close your last window, with two tabs or
  more, Skwir asks "Keep your 3 tabs for next time?". Keep and quit
  chooses the windows and tabs left open under Settings › General ›
  Startup; Quit leaves as before; it is not asked again either way, nor
  where you chose what opens at startup yourself, nor for an agent's or
  a script's Quit.
- **Updated while open, and Restart**
  ([ADR-142](docs/adr/142-a-new-version-is-told-where-nothing-else-tells-it.md),
  amended; #47): a package manager or a desktop's installer may
  replace Skwir while it runs. Skwir now says once, as you look at a
  window, that a restart finishes the update, and a helper of the new
  version that fails says the same rather than asking you to reinstall
  it. What it says has a Restart button, also in the command palette.
  Skwir quits and starts again, its windows and tabs as they were,
  whatever opens at startup; it does not while a copy, a move or a
  deletion runs, nor while a viewer's window is open, and says so.
- **A search left, kept for Back**
  ([ADR-166](docs/adr/166-a-search-left-is-kept-for-back.md)): Back
  to a search ran it again from scratch. The nearest search each side
  of a pane's history is now kept, its walk going on; shown again by
  Back or Forward, or typed again, it is drawn as it stands at once and
  searched again in place, what is no longer found taken out once the
  new run is whole. It is let go of with its step, its pane or its tab
  asleep, or after ten minutes unseen, and all panes keep 200,000 hits
  at most. A search of 100,000 hits is about 40 % quicker, and each
  hit a fifth lighter.
- **Hidden files placed and dimmed**
  ([ADR-132](docs/adr/132-a-folder-remembers-its-order.md), amended;
  #45, #46): Where hidden files go lists them among the others, as
  before, first or last, whatever the sort. How hidden files look draws
  them dimmed by default, their picture paler and their name whole,
  apart from a cut file, which fades whole; Marked puts a crossed eye
  on each, and Like other files draws them as before. A folder that
  remembers its order keeps where its hidden files go, and folders
  first, too. Thanks to @tstmax67 for both.
- **Diagrams**
  ([ADR-167](docs/adr/167-a-documents-picture-is-looked-at-alone.md),
  [ADR-168](docs/adr/168-a-diagram-is-drawn-on-its-page-and-made-to-read-there.md)):
  a Mermaid diagram is drawn in the font its page shows, on the page's
  ground and centred, each word and line made to read against what is
  behind it, more so where the desktop asks for more contrast.
  Settings › Reading › Diagram colors chooses Mermaid's themes, as
  GitHub shows them, or Skwir's colors. A picture of a Markdown, HTML
  or notebook page opens alone, to zoom and pan, by a click or its
  label among the links (Ctrl+Shift+O), and Escape gives the page
  back. A diagram's menu, by a right-click or the Menu key, opens it
  alone, copies it as a picture or its source, saves it as PNG or SVG
  beside the document, or shows its source in its place; a diagram
  the helper refuses says why. A .mmd or .mermaid file is previewed as
  its diagram, with a thumbnail, and a screen reader names a diagram
  by its title.
- **SFTP from where a login starts**: an address with no path
  (`sftp://me@host`) opens the folder the server starts a login in,
  your home, as ssh and FileZilla do, through sshfs, rclone and GVfs,
  where it opened the server's top. A server kept at its top stays
  there, and keeps its place in the sidebar.
- **Obsidian's embeds** ([ADR-029](docs/adr/029-links-in-text.md)): a
  file embedded in a note (`![[picture.png]]`) is looked for beside it,
  in the folder the vault keeps attachments in, then from the vault's
  top, never above it. A picture takes the size written after its name
  (`|300`), and an embedded film, sound or note is a line leading to
  it.
- **Keep Both's names**
  ([ADR-054](docs/adr/054-a-name-already-taken.md)): the dialog shows
  on each row the name Keep Both gives, and F2 or a click types
  another, refused at once where it is empty or taken.
- **The colors a desktop writes**
  ([ADR-071](docs/adr/071-the-desktop-s-colors-and-font-skwir-s-own-controls.md),
  amended; #47): Automatic reads `desktop-colors.toml` in the
  session's runtime folder first ([its format](docs/desktop-colors.md)),
  which Mandara writes, and follows it as it changes; Colors from says
  "Automatic (Mandara)". Its accent is kept, its outline drawn as faint
  lines, and it may name the ink on its accent and the terminal's
  sixteen colors.
- **Updates others make**
  ([ADR-169](docs/adr/169-a-release-publishes-patches-for-copies-others-update.md);
  #47): each release publishes the Linux tarball as a `.tar.zst` too
  and, from each of the five releases before it, patches of the files
  that changed, which Mandara's updater applies to the installed folder.
- **Signed checksums**
  ([ADR-170](docs/adr/170-a-release-signs-its-checksums-twice.md);
  #47): `SHA256SUMS`, which lists every other download, is signed
  twice: by Ed25519 (`SHA256SUMS.sig`) and by SLH-DSA, which a quantum
  computer cannot forge (`SHA256SUMS.slh-dsa-sha2-128s.sig`). The
  public keys are in `tools/release/release-keys.txt`, and
  [RELEASING.md](docs/RELEASING.md) says how to check them by hand.
- **Pictures and views that stay put**: a file being written, a
  download, keeps its picture, or its icon, until it is written no
  more, rather than a placeholder each second, and a file changed in
  place keeps its picture until the new one is made. A view at its very
  top stays there as entries arrive above it, a Today group after
  midnight.
- **gpui, from Mandara's** (#47): a paste or a drag of much data no
  longer freezes the window on Wayland, a protocol error no longer
  spins the CPU with no window left, a lost GPU is waited for without
  freezing the window, failed draws back off, render pipelines are
  built once a device rather than once a window (a later window's first
  frame about 16 ms sooner), and GPU memory is taken in smaller blocks
  (about 10 MB less for a window). Thanks to @theHamdiz, whose gpui
  patches these are.
- **AppImages**: a Skwir installed otherwise, run from an AppImage's
  terminal, no longer takes that AppImage for its own, its update
  notice and the drive index's hourly timer included.
- **Wasmtime 48.0.12**, which runs plugins from outside built as
  modules and grammars built as WebAssembly, fixes three advisories
  (RUSTSEC-2026-0691 to RUSTSEC-2026-0693). Skwir was open to one at
  most, where a module could stop its own helper: the one that could
  corrupt memory needs Wasmtime's Winch compiler, which Skwir does not
  use, and another needs its async support, which Skwir leaves off.
- **Translations**: the release's new messages drafted in French,
  Italian, Simplified Chinese and Portuguese.

## 0.9.3 (2026-12-10)

Skwir 0.9.3 finds pictures that look alike for you to review, shows a
file you go back to at once, and fixes five issues you reported. A
search by meaning comes as an unfinished preview to try, off until you
turn it on.

[Installation instructions](README.md#installing)

- **Find similar pictures**: copies resized, saved again or lightly
  edited are shown beside the picture they look like, in a review where
  you choose what goes to the Trash (from the palette).
- **Going back to a file shows it at once**, as you left it: the last
  four previews are kept a minute.
- **Indexing gives way to you within a quarter of a second.**
- **A command typed in the terminal panel is no longer erased** when
  the pane goes to another folder: the panel follows once it is run.
- **Copies and moves onto an Android phone over MTP keep the file**:
  thanks to @benabraham for it (#37).
- **A Mac's text fields take a Mac's keys** (Option for words, Cmd for
  the ends): thanks to @fireirohuncle for it (#38).
- **Open With lists a Mac's applications**: thanks to @fireirohuncle
  for it (#39).
- **Shift, Ctrl or both held as you drag files into another Skwir
  window decide the drop there**, as within one window: thanks to
  @chrizbee for it (#40).
- **A new window lists files as you left the last**: sorted, grouped,
  hidden files shown or not, the first one at startup too (Settings ›
  Folders and views turns it off): thanks to @l7v2uj for it (#41).
- **Open With on Windows** lists the applications Windows registers for
  a file.
- **Search by meaning, an unfinished preview to try**:
  `about:"summer holidays"` finds files whose names mean something near,
  in many languages. Turn on Index of Meaning in Settings › Plugins and
  fetch its model when asked (30 MB, from Skwir's own release); nothing
  else is sent or fetched. Settings › AI lists the models found and
  removes one you fetched.

**Changed from 0.9.2**: in a plan's review, Alt+U keeps the unsure steps
once none is kept, where it only left them out; the terminal panel
follows the pane only at an empty prompt; on a phone reached through
GVfs, copies are written in place, as on a camera, so extracting an
archive, saving a PDF or making a smaller copy there is refused; on a
Mac, a text field's words go by Option, no longer by Ctrl; a new
window starts in the order the last was left in, hidden files included,
where it started by name.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md).

### All changes

- **Similar pictures**
  ([ADR-091](docs/adr/091-derived-facts-are-fields-asked-ahead.md),
  [ADR-095](docs/adr/095-suggestions-and-organizing-end-in-reviewed-plans.md);
  the Cleaners and Index plugins): Find similar pictures to trash, in
  the palette, looks below the folder shown, as a task in Activity, for
  pictures that look alike, as copies resized, saved again or lightly
  edited do. The Index plugin reads a hash of each picture's looks from
  its smallest thumbnail (115 µs a thumbnail; none for a picture of one
  color). Of each group, the one with the most pixels is kept, then the
  one modified first; each other is offered for the trash with the one
  it looks like ("Looks like …, which is kept"), marked unsure and left
  out until you check it. A file with several names is one file. Agents
  and scripts may ask a distance (0 to 16 of the hash's 64 bits, 10 by
  default): on 48 made-up pictures of six kinds, each in 16 variants, it
  found 82 % of the copies and took no two unrelated pictures for alike;
  100,000 hashes are grouped in about a third of a second. On macOS and
  Windows compiled only.
- **Reviewing a plan** (ADR-095, amended): Alt+U leaves out the unsure
  steps or, once none of them is kept, keeps them all; which it does is
  read from the boxes as they stand, and its button says it ("Leave out
  the unsure", "Keep the unsure"), as a screen reader hears it. With no
  unsure step to check, it says so; with nothing kept, its hint names
  the keys bound to keep the unsure (Alt+U, ⌥U on a Mac).
- **Plans for agents and scripts** (ADR-095): a plan printed for a
  script (`skwir cmd` without `--apply`) or an agent says how sure each
  step is and why, the plan's threshold, and whether its review starts
  with the unsure left out. A plan given back as data keeps them, with
  whether it asks for your review and what each step's maker saw: a
  script's `skwir cmd apply_plan … --apply` of a cleaner's plan waits
  for your review, as the cleaner's own does, and each step stays held
  to what was seen, so a copy is left alone once the one kept is gone;
  the History and Undo count the steps that applied.
- **Previews kept**
  ([ADR-163](docs/adr/163-a-window-changes-in-one-frame.md)): the last
  four previews shown, of any kind, are kept up to a minute unseen (128
  MiB at most, as the window counts), so Back, Forward or a file
  selected again shows its preview in the step's first frame, with the
  files, as it was left and nothing read again; a file changed since is
  read again, and its tags, rating and comment are said as they stand.
  Kept, a preview rests: its pictures and pages leave the graphics
  memory, their pixels kept, and a film or a track is paused and its
  player closed, opened again where it stood. Never kept: a failure, the
  pinned track, a file on a drive being unmounted. It takes the place of
  the two pictures kept before
  ([ADR-146](docs/adr/146-a-picture-is-held-at-the-pixels-it-covers.md)).
  Four large previews kept took 1.0 to 2.4 MiB more memory, given back
  once let go of.
- **Indexing gives way sooner**
  ([ADR-092](docs/adr/092-the-harvest-is-scoped-and-yields.md)): a batch
  of files ends after 250 ms of reading, so indexing pauses for your
  input within about a quarter of a second, where a batch of PDFs, read
  by their helper, read on for 6 s or more without pausing.
- **Indexing reads what it needs**
  ([ADR-089](docs/adr/089-derived-indexes-are-harvested-in-skwir-s-own-run.md)):
  each file is read only for the indexes that want it. An index turned
  on later is handed what the others hold, read for itself alone, and
  goes on from where its last run stopped; a search relies on it once
  it holds every file. A reader of files updated (of slides, say) has
  only the files it reads read again, not every indexed file; until then
  they count as not read, and a search reads them as the walk would.
  The record of what was read is saved by appending what changed (20
  times less written over 200 saves), every 2,048 files or 30 s of
  reading; what a run reads waits on disk, not in memory, and the
  indexing thread gives back what it freed while it sleeps.
- **An index full among others** (the index of contents beside the
  index of meaning) says so beside its room on Settings › Index, with a
  warning mark, the page folded or not, while the other reads on: it
  learns nothing more, its searches walk, and raising its room indexes
  the rest. The warning goes once room is made, the room raised or the
  index made smaller (a folder left out, the texts' switch turned off).
  The page said so only once every index was full.
- **What an index holds stays true**: it lets go of what it held of a
  file it can no longer read (grown past Largest file read, or a read
  that failed), rather than answering from it; what Skwir's plans
  changed is applied to its record in order, two files swapped are read
  again, and a change an index was not told (turned off and on
  meanwhile) is read again for it.
- **The terminal panel and a line typed**
  ([ADR-019](docs/adr/019-terminal-panel.md), amended): when the pane
  went to another folder, the panel cleared what was typed at the prompt
  and not run, to type its `cd`. It now types its `cd` only at an empty
  prompt: a line typed is left as it is, runs in the folder where it
  was typed, and the shell follows once it was run or dropped with
  Ctrl+C. A line counts as run once the shell says so (fish's prompt
  marks, bash's and zsh's bracketed paste), so Alt+Enter, a completion
  or a history entry taken with Enter is not taken for one; in other
  shells, an Enter after Tab, Ctrl+R or with Alt waits for the next.
  Still edited: what is typed ahead while a command runs, and a prompt
  the shell fills itself (zsh's push-line); a continuation prompt (an
  open `for … do` in bash or zsh) looks empty, so the `cd` becomes a
  line of the block. On Windows the panel does not follow yet.
- **Phones over MTP** (#37,
  [ADR-083](docs/adr/083-a-copy-onto-a-camera-is-written-in-place.md),
  amended): onto a phone or a tablet through GVfs, a copy said done and
  left only `.skwir-copy-…/lock`, and a move lost its source too: the
  file, placed by its rename, was still listed in the staging folder
  under its new name as that folder was removed, which removed it on the
  device. A phone through GVfs (`mtp:`) is now written in place, as a
  camera is, reached through a link into GVfs's folder too; and wherever
  Skwir stages a copy, removing the staging folder leaves what was
  placed, under its old name or its new. On such a phone, extracting an
  archive, saving a PDF or making a smaller copy is refused, as on a
  camera, and a copy cut short by a crash leaves a partial file under
  its name. A copy in place, onto a camera too, takes back on failure
  only what it made, never a file another program put at its name
  meanwhile, and a run of `gio` that failed no longer leaves a part that
  Retry takes for the copy. Not yet tried on a phone: tests stand in for
  it. Thanks to @benabraham for it.
- **A Mac's text fields** (#38): Option and the arrows, Backspace and
  Delete go by words; Cmd and the arrows go to the ends, and
  Cmd+Backspace deletes to the start, as Control-K deletes to the end;
  Control-A, E, B, F, H, D and K act as in every Mac field. Ctrl and the
  arrows, Mission Control's, are no field's; Linux and Windows are
  unchanged. Not yet run on a Mac. Thanks to @fireirohuncle for it.
- **Open With on a Mac** (#39): it said "No applications found"
  whatever was typed. It now lists the applications in `/Applications`
  (and the folders of their makers there), `~/Applications`, their
  Utilities, `/System/Applications` and CoreServices, named as Finder
  names them; which open a type, and its default, are asked of Launch
  Services, away from the window. Always use for and Properties' Change…
  set the system's default, with Undo; Open itself stays the system's
  opener, which keeps a file's own application. Compiled only, not yet
  run on a Mac. Thanks to @fireirohuncle for it.
- **Open With on Windows**: it read Linux's desktop entries, found none
  and said nothing. It now asks Windows by the file's own extension, as
  Explorer does: the applications it recommends, then every other it
  registers, with its default, then those of the type's parents, and
  opens the file through the one chosen. Always use for and Properties'
  Change… show Windows' own Open with dialog, as no program may choose a
  default there, its Always box as Windows offers it, then say what
  opens the type, with no Undo; the dialog has a thread of its own, so
  menus and other files go on meanwhile. Opening a file (Enter, a double
  click) goes through the shell as Explorer does, no longer one
  PowerShell a file, and a file of a type no application opens shows
  the Open with dialog. Compiled only: Wine lists no applications.
- **Dropping into another window** (#40): a drag from one Skwir window
  to another, Shift (move), Ctrl (copy) or Ctrl+Shift (link) held since
  before it left the first window, always asked with the Move, Copy and
  Link menu: the second window was never told the keys. They now decide
  there too. On sway and other wlroots compositors, a key pressed or let
  go of during the drag is not told to any program, so hold it before
  the drag leaves the window. A key Skwir saw held as another program
  took the keyboard never counts for a drop from that program. On
  Windows, a drop from another program takes the keys Windows says the
  drag carries (not yet tried on Windows). Thanks to @chrizbee for it.
- **A new window starts in the last order** (#41,
  [ADR-130](docs/adr/130-groups-and-the-sort-from-one-list-of-criteria.md)):
  hidden files, like the sort and the groups, were a pane's, and came
  back after a restart only with General › At startup set to the windows
  and tabs left open. A new window, the first one Skwir opens included,
  now lists files as the last one changed was left: sorted and grouped
  alike, hidden files shown or not, as another program's dialog already
  did. Settings › Folders and views › New windows keep the last order,
  on by default, turns it off: a new window then starts by name, without
  groups, hidden files hidden. A window opened from a pane takes that
  pane's order, and a folder that remembers its order shows its own.
  Thanks to @l7v2uj for it.
- **Agents and scripts changing a setting**: a command for the window
  asked right after `settings.apply` (the tabs moved into the sidebar,
  then the sidebar focused) could act before the setting was taken in,
  as the setting is saved apart from the window; it now waits for the
  save.
- **An open menu fills in**: the right-click menu and the preview's More
  ask their sources again once one knows more, so "Open" becomes "Open
  With Preview" in place once the system answered for a type. The
  keyboard stays on its row (known by what it runs), an open submenu is
  rebuilt with what came, one about to open still opens, the ticks and
  stars you set stay, and a click acts on the row drawn where you
  clicked. More's Open With is there from the start.
- **rsync**
  ([ADR-078](docs/adr/078-copies-to-and-from-a-remote-go-in-batches.md),
  amended): an sshfs mount's rsync is taken for each use (up, down, a
  removal) only once a dry run of the very command it will run, with
  nothing to copy, does what Skwir asks, and its progress can be read; a
  check costs a login and changes nothing. One that refuses Skwir's
  options (macOS 15's own openrsync, Samba's 2.6.9, a 3.0) failed every
  batch, its copies then going one by one through the mount; such a
  mount now goes as it would without rsync. Of the rsyncs installed,
  the first that passes is taken (on a Mac, Homebrew's after the
  system's). On a Mac, sshfs mounts are now reached at all: Skwir's own
  by its record of them, one you made by the sshfs that made it
  (compiled only). A name rsync writes with an escape (a line break in
  it) is read back, so its progress is followed.
- **The log**: a notice whose texts run out of their row is said once in
  the log, not at every frame it stays on screen.
- **Search by meaning, a preview**
  ([ADR-094](docs/adr/094-vectors-in-two-tiers.md), amended; the Index
  of Meaning plugin, in Finding and overview, off by default): not
  finished, to be taken up again in a later release, and offered to try.
  `about:"summer holidays"` lists the files below the folder searched
  whose names, with those of their folders, mean something near the
  words, in many languages, best first (Relevance). The search's other
  terms filter them, and it shows the best 200 that pass, asking the
  index for 51,200 at most (the footer then says more may match, only
  where the index ranks more; and says so when the index went away
  mid-run, turned off). What plans change while it runs is followed: a
  file made to match is added, and Undo of a file or a folder trashed
  brings its results back with their scores. It never walks: it answers in the folders Settings › Index lists, once
  indexing has read their names, and its footer says when the index has
  not read the folder yet, read it in part or left it out; F5 asks
  again. `like:"notes/plan.txt"` lists the files nearest one in meaning,
  never the file itself, as Find Similar › By Meaning does from a file's
  menu. Renames are followed without reading a file again. On macOS
  compiled only.
- **What texts say, by meaning** (ADR-094): Also index what texts say,
  under Settings › Index › Index of meaning, off by default, adds the
  texts indexing reads, cut into passages of about 256 tokens, as much
  of each as you choose (16 KiB, 64 KiB by default, 256 KiB, 1 MiB or
  all of it, 2 MiB at most); a search by meaning then takes each file at
  its best, name or passage. On a set of made-up documents, the texts
  added little beside the names.
- **The model of meaning**
  ([ADR-093](docs/adr/093-models-from-providers-the-system-s-own-first.md),
  amended): fetched only when you ask, by Fetch on its line in Settings
  › Index or › AI, by Fetch the Model of Searches by Meaning in the
  palette, or by the question asked once a start while the plugin is on
  without it; an agent's call asks you first. It comes from Skwir's own
  release on github.com (30 MB: static-similarity-mrl-multilingual-v1,
  kept at 256 columns of int8) or, where that cannot be had or you
  choose so (Where the model comes from), from its authors on
  huggingface.co (436 MB), made smaller here; each file is checked
  against its pinned size and SHA-256, and the fetch shows in Activity,
  with Cancel. Nothing else is sent or fetched. The model is read when
  first used and let go of after three minutes. Settings › AI, a new
  page, lists every model on the computer, with what it does, its size
  and whose folder holds it, and Remove for one in your own folder,
  which asks first (a second click) and says what it frees. The index's
  vectors stay in the cache, counted in its room, for the model fetched
  again; another model's first run removes them. A model being removed
  cannot be fetched meanwhile, and one used by two plugins is not
  removed. Agents and scripts list and remove models by `packs.list`
  and `packs.remove`.
- **Translations**: the release's new messages drafted in French,
  Italian, Simplified Chinese and Portuguese.

## 0.9.2 (2026-12-07)

Skwir 0.9.2 changes the window in one frame, with nothing flashing in
between, lets the keyboard reach every part of the window and shows
where it is, and fixes two issues you reported.

[Installation instructions](README.md#installing)

- **No more flashes** when you go into a folder, go Back or Forward,
  follow a document's link or switch tabs: the files, the preview and
  the tab change together, in one frame, once each is ready.
- **A dark desktop's first frame is dark**, with no light flash at
  start: thanks to @l7v2uj for it (#35).
- **The keyboard reaches every part**: Alt and a letter takes it to the
  files, the sidebar, the preview, the player, the timeline, Activity
  or the address; F6 goes round the player pinned under the preview;
  Escape brings it back to the files; the part a key reached is
  outlined: thanks to @bulatwhu for it (#36).
- **Play, pause and skip from anywhere**: the palette's Player rows,
  keys of your own that work anywhere in the window, and the desktop's
  media keys act on what plays.
- **Group headings in the columns view**, in every column.
- **A new split takes the keyboard**, and closing it closes the pane you
  are in, as in Dolphin.
- **A desktop's white stays white on its blue selection** (Linux Mint,
  KDE's Breeze), its blue deepened rather than its text turned gray.
- **Copies over rsync 3.5.2 show their progress again**, and Retry
  after a server stopped goes on from what was copied.
- **A disk that is slow to mount no longer takes you back to it** once
  you have gone elsewhere: a notice says it is mounted, with Open.

**Changed from 0.9.1**: the `skwir-minimal` package is named
`skwir-base`, and an update moves over to it by itself (on Arch, read
the README before removing `skwir-minimal`): thanks to @l7v2uj for it
(#35); closing the split closes the pane you are in unless you chose
otherwise; Escape in the preview's player goes back to the files rather
than closing the preview.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md).

### All changes

- **A window changes in one frame**
  ([ADR-163](docs/adr/163-a-window-changes-in-one-frame.md)): the tab
  shown, a pane's files and the preview each keep what they drew while
  the next gets ready, and change together once each is, or as they
  stand 150 ms after what you did; the files wait for the preview, and a
  folder's first rows are drawn with their icons. What the preview is to
  show may be not known yet, which keeps what is drawn; nothing (a
  search with nothing selected, the Trash, Nearby) clears it with the
  files. The folder left keeps its selection drawn until it goes; in the
  columns view, a folder gone into changes with its first entry selected
  and that entry's preview. A folder's README shown when you enter it is
  not read again; going to another file and straight back keeps the
  first file's preview as it was (its scroll, page, zoom, the player's
  place); after a paste or a link the file under the cursor stays shown
  while the other names arrive. Each frame says what it draws, and `just
  frames-check` drives a window step by step (files, documents' links,
  Back and Forward, the columns and grid views, tabs, quick steps, a
  search, an empty folder), in the release's checks and the full
  workflow.
- **The look the desktop prefers, from the first frame** (#35,
  [ADR-071](docs/adr/071-the-desktop-s-colors-and-font-skwir-s-own-controls.md),
  amended): the portal's light or dark preference is read with its
  accent and contrast, followed, and kept in the cache, so a start on a
  dark desktop draws dark from its first frame (a first start with
  nothing kept still draws light until the portal answers). A portal
  that starts late at login leaves the look, accent and contrast as last
  known rather than light; the newest answer, the toolkit's or Skwir's
  own reading, says the look when the desktop switches. Thanks to
  @l7v2uj for it.
- **The keyboard reaches every part**
  ([ADR-164](docs/adr/164-the-keyboard-reaches-every-part-and-shows-where-it-is.md),
  #36): Alt+F, Alt+S, Alt+P, Alt+M, Alt+T and Alt+A take it to the
  files, the sidebar, the preview, the player (the pinned one, else the
  preview's), the timeline and Activity, showing a hidden part first and
  giving it the keyboard once it is in place; pressed again there, back
  to the files; Alt+D to the address. None on a Mac, where Option types:
  the palette offers each, and the Keyboard page keys of your own. F6
  goes round the pinned player and an open Activity too; Escape goes
  back to the files from every part, but peek, a viewer, the whole
  screen and another program's dialog, which it closes; in the preview's
  player it leaves the whole screen first and no longer closes the
  preview. The part a key reached is outlined in the accent until a
  press of the pointer, and the files' selection is drawn quietly while
  another part has the keyboard. Behind an open dialog the window's keys
  do nothing. Screen readers name the pinned player and its track.
  Thanks to @bulatwhu for it.
- **What plays is one player** for `ui.player`, the palette's Player
  rows and the desktop's media keys: the pinned player, else the
  preview's, a film's included for the window's own keys (the desktop is
  told of the pin and a track in the preview, as before). A row's + on
  the Keyboard page can give keys that work anywhere in the window.
- **Group headings in the columns view**
  ([ADR-131](docs/adr/131-headings-the-keys-reach-groups-folded-a-board-by-group-and-criteria-read-on-demand.md),
  amended): every column heads its folder's groups, the one at its top
  pinned; the folder shown's are the list's (a press selects the group,
  its menu, the keys stop on it, Left and Right fold and open it), and
  folds take files out under the columns too; a heading pressed in a
  column beside goes there with its group selected. Whatever asks a file
  of a folded group to be selected (going up, a heading or a band
  beside, a typed path, a followed link, Show in Folder, what a plan
  made) opens the group first. A tab in the columns view comes back
  scrolled as it was left.
- **A new split takes the keyboard and the commands**, and closing the
  split closes the pane you are in (Pane that closes: Active, the new
  default; Other and Right stay, and a choice already made is kept), so
  F3 twice puts the window back. A split put back at start shows its
  folder in both panes; a folder asked at start that cannot be shown is
  said once.
- **A desktop's selection colors** (ADR-071): where its text does not
  read on its fill (white on Mint-Y-Aqua's or Breeze's blue at 3:1), the
  text keeps its side and the fill gives way, its hue kept, rather than
  the text turning dark gray; where Skwir chooses the ink (on the
  accent, on a tag), what reads still decides, and which side only when
  both or neither do. A desktop whose accent is its selection draws both
  alike (Breeze Dark, adw-gtk3's dark look), but where no fill reads
  under white and stands out on the chrome (Mint-Y-Dark-Aqua). Five
  light palettes now draw white on their accent, deepened.
- **skwir-base** (#35,
  [ADR-041](docs/adr/041-pdfium-carried-and-what-each-system-brings.md),
  amended): the package every other depends on, `skwir-minimal` up to
  0.9.1, is `skwir-base` in Debian's, Fedora's and Arch's packages, the
  AUR's three bases and Nix (`minimal` kept as an alias). An update
  moves a system over by itself: Debian's and Arch's make
  `skwir-minimal` again, empty, depending on `skwir-base` (Debian's in
  oldlibs, which moves the mark of installed by hand), Fedora's
  `skwir-base` obsoletes and provides it. Who installed `skwir-minimal`
  by its name is told to keep `skwir-base` before removing it, by its
  description and, on Arch, by pacman as it installs or updates it
  (`sudo apt-mark manual skwir-base`, `sudo pacman -D --asexplicit
  skwir-base`). The empty packages a rename or a merge leaves ask their
  holder from below alone, so they never hold an update back once a
  release stops making them, and Arch replaces only their versions
  before.
- **rsync 3.5.2**: a copy to or from a folder mounted by sshfs, which
  rsync makes, told nothing of its bytes with rsync 3.5.2 (its counts
  carry a unit now): its bar, speed and time left stood still, and a
  copy cut short by its server sent every file again on Retry rather
  than going on from what was kept. Skwir's own tests now read what the
  installed rsync says.
- **No icon theme**: on a system without one, a folder gone to no
  longer waits for icons that never come.
- **A volume mounted late** (an encrypted disk, unlocked then mounted)
  no longer replaces what its pane shows when the pane went elsewhere
  meanwhile (a folder, Back, another volume asked), nor says "no such
  pane" when the pane was closed: the mount goes on, and its notice
  offers to open it.
- **A long file name in a notice** stays in its card: a name of one
  long word, wider than the card, is broken between its letters rather
  than drawn from left of the card, over its check mark.
- **Tests**: a test still running after fifteen minutes is ended and run
  again where retries are asked (a test binary under Wine has been seen
  never to exit).
- **Translations**: the release's new messages drafted in French,
  Italian, Simplified Chinese and Portuguese.

## 0.9.1 (2026-12-06)

Skwir 0.9.1 makes the index of contents answer at once after a pause,
reads large text files to their end, and fixes five issues you reported.

[Installation instructions](README.md#installing)

- **The first search by content after a pause answers at once**: it reads
  only the parts of the index it needs (5 ms rather than 250 ms on 2 GB
  of text, with a fifth of the memory).
- **Large text files are searched to their end**: logs and other text up
  to the index's Largest file read (128 MB at most) are indexed as they
  are read, never held whole, and `content:` finds a word past their
  first 8 MB. A file the index could not read is searched when you look.
- **Indexes of folders you no longer index are removed** at the next
  run, with what was read in them; a drive keeps its index until you
  forget it, plugged in or not.
- **Deleting a folder for good is safer**: a plan you reviewed leaves the
  folder alone when a file was saved in it since, and no deletion
  reaches into a drive mounted below the folder, even through a link.
- **Mounting a drive that asks for a password** opens the desktop's own
  password dialog rather than failing: thanks to @craciu25yt for it
  (#32).
- **Older graphics start in software**: where no graphics driver can
  draw Skwir's window (Intel's HD Graphics 2000), Skwir starts again,
  drawn in software: thanks to @TataruDev for it (#34).
- **LibreOffice previews work on Debian, Ubuntu and Mint** again:
  thanks to @TataruDev for it (#17).
- **The preview's header can be hidden**, in the panel, in peek and in
  the file viewer: thanks to @TataruDev for it (#33).
- **Back and Forward in the file viewer** (`skw`), to go back after
  following a document's link, to another folder too: thanks to
  @vbmithr for it (#31).
- **See where a link leads** in a document's preview, as a browser says.
- **Switching files no longer flickers** in the preview.

**Changed from 0.9.0**: the index of contents is built again once after
the update, in the background (its format changed); indexing walks each
indexed folder at least once a day, and again after Skwir or a reader of
files is updated. `content:` reads text files up to 128 MB, not 8 MB: a
search through a folder of large logs takes longer and finds more.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md).

### All changes

- **The index of contents in a new layout**
  ([ADR-090](docs/adr/090-content-is-answered-by-a-trigram-index.md)):
  each part of the index keeps its lists in blocks, each checked against
  its own hash, so a search reads a small summary, then only the lists
  it needs; the lists it read are kept for the next searches, 16 MB at
  most. On 2 GB of text, the first search after the index is opened, or
  let go of after three minutes unused, takes 5 to 7 ms rather than 250
  ms, and about 50 MB rather than 240 (36 ms with nothing in the disk's
  cache). The index is built again once after this update, in the
  background. Its parts are merged one file open at a time; a merge
  that cannot be made (no room, too many files open, a file gone) keeps
  the index for the next run, which an index found damaged, by a run or
  by a search, is built again at.
- **Large text files**
  ([ADR-089](docs/adr/089-derived-indexes-are-harvested-in-skwir-s-own-run.md)):
  a text file past about 700 KB is read for the index as a stream, to
  its end, up to Largest file read, never held whole (100 MB in 0.19 s
  and 2.4 MB of memory); one of 2 to 8 MB was indexed by its first 2 MB
  alone, so a word past them was missed in an indexed folder. `content:`
  reads text files to 128 MB (8 MB before), a line of 16 MB at most, and
  stops within a file as soon as the search is cancelled. In an indexed
  folder, the files the index could not read are searched too, several
  at once, as the walk would; those the search cannot read either
  (larger than 128 MB, not readable, a line too long, a document its
  reader could not read: an encrypted or damaged PDF) are counted in the
  footer's "N files not read" again.
- **Indexes of folders no longer indexed** are removed at the next run,
  with the record of what was read in them, and so are those 0.9.0 left
  behind; a folder indexed on its own, then inside a folder chosen since,
  loses its own.
- **A drive's index of contents follows the drive**: it is kept by the
  drive's own identity, as skwird knows it, rather than by where and as
  what device the drive was mounted, so a stick plugged into another
  port is not read whole again, and two sticks taking turns in one port
  keep an index each. It stays while the drive is kept, plugged in or
  not, and goes only when you forget the drive in Skwir, never because
  skwird's list happens to lack it; a drive also among the indexed
  folders keeps its index then. A copy of a drive's whole contents
  (skwird's twin) is not read, nor another card put where a drive was
  while skwird is not running. Settings › Index lists a drive Skwir keeps
  that skwird no longer indexes (skwird lost its list, or it was
  forgotten elsewhere), with Keep Again and Forget.
- **Indexing walks each indexed folder at least once a day**, rather than
  trusting skwird's journal alone, and again after Skwir, an index or a
  reader of files is updated; a reader's new version reads every file
  again.
- **A plan reviewed before it applies that deletes a folder for good**
  ([ADR-095](docs/adr/095-suggestions-and-organizing-end-in-reviewed-plans.md),
  amended): an agent's or a script's. When the plan is proposed, Skwir
  notes what the folder holds; at Apply, a folder in which anything was
  saved, changed or removed since is left out, nothing of it deleted, and
  said so; otherwise exactly what was noted is deleted, so a file saved
  while the folder is being deleted stays, with the folders holding it.
  Each such step is held to what was seen until its removal begins,
  unless an earlier step of the plan acted inside the folder, and a
  Retry, or a plan going on by itself, holds the steps it never reached
  to what was seen too. A folder that is a drive, or holds one, is never
  entered (a btrfs subvolume is no drive); on Windows each file is
  deleted through its own handle. A Retry of a deletion that began
  removes only what its first run listed, and a retried file deletion
  that removed nothing is compared again. On 100,000 files the deletion
  takes about 12 % longer (1.9-2.2 s against 1.7-2.0 s).
- **Deleting a folder for good**, your own as a plan's, no longer reaches
  into a drive or a server mounted below it when the folder is reached
  through a link (`~/m` leading to `/mnt`, or `/tmp` on a Mac, which the
  system lists as `/private/tmp`), and refuses a folder that is itself a
  mount: the mount table is asked about the folder's real path.
- **Programs opened from Skwir**
  ([ADR-002](docs/adr/002-ui-budgets-revisited.md), amended): files, web
  and mail links and map locations open through the desktop's opener
  (xdg-open, `gio open`, KDE's, a Mac's `open`), started as every
  program Skwir starts, without the Vulkan driver filter Skwir sets for
  itself, which could leave a game or a 3D program opened from Skwir
  without the driver of its card; so does the skwird engine a search
  starts. Skwir sets the filter before anything else starts.
- **The terminal panel** says when its shell is not installed, instead
  of opening and closing at once; a shell chosen in Settings starts
  where it was found (a Mac's Homebrew too), and with none, your own
  shell starts, as before 0.9.0.
- **Drives that ask for a password** (#32): mounting, unlocking,
  unmounting or locking a volume the system keeps for an administrator
  (an internal disk's partition) asks udisks itself, so the desktop's
  authentication dialog asks for the password, and waits for it ten
  minutes; Cancel there cancels; where no program runs to ask, Skwir
  says so, and an encrypted volume unmounted but left unlocked says that
  too. Thanks to @craciu25yt for it.
- **Software rendering where no graphics driver can draw** (#34, ADR-002):
  the first window that cannot open starts Skwir again in place, once,
  drawn in software (lavapipe, kept through Skwir's driver filter), and
  the machine is remembered in the cache, so later starts draw in
  software at once until its graphics drivers change;
  `SKWIR_SOFTWARE_RENDERING=1` asks for it from the start (Linux).
  Thanks to @TataruDev for it.
- **LibreOffice in the sandbox** (#17, ADR-031): what a program's own
  installation folder links to in `/etc` is readable to it, so
  LibreOffice's previews (spreadsheets, and Pages for Word and
  OpenDocument texts) convert again where the distribution keeps its
  configuration there (Debian, Ubuntu, Mint). Thanks to @TataruDev for
  it.
- **The preview's header** (#33): Folders and views › Previews has two
  settings, Header above the preview and Header in peek and the file
  viewer, each with its command; a right-click on the panel's or peek's
  header hides it.
  Hidden, Properties starts with the file's name and type. Thanks to
  @TataruDev for it.
- **Back and Forward in the file viewer** (#31, ADR-151): Alt+Left and
  Alt+Right, the keyboard's and the mouse's own keys, and arrows in its
  top row, as the main window's, disabled until it has gone somewhere; a
  document's link to a file in another folder is followed there too, and
  a request for a tab shows in the viewer itself. Thanks to @vbmithr for
  it.
- **Where a link leads**: in Markdown, HTML reading mode, EPUB, email
  and PDF previews, a label in the bottom corner says where the link
  under the pointer goes (moving to the other corner when the pointer is
  there): a file by its path from the document's folder, or with `~`,
  its section after `#`; a web address cut in its middle; "Page 2" for a
  PDF's own link.
- **The preview keeps the file you left until the next is ready** (up to
  150 ms, as the folder view does): no frame with the next file's name
  over an empty toolbar, in the panel, in peek and in the file viewer,
  quick steps by key included; a film or track left is paused at once.
- **Translations**: the release's new messages drafted in French,
  Italian, Simplified Chinese and Portuguese.
- **Dependencies**: compatible updates, Wasmtime 48.0.11 among them.

## 0.9.0 (2026-12-04)

Skwir 0.9.0 finds words inside your documents, at once from an index of
your folders where you keep one; it runs programs from their menu, and
takes the files Ark and other programs write where you drop them.

[Installation instructions](README.md#installing)

- **Searches inside documents**: `content:` finds words in PDFs (200
  pages read in half a second), office files, slides, spreadsheets,
  e-books, email and DjVu.
- **An index of contents**, off until you turn it on: your folders read
  while you are away, Skwir open or closed (Hyprland and sway too), so a
  search by content answers at once and says what it could not read.
- **Cleaners** find duplicates, empty folders and old downloads. Their
  plan says why each file goes, with a box to keep it, and leaves alone
  a file changed since you looked.
- **Run and Run in Terminal** for a program or a script, and a choice of
  what a double-click does with one: thanks to @FengZhongShaoNian (#26)
  and @craciu25yt (#29) for them.
- **A right-click menu in every text field**, and room beside the list's
  rows: thanks to @FengZhongShaoNian for them (#26).
- **Files dragged out of Ark** land where you drop them, as do others a
  program writes there: thanks to @craciu25yt for it (#28).
- **The columns view fills the pane**, at one width you drag.
- **On the Mac, applications and other packages open** rather than
  showing what they hold: thanks to @yogibaba for it (#25).
- **Brazilian Portuguese**: thanks to @LeonamMiiller for it (#27);
  European Portuguese drafted over it.
- **A preview follows its file renamed**, on the page where it was.
- **A band with Ctrl toggles what it covers**, as Ctrl+click does.

**Changed from 0.8.0**: on Linux, a double-click on a program no longer
shows it in Skwir's own viewer: it says the file is a program, with Run
and Run in Terminal (Settings › General › Opening files). `content:`
matches what a document says, not its bytes. A band with Ctrl toggles
what it covers, where it added it; Shift adds. Three plugins are new
(Index, Index of Contents, Cleaners), on as Turn on what later versions
add says. Fill thumbnails and Continuous scrolling moved under More
settings; Also while Skwir is closed is among the essentials. `skwir cmd
--apply` of a plan that asks review waits for your review. On Debian and
Ubuntu, `sudo apt upgrade` updates Skwir again.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md). Homebrew installs the Mac's: `brew install
skwir-org/tap/skwir`.

### All changes

- **Searches inside documents**
  ([ADR-091](docs/adr/091-derived-facts-are-fields-asked-ahead.md)):
  `content:` matches what a document says where a plugin of Skwir's
  reads its kind for the preview: PDFs (their text, through the PDF
  helper), Word and OpenDocument texts (Skwir's own readers), RTF and
  the other formats Pandoc reads, PowerPoint and Impress presentations
  (the slides shown, a slide a part; speaker notes left out),
  OpenDocument spreadsheets (the visible sheets, read as they stream),
  Excel workbooks, EPUB, FB2, MOBI and AZW3 (Palm books named `.pdb`,
  `.prc` or `.pdc` too, a protein's `.pdb` still read as text), email
  and DjVu; any other file's bytes, as before. A document that cannot
  be read matches nothing. A PDF's or a DjVu's text is asked of its
  helper without drawing a page: a 200-page PDF in 0.25 to 0.51 s
  (PDFium, Poppler and MuPDF, debug builds). The text read is kept in
  the cache (Room for what is read), never in memory.
- **An index of contents**
  ([ADR-089](docs/adr/089-derived-indexes-are-harvested-in-skwir-s-own-run.md),
  [ADR-090](docs/adr/090-content-is-answered-by-a-trigram-index.md),
  [ADR-092](docs/adr/092-the-harvest-is-scoped-and-yields.md); the
  Index and Index of Contents plugins, in Finding and overview):
  Settings › Index lists the folders indexed (Documents, Pictures,
  Videos, Music, Desktop and Downloads until you choose others, with Add
  Folder… and Remove; never the home folder itself, and a folder holding
  some indexed takes their place), each with its state ("checked … 2
  files read, 0 not"). Index in the background is off by default: files
  are read when a search asks, or with Index Now in the palette, which
  reads at once. While idle reads them, at the lowest priority, while
  you leave the window alone and the computer is not busy, on battery
  or short of memory; Always while open reads on battery too. Each file
  is read once for every index, up to 16 MB (Largest file read); what
  the exclusions keep from the index, and a private folder, are left
  out, the Index page saying why a folder is not read (private, kept
  from the index, on a server, not found). Where skwird keeps a folder,
  a run reads only what its journal says changed, rather than listing
  every folder and every file; what Skwir itself renames or moves there
  is followed, not read again. A search by content in an indexed folder
  then answers from the index for half an hour after it was checked,
  its footer saying when and how many files below it could not be read
  (too large, or unreadable), and walks what the index does not hold;
  a word in more than a tenth of its files, or a folder not checked
  lately, is searched by the walk, which finds what other programs saved
  since. Pictures, sound, video and archives there are no longer
  searched by their bytes. Also while Skwir is closed, among the
  essentials, adds an entry to your service manager that runs `skwir
  index` a few minutes after you log in, then hourly, reading while you
  are away: by the compositor's own idle notice on Wayland (Hyprland,
  sway; checked on sway), X11's screen saver, logind's hint where the
  desktop sets it, and the system's idle time on macOS and Windows
  (compiled only). A drive you said yes to when plugged in is read for
  what it holds too, with indexing in the background on. The Index page
  says when the index of contents is full and learns no more, and the
  index lets go of its memory three minutes after its last use. Pause
  Indexing, Resume Indexing, Forget the Index and Index Status are in
  the palette. Measured on a home of 2.7 million files (10.6 GB of
  text): an index of 1.5 GB built in five minutes; a rare word found in
  0.39 s where the walk took 15 s, though the first search after the
  index is opened takes 2.8 s to read it; searches held back a quarter
  of a second at most while the index's parts are merged. Built on
  Linux; macOS and Windows compiled only.
- **Cleaners**
  ([ADR-095](docs/adr/095-suggestions-and-organizing-end-in-reviewed-plans.md),
  the Cleaners plugin, in Power tools): Find duplicates to trash, Find
  empty folders to trash and Find old downloads to trash, in the
  palette, look below the folder shown as a task in Activity, with
  Cancel, and propose a plan you review before anything moves, which
  Undo takes back whole; asked again for a folder being looked through,
  one says it is under way. Duplicates have the same contents: files of
  one size are compared at both ends, then hashed (the Index plugin
  reads the hashes: where it is off, the cleaner says so); the copy
  modified first is kept, hard links are one file, and empty files are
  left out. An empty folder holds nothing, not even a hidden file, or
  only empty folders; every folder that is a place (the sidebar's, the
  desktop's own, a bookmark) is kept. Old downloads are files in
  Downloads untouched for 90 days: neither modified nor made, renamed or
  moved there since, whatever date they carry, so an archive just
  extracted there is not old; never one still being written. None looks
  through a link, what is hidden below the folder, a private folder or
  one the exclusions keep from searches, and a network folder, which
  keeps no trash, is refused.
- **Reviewing a plan**
  ([ADR-095](docs/adr/095-suggestions-and-organizing-end-in-reviewed-plans.md),
  amended): where a plan's steps say how sure their maker is, as a
  cleaner's do, each shows why ("The same as 2025 trip/beach.jpg, which
  is kept", "Untouched for 120 days") with a bar and a box: Space keeps
  or leaves out a step, Leave out the unsure (Alt+U) leaves out those
  under the plan's threshold, and Enter applies what is kept as one
  action Undo takes back. A step shown left out has no box, and Apply
  leaves it out. A plan you review, a cleaner's or an agent's,
  is held to what was seen as it begins: a step whose file is gone,
  replaced, changed or unreadable since leaves it alone and says so
  ("Left out: “report.pdf” changed since the plan was made"); a link is
  held to itself, not to what it leads to. The History and Undo count
  what applied, and an agent's or a script's answer names each step
  left out and why. What a cleaner found is reviewed however it was
  asked: `skwir cmd --apply` of such a plan proposes it in the window
  and waits for your answer, and is refused with no window open.
- **Run and Run in Terminal**
  ([ADR-159](docs/adr/159-a-program-is-run-from-its-menu.md)): a
  program, a script or an AppImage you may run offers both after Open in
  its menu. Run starts it in its folder, in the background; Run in
  Terminal opens your terminal there, which stays open on your shell
  once it ends. The menu reads no file: it offers them where the file's
  run bit is yours and its name says it may be a program, never for a
  picture or a library marked executable. Thanks to @FengZhongShaoNian
  for it (#26).
- **What a double-click does with a program** (ADR-159, amended):
  Settings › General › Opening files › Opening a program: Open it (the
  default: a script shows in its editor), Ask each time (Run, Run in
  Terminal, or Open in its application), or Run it. Only one file opened
  alone counts, that is a program by its contents (a `#!` line, an ELF
  or Mach-O executable) and whose name says it may be one (a link's own
  name too): a photo of an exFAT drive marked executable, or an
  `invoice.pdf` that is a program, never runs, and Enter on several
  programs opens each as its type. On Linux, a program nothing opens
  says "… is a program", with Run and Run in Terminal. Skwir's own
  viewer opens a file only where it was made the default for its type,
  and no longer shows "No preview" for a program; Open With still lists
  it. Linux and macOS (the Mac's compiled only); Windows' Open runs a
  program, as before. Thanks to @craciu25yt for it (#29).
- **A program that does not start says what is missing** (ADR-159,
  amended): a script whose `#!` line names an interpreter that is not
  installed says "its first line names … to run it, which is not there",
  not that the script is gone; a first line ending as on Windows, and a
  program built for a system with another loader (NixOS's usual case),
  say so too. Run, Open With's applications, custom actions and every
  helper go through it. A program Run started in the background that
  fails says so as it ends ("“….sh” failed: it ended with status 127"),
  with Run in Terminal to see what it wrote; one that succeeds, or that
  you stopped, says nothing, and custom actions run in the background
  now leave out one you stopped too.
- **A right-click menu in every text field**: the address, a rename, a
  dialog's fields, a setting's, the palette: Undo, Redo, Cut, Copy,
  Paste, Delete and Select all, each where it acts, with its keys beside
  it; the Menu key and Shift+F10 open it at the caret. A secret is never
  cut or copied. Thanks to @FengZhongShaoNian for it (#26).
- **Tab and Shift+Tab move through a menu's rows**, as in GTK's menus,
  where they left the menu open and moved the keyboard behind it.
- **Room beside the list's rows**: 12 px at their start, and 12 px and
  the scroll bar's gutter at their end, where a right-click opens the
  folder's menu and a band can begin. The columns view's columns keep it
  too. Thanks to @FengZhongShaoNian for it (#26).
- **The columns view fills the pane**
  ([ADR-160](docs/adr/160-the-columns-fill-the-pane-at-one-width.md)):
  every column is one width (the folder shown's a quarter wider), and as
  many whole columns stand in the pane as fit, a wider pane showing more
  of the path, the last taking what is left; with no folder under the
  cursor, the folder shown's column reaches the pane's edge. A divider,
  the right edge of a column as in Finder, sets the width when dragged;
  a double click on one, or Reset column widths in the palette, gives
  back 240 px. The width is remembered with the window. Lines are drawn
  between columns only, and a band works in every column: one in a
  column above selects what is under it, files arriving meanwhile
  included, and goes to its folder with them selected.
- **Files another program writes where you drop them**
  ([ADR-161](docs/adr/161-files-another-program-writes-where-dropped.md)):
  what Ark drags out of an archive is extracted into the folder you
  drop it on, or the pane's, on Wayland and X11, as Dolphin asks it;
  X11's direct save (XDS, Engrampa's) saves there too. A failure is said
  in Skwir's words, and what was written is selected once listed (Ark's
  arrives unselected). On Windows, virtual files are written into the
  folder, a name taken getting " (2)": their writing was tested under
  Wine, the drop itself compiled only. On the Mac, file promises are
  received the same way, compiled only. Thanks to @craciu25yt for it
  (#28).
- **On the Mac, applications and other packages are files**
  ([ADR-158](docs/adr/158-a-package-is-a-folder-shown-and-opened-as-one-file.md)):
  a folder macOS shows as one file (`Mail.app`, an `.rtfd`) is shown and
  opened as one: Open hands it to the system, Show Package Contents
  looks inside, and files dropped on an application open with it (an
  agent or a script names the application by its whole path, and an
  opener that fails says so). Its type is the system's ("Application"),
  for `type:` and `kind:` too; a search, the index, the cleaners and the
  timeline never enter one, and Usage draws it as one block. Copies,
  moves, the trash and sizes take it whole, as before. Its tests pass on
  GitHub's macOS runners. Thanks to @yogibaba for it (#25).
- **A preview follows its file renamed**
  ([ADR-162](docs/adr/162-a-preview-follows-its-file-renamed.md)): F2,
  Undo or another program renaming the file shown no longer reads it
  again: a PDF stays on its page with the same reader, a long log at its
  row, a picture at its zoom; only a new type (`.log` to `.txt`) is read
  again. A tag or a mode changed on a document shown no longer makes its
  next page fail ("document changed; reopen the preview").
- **A Word, OpenDocument or RTF file is read by its type**, not its
  name, as the other previews are: one saved under another name (an
  OpenDocument text named `.bin`) is still shown as a document.
- **A band with Ctrl toggles what it covers**, as Ctrl+click toggles one
  entry (Cmd on a Mac, with Shift too or not): what was selected is
  taken out while covered and comes back once the band leaves it. Shift
  alone adds, as before. The keys count as the band is pressed, and the
  cursor ends on the last entry covered.
- **Deleting for good without the question**
  ([ADR-034](docs/adr/034-the-sidebar-is-the-users-and-the-trash-a-place.md),
  amended): Settings › General › Deleting › Ask before deleting
  permanently, on by default. Off, Delete Permanently (Shift+Delete),
  Delete in the trash and Empty Trash apply at once. Move to Trash in a
  network folder, which has no trash and so deletes for good, still
  asks.
- **The essentials**: Also while Skwir is closed is among them, as it
  changes what your system runs; Fill thumbnails and Continuous
  scrolling moved under More settings, and stay in the grid's View menu
  and the reader's own button.
- **Brazilian Portuguese**, a draft of every message, with a glossary
  for its reviewers and the desktop entries' words: Automatic speaks it
  on a Brazilian system. Thanks to @LeonamMiiller for it (#27).
- **European Portuguese**, a draft over Brazilian
  ([ADR-139](docs/adr/139-words-are-data-said-in-the-reader-s-language.md),
  amended): a region's catalog keeps only what it says otherwise
  (ficheiro, guardar, ecrã…: about a third of the messages), the rest in
  Brazil's words with Portugal's plurals and quotes. A reader's catalogs
  follow CLDR's parent locales, so Angola, Mozambique and Cape Verde
  read Portugal's before Brazil's. French, Italian and Simplified
  Chinese drafts cover every new message.
- **The pill of a file being written reads over any picture**: at a
  tile's corner it stands on a ground the look works out to read over
  black and white alike; the board's cards and the columns draw it too.
- **A viewer's window** (`skwir view`) has the main window's buttons
  alone: its card's own × is gone, and Escape, Ctrl+W and Ctrl+Q close
  it.
- **Ctrl+G in an Open or Save dialog** puts the dialog in your window's
  folder, so it follows you by itself again after, and says why where it
  cannot go.
- **A folder that is a place** (a drive's root, a bookmark) is drawn as
  its place before its own `.directory` icon, in every view and dialog,
  as the sidebar draws it.
- **The icon grid's filter keeps the keyboard**, so an input method's
  text reaches it and a screen reader hears what is typed; the arrows
  move the grid's highlight from there.
- **Another file manager's action on the folder's background** reads
  "Run “Open Terminal” in the folder shown (PCManFM-Qt, Caja)" in the
  palette, apart from the one for what is chosen.
- **A film GStreamer cannot play** names its bad and ugly sets only
  where one of them is missing, and otherwise only what is missing.
- **`skwir cmd`, `skwir view` and `skwir index` without the window**
  hold off what a later version adds, as the window would, writing
  nothing.
- **On the Mac**, fixes the full checks found on GitHub's runners: a
  program Skwir runs and waits for was taken for ended as soon as it
  started, and stopped; a copy of a read-only file with attributes (a
  tag, a download's mark) failed; a rename FSEvents tells in two halves
  lost its row and its selection (the name gone is now looked for by
  its file's number, or its other half waited for 250 ms where the
  volume cannot say); Usage counted a folder it could not read as
  watched; the exclusions' rules naming a file beside a folder (a
  `target` beside a `Cargo.toml`) missed it in another case, in tag
  counts and the timeline, as on Windows. Renaming a file by the case of
  its name alone no longer shows it twice, on Windows too.
- **On Windows**: undoing a replace, or a trashing, restores the very
  Recycle Bin item it made, where it restored what was trashed last from
  that path (an undone replace brought back the copy, the original left
  in the bin); a message naming a public path is no longer withheld from
  agents for a name Windows refuses within it.
- **A tag's place** is complete only once the places its count found
  are in it: a listing could end before them.
- **Usage** shows a folder the same whatever order its subfolders finish
  counting in: what it keeps (the 64 heaviest entries, then up to 16
  folders holding the most files) is decided once every file is
  counted, where the other items changed with that order.
- **`skw -`** never removes a file made since under the name of what it
  read from its input (ext4 gives a freed number again at once).
- **The Linux packages**
  ([ADR-041](docs/adr/041-pdfium-carried-and-what-each-system-brings.md),
  amended): each relation between Skwir's own packages names the
  release's version, so an update never mixes two releases' packages.
  On Debian 13, a plain `sudo apt upgrade` updates Skwir from 0.7.2 or
  0.8.0 where GVfs's backends are not installed, nothing removed or kept
  back (`skwir-remote` depends on `gvfs-backends`, `kio-fuse` or
  `sshfs`). The README says how yay and paru update `skwir-bin` from
  0.7.2. Checked in Debian 13's, Ubuntu 24.04's, Fedora 44's and Arch's
  roots at a test version: each tier installed, and 0.8.0's and 0.7.2's
  packages updated.
- **The full checks on every system**: every test passed on GitHub's
  Linux, macOS and Windows runners on 2026-12-03 (4,785, 4,137 and
  3,739), with the window's checks, the readers', the Mac's reveals and
  the Linux packages; the tests have a type database wherever they run,
  and a shared runner reports the bench's budgets rather than failing
  them.
- **The notices**
  ([ADR-063](docs/adr/063-the-notices-are-kept-with-the-source.md),
  amended) carry each crate's own licence files, and, after the
  licences, what linked crates carry of others' code, each text once.
- **Dependencies** updated within their ranges (jiff 1.1, zbus 6.6,
  rustls 0.23.48 among them); calamine 0.39 for RUSTSEC-2026-0628
  (crafted `.xls`, `.xlsb` and `.ods` files made 0.38 panic or allocate
  without bound); sha2 0.11.3 and pin-project-lite 0.2.19 in place of
  yanked releases; the packages' notices made again.

## 0.8.0 (2026-11-30)

Skwir 0.8.0 runs your own programs from its menus, unfolds a folder
tree in the sidebar and gives a folder an icon of its own; its plugins
and its Linux packages now come in groups, so you keep as much of it as
you choose.

[Installation instructions](README.md#installing)

- **Custom actions**: your own programs in the menus, the palette or a
  key, and those other file managers keep: thanks to @FengZhongShaoNian
  for it (#16).
- **A folder tree in the sidebar**, F7 unfolding Home, the drives and the
  servers: thanks to @TataruDev for it (#17).
- **Plugins in groups**, and a question asked once: keep everything, or
  the essentials only: thanks to @l7v2uj for it (#15).
- **Linux packages by group**, in three tiers: `skwir-minimal`, `skwir`
  and `skwir-full`.
- **Folders drawn as their places** in every view (Downloads, Pictures, a
  drive): thanks to @chrizbee for it (#20).
- **A folder's own icon**, kept in its `.directory` as Dolphin keeps it
  (Linux): thanks to @chrizbee for it (#22, #24).
- **An Open or Save dialog goes to your window's folder** (Linux): thanks
  to @chrizbee for it (#21, #23).
- **On the Mac**, Show in Finder from another program selects the file in
  Skwir, once chosen for it: thanks to @BleedingDev for it (#18); copies
  onto a FAT drive no longer fail on `._` files: thanks to @Artawower for
  it (#19).
- **A format GStreamer cannot play** says which plugin it lacks.

**Changed from 0.7.2**: the Linux packages are split. The program is in
`skwir-minimal`, `skwir` depends on its tier's packages, and
`skwir-documents` holds what `skwir-djvulibre`, `skwir-mermaid` and
`skwir-math` held: they stay as empty packages, so that an update
removes nothing (on Debian and Ubuntu, update with `sudo apt
full-upgrade`). The WebAssembly helper (on Arch, Poppler's reader too)
is `skwir-full`'s, and `skwir-bin` is the release's Arch packages.
Nix's `default` no longer has the
WebAssembly helper or GStreamer's bad and ugly sets: `full` does, or
`withWasm = true` and `gstPlugins`. If you never turned a plugin on or
off, Skwir asks once, in a message that stays, how much of it to keep.
`plugins.list` gives each plugin's `group` in place of its `category`.
The folder tree stays off until F7, or Settings › Folders and views ›
Folder tree, turns it on. Activity's work is called operations.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md). Homebrew installs the Mac's: `brew install
skwir-org/tap/skwir`.

### All changes

- **Custom actions**
  ([ADR-152](docs/adr/152-custom-actions-run-a-program-on-what-is-chosen.md)):
  your own programs, on Settings › Custom actions, run on what is chosen
  from its menu, the preview's, the palette (Run “Open in my editor”) or a
  key (`custom-actions.run`). Each says what it shows for (files, folders,
  both, the folder shown), for how many items and which types, its menu
  group, its submenu (one of yours, or one the menu has, such as Open
  With) and an icon of your choosing, among Skwir's and the icon theme's
  (none by default). Its command takes `%F` for every chosen path, or `%f`
  to run once for each; no shell reads it (`|`, `;`, `$`… are refused
  outside quotes; `sh -c "…" sh %F` runs one), and its field says what it
  runs as you type it ("Runs “editor” once, given every chosen item.").
  It runs in the background, as an operation in Activity (with Cancel;
  `%f`'s runs a few at once), in a terminal (closed with its program
  unless kept open), or with its output copied. Open With › Add Custom
  Action… opens a new one's form, filled from the selection. The actions
  Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt and Caja keep are offered
  too (Caja's where kept as files, not tried with Caja itself), named in
  your language where their files say it, each with its tick or with why
  it is left out (a program not installed, a condition Skwir does not
  read); the palette names their file manager ("Run “Count Lines”
  (Nemo)"). An agent's question names the action it would run, and an
  agent runs none in a private folder. Thanks to @FengZhongShaoNian for
  it (#16).
- **Every list in Settings edits a row in one form** over the page (custom
  actions, map tile servers, the shortcuts as records): its choices as
  buttons or a dropdown, its lists hung under their field, `?` in a text
  field listing what it takes, a kept secret with Forget. A form takes its
  own keys above Settings, and a choice only a newer Skwir knows is shown
  and kept, the rest of its list still yours to edit.
- **Plugins in groups**
  ([ADR-153](docs/adr/153-plugins-in-groups-and-how-much-of-skwir-is-asked-once.md)):
  Essentials, Documents and reading, Audio and video, Maps, 3D and
  circuits, Tags and notes, Remote folders, Finding and overview, and
  Power tools. A plugin is on when its group's switch (Essentials has
  none) and its own tick are; a group switched off withdraws its plugins
  and deletes nothing (tags stay on the files). Settings › Plugins lists
  them by group, each folded with its line, its count and what it lacks
  ("… not found — …: skwir-media installs it"); plugins from outside are
  under From outside Skwir. Turn on what later versions add, on by
  default, decides once what an update brings: off, nothing comes on by
  itself, and what came is marked New. Asked once, in a message that
  stays: "Skwir has many features, all on now. Keep them all, or start
  from the essentials?", with Keep everything, Essentials only (with
  Undo) and Choose…; never by `skwir view`, `skwir cmd` or `skwir mcp`,
  nor where the settings file cannot be written. Such questions (updates,
  a drive's index, this one) now wait their turn, one at a time. Agents
  have `plugins.groups` and `plugins.set_group`; `plugins.list` gives
  `group` in place of `category`. Thanks to @l7v2uj for it (#15).
- **A folder tree in the sidebar**
  ([ADR-154](docs/adr/154-a-tree-of-folders-under-the-places.md),
  [ADR-155](docs/adr/155-folders-unfold-in-the-sidebar.md)): off until F7,
  Settings › Folders and views › Folder tree (Under each place, In its own
  section, Off) or a heading's menu (Folder Tree) turns it on. Under each
  place, Home, Documents, a drive or a server unfolds where it stands; in
  its own section, a Folders section holds Home, the drives and the
  servers. A click or the arrows show a folder in the files (F6 to the
  sidebar, then the arrows, Left and Right folding and unfolding); a
  folder's menu there acts on it (Open in New Tab, Ctrl+Enter, Paste, New
  Folder); F5 there reads its folders again. What was unfolded comes back
  at the next start, but folders on other drives and servers come back
  folded until opened, unless Reopen folders on other drives and servers
  is on (reading them may wake sleeping drives). Expand to the folder
  shown unfolds down to the folder the files show, even under a folded
  place. Thanks to @TataruDev for it (#17).
- **A folder that is a place is drawn as its place** in the grid, the
  list, the columns and the tree: Downloads, Pictures and the user's
  other folders with the sidebar's icon, a volume's mount point as a
  drive, a link to one as it, with its link mark (on Windows and macOS,
  the system's picture of it, compiled only). Thanks to @chrizbee for it
  (#20).
- **A folder's own icon**
  ([ADR-156](docs/adr/156-a-folder-keeps-its-own-icon-in-its-directory-file.md),
  the Folder icons plugin, in Tags and notes): Change Icon… on a folder
  chooses one of the icon theme's icons (its grid opens on the folder
  icons), or a picture, kept as
  `Icon=` in the folder's `.directory`, where Dolphin keeps it, its other
  lines as they were; Undo puts the file back. It is drawn in every view
  and, for Home, the user's folders and the bookmarks, in the sidebar; on
  a server, only where thumbnails are read. Linux's alone for now. Thanks
  to @chrizbee for it (#22, #24).
- **Every icon picker offers none** as a row of its own above the grid,
  whatever is typed in its filter: No icon for an action or its submenu,
  The theme's folder in Change Icon….
- **A dialog goes to the folder of your window**
  ([ADR-157](docs/adr/157-a-dialog-goes-to-the-folder-of-your-window.md)):
  in an Open or Save dialog Skwir answers for another program, Ctrl+G
  goes to the folder of the Skwir window you used last, Back where it
  was; with Dialogs follow your windows on (Settings › General, off by
  default), coming back to the dialog from one of your windows takes it
  there, unless you went to another folder, selected files or typed a
  filter in it. Linux's, as these dialogs are. Thanks to @chrizbee for it
  (#21, #23).
- **On the Mac, Show in Finder from another program**
  ([ADR-140](docs/adr/140-skwir-shows-files-for-other-programs-while-it-opens-folders.md)):
  once Skwir is chosen as the Mac's file viewer ([the
  guide](docs/guide.md#macos-show-in-finder)), a file revealed opens its
  folder with it selected, files of one folder together, its name as the
  disk spells it; an app is selected, not entered; a sandboxed program may
  reveal files too, without Skwir becoming its documents' default.
  Checked on GitHub's macOS 15 runners, in an app built there from the
  source (`just macos-dev`, `just macos-reveal-check`), and by its author
  on a Mac. A folder revealed still opens rather than being selected in
  its parent, and macOS 27 refuses every way tried to choose a default for
  folders. Thanks to @BleedingDev for it (#18).
- **On the Mac, `._` files are left to macOS** where it keeps a file's
  attributes in them
  ([ADR-028](docs/adr/028-companion-files.md), amended): on a FAT or exFAT
  drive, an SMB share, a FUSE or network mount, a copy, rename, move or
  deletion leaves them to the system, which keeps them in step; copying
  onto a FAT drive failed for every file with attributes, a download's
  mark among them. On the Mac's own disk, a `._` file another system left
  is carried with its file. Compiled here; its test on a FAT image is for
  the full workflow's macOS job, which has not run yet, and no Mac has
  tried it. Thanks to
  @Artawower for it (#19).
- **A film or a sound GStreamer has no plugin for** says so: "Playing
  this needs a GStreamer plugin that is not installed: MPEG-2 Transport
  Stream demuxer. GStreamer's bad and ugly plugin sets bring most
  formats; skwir-full installs them." A build from the source leaves the
  package out, Nix's names its `full` variant and `gstPlugins`, and one
  that carries its GStreamer (Windows, macOS, the AppImage) says only what
  it lacks. Audio and video's row on Settings › Plugins says when
  GStreamer's bad or ugly set is missing, and what it would play ("More
  formats: Windows Media (WMV, ASF) and others").
- **The Linux packages by group, in three tiers**
  ([ADR-041](docs/adr/041-pdfium-carried-and-what-each-system-brings.md),
  amended): the same in Debian's, Fedora's and Arch's: `skwir-minimal`
  (the program and the archive helper), `skwir-documents`, `skwir-media`,
  `skwir-maps-models`, `skwir-remote`, `skwir-tools`, `skwir-print`,
  `skwir-heif`, `skwir-tree-sitter`, `skwir-wasm`, `skwir-poppler` and
  `skwir-mupdf`, held to one table (`tools/package/packages`). `skwir`
  depends on the first nine, skwird recommended (optional on Arch);
  `skwir-full` adds the last three and GStreamer's bad and ugly sets.
  Skwir's own files, as
  Arch installs them: `skwir-minimal` 125.2 MiB, `skwir` 213.2,
  `skwir-full` 238.4. A helper missing is named by the package that
  brings it, on Settings › Plugins and in the previews ("… not found —
  …: skwir-documents installs it"), or by its flag in a Nix build. The
  AUR's `skwir-bin` unpacks the release's Arch packages, each `-bin` and
  `-git` package with its suffix (`skwir-minimal-bin`). `skwir-djvulibre`,
  `skwir-mermaid` and `skwir-math` stay as empty packages depending on
  `skwir-documents` (Debian and Ubuntu all three, Arch the last two), so
  that an update removes nothing; Fedora's `dnf upgrade` replaces them.
  On Debian 13, a plain `apt upgrade` keeps Skwir back where GVfs's
  backends are not installed yet (Debian's `gvfs-backends` recommends a
  `wsdd` Debian 13 lacks): `sudo apt full-upgrade` updates it, removing
  nothing. An AUR helper updates in one go; yay shows pacman's file
  conflicts before it succeeds. Each tier installed, and 0.7.2's packages
  updated, in Debian 13's, Ubuntu 24.04's, Fedora 44's and Arch's roots
  (`just package-try`: `apt-get full-upgrade`, `dnf upgrade`, one `pacman
  -U`, nothing removed). The AppImage, the tarball,
  Windows' and the Mac's builds are one bundle each, as before. Thanks to
  @l7v2uj, whose question started it (#15).
- **Nix**
  ([ADR-124](docs/adr/124-the-nix-package-in-nixpkgs-manner.md),
  amended): a flag a package (`withDocuments`, `withMapsModels`,
  `withRemote`, `withTools`, `withPrint`, `withTreeSitter` and `withWasm`
  new, the engines' flags following `withDocuments`); `default` is the
  `skwir` tier, `minimal` the program and its archives, `full`
  everything.
- **Operations**: the work Activity shows is called an operation (Cancel
  all operations, An operation needs an answer); what one runs keeps the
  word action. Activity's strip says "working…" for one that cannot tell
  how far it went, not 0%.
- **A program not installed** says so where it is started (an
  application, Run Command, a custom action): "exo-open is not installed",
  not the words of a file gone.
- **On the Mac** (compiled only): a terminal runs a command from a script
  it opens (Terminal, or `$TERMINAL`), and Skwir waits for its end:
  custom actions, Run Command and applications that ask for a terminal;
  a program found installed (Homebrew's) is the one started.
- **On Windows** (compiled only): a custom action in a terminal runs in a
  console of its own, closed with its program or kept open through
  PowerShell, which Wine lacks, so it never ran.
- **Dependencies** updated within their ranges (zip 9.9.0, plist 1.10.5,
  mail-parser 1.0.3 among them); the packages' notices made again.

## 0.7.2 (2026-11-27)

Skwir 0.7.2 brings skwird 0.3.0, and opens servers and devices once they
are mounted, however slowly their tool lists them.

[Installation instructions](README.md#installing)

- **skwird 0.3.0 comes with Skwir**: removing Skwir on Windows stops the
  engine its copy of skwird runs and takes back only the logon task that
  copy registered, leaving a skwird installed on its own alone; updating
  stops the older copy's engine first (from 0.7.2 on). The Linux tarball
  carries skwird's own Linux build, and Skwir's Fedora repository now
  lists skwird, as its Debian and Ubuntu ones do.
- **A server or a device opens once it is mounted**: Skwir waits for the
  folder a tool says it mounted, where it said it was not there (a watch
  over MTP, until a refresh: GVfs lists a mount a moment after saying so).
- **A key's passphrase is asked as one, in every language**: GVfs's
  questions are read in its daemon's language, so a passphrase, or a
  code, is never offered to be remembered as a server's password.
- **Where GVfs runs without its FUSE bridge** (gvfs-fuse not installed),
  a server opens with another tool at once, rather than asking a password
  and failing.
- **The viewer's Open With entry** says what kind of program it is and
  what it does in French, Italian and Simplified Chinese.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md). Homebrew installs the Mac's: `brew install
skwir-org/tap/skwir`.

### All changes

- **Mount points as the system lists them**: Skwir's runtime folder is
  named with its links resolved, so on macOS (where `$TMPDIR` is under
  `/private/var`) an sshfs or rclone mount is found where it was made.
- **An fstab entry** is waited for once `mount` ends, and one still being
  tried (NFS's `bg`) says so rather than showing its empty folder.
- **Servers' configurations** read again when their folder is replaced
  whole, not only when it first appears.
- **GVfs never gives a proxy the server's login**: a WebDAV proxy's
  password is asked each time, and a proxy that asks a user name Skwir
  cannot give ends the attempt, so another tool is tried.
- **Ejecting a server** reads nothing on the window's thread.
- **Windows' zip**: replacing its folder needs only `skwird.exe stop`;
  deleting it, `logon remove --if-mine` first. The same steps come before
  `brew uninstall --cask skwir` on a Mac.
- **Checks**: `just remote-check` runs every part and names each that
  failed; the Windows tests under Wine end what Wine leaves behind; the
  repositories read rpm 6's signatures.
- **Dependencies** updated within their ranges.

## 0.7.1 (2026-11-26)

Skwir 0.7.1 shows a file's preview from a terminal, and brings skwird, its
index of names, with its packages.

[Installation instructions](README.md#installing)

- **A file's preview from a terminal**: `skwir view notes.md`, or `skw
  notes.md`, shows it in a window of its own: the arrows step through its
  folder (or through the files given, `skw *.jpg`), `F` shows it on the
  whole screen, `Ctrl+P` prints it through Skwir's own Print dialog, and
  its More menu opens it in another application or shows it in Skwir.
  `skw -` shows what is piped in; with no file, the system's dialog asks
  which. With Skwir open, the window is that Skwir's and opens at once;
  otherwise it is a program of its own that starts only what showing a
  file needs. Either way the terminal waits until the window closes.
  Skwir's Open With offers it for every file, as skwir view
  ([ADR-151](docs/adr/151-a-file-is-viewed-in-a-window-of-its-own.md)).
- **skwird comes with Skwir**: the Windows and Mac builds and the Linux
  tarball carry it; the `.deb` and `.rpm` packages recommend it, and
  Skwir's apt repository lists it for Debian and Ubuntu (Fedora's once its
  package is signed); the AUR lists it as optional. Where it is missing,
  Settings › Index says so and how to get it, and a search that went
  through the folders says `no index` in its footer.
- **`skwir FILE` opens its folder with the file selected**, as Show in
  Skwir does from the viewer.
- **Lighter at start**: the release build lays out again what a start runs,
  the file manager's and a viewer's (idle memory 82.7 → 76.5 MiB, a
  viewer's own program 73 MiB, measured on a headless display).
- **The Mac app is sealed once**: in every Mac build to 0.7.0, a library of
  GStreamer's framework was signed again after the framework was sealed, so
  macOS could call the app damaged. Checked on Linux as `codesign` checks
  it; a Mac's own check comes with Homebrew's cask.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md).

### All changes

- **The viewer** (ADR-151): a viewer's window is a kind of window of its
  own (never recorded for the next start, nor where a launch or an agent
  goes); its card's header is its top row, the window's buttons at its
  ends; what it offers is each command's to say, as for dialogs (Open With,
  Print…, Properties, a document's links, Show in Skwir; nothing that
  changes files); what it says is drawn over its card. A launch hands its
  files to the Skwir running (a bus name on Linux, a pipe on Windows) in two
  steps, the launch confirming, and only the caller's own spool of standard
  input is ever removed; Skwir's internal interface answers only calls
  addressed to its own instance name, never through FileManager1's.
- **Printing in a viewer** asks Skwir's dialog first (as shown or as a
  booklet, the pages, a printer or a PDF), and a PDF saved says so there.
- **skwird beside Skwir** (ADR-050): looked for on `PATH` first, then
  beside Skwir's own program; carried in the Windows installer and zip
  (its uninstall takes back skwird's logon task), in the Mac app
  (`Contents/MacOS`, signed with the app) and in the Linux tarball (built
  from skwird's source in the tarball's root); every archive checked
  against `tools/package/skwird.lock` before it is read. The AppImage
  carries none: its files end with Skwir, and skwird outlives its last
  client by a minute.
- **Skwir's apt and dnf repositories** list skwird's own packages, each
  suite its own (ADR-142); an `.rpm` the repositories' key did not sign is
  left out of Fedora's.
- **The viewer's Open With entry**, skwir view, declares
  `application/octet-stream` alone: it takes no type from the
  applications that open it. `skw` works through a link to the AppImage.
- **Dependencies** updated within their ranges; the packages' notices made
  again.

## 0.7.0 (2026-11-25)

Skwir 0.7.0 answers searches from skwird, its own index of file names: at
once where the index can prove its answer, checked by Skwir as always. A
removable drive can be indexed too, once you say so, and a word is found
however its accents are written.

[Installation instructions](README.md#installing)

- **Searches answered from skwird's index**: installed apart
  ([skwird 0.2.0](https://github.com/skwir-org/skwird/releases/tag/v0.2.0)),
  skwird keeps your home's names indexed: at once and up to date below a
  folder kept live, after a half-second check elsewhere. Skwir checks every
  file it names, and the footer says what an answer rests on. Without
  skwird, searches walk as before.
- **Settings › Index**: the folders kept live (your folders and bookmarks,
  those you add), and whether a search starts skwird.
- **Removable drives indexed, once you say so**: Skwir asks once as a drive
  is plugged in, or a drive's menu has Index Its Names. The index stays on
  this computer, and Eject lets skwird go of the drive first. Needs skwird
  0.2.0.
- **A word found however its accents are written**: `café` finds a name
  written with a combining accent, as macOS often writes them, and a Greek
  word is found whatever its final sigma.
- **A copy that cannot fit is refused before its first byte**: a file over
  a FAT drive's 4 GiB, and a copy onto a removable drive is written through
  as it goes.

**Changed from 0.6.1**: a search of `/` leaves out `/proc`, `/sys` and the
Nix store (`excluded:true` searches them), and a btrfs snapshot below the
folder searched; the home folder is written `~`.

**Windows and macOS builds to try** come with this release too, made on
Linux and never run there: please [try them and tell us what
happens](docs/HELP-WANTED.md). On the Mac, the app's GStreamer framework
fails macOS's check of its signature, so macOS may say the app is damaged:
try it after `xattr -dr com.apple.quarantine skwir.app`. Every test now
runs under Wine before each release, which fixed eight of Windows' own
bugs.

### All changes

- **Names indexes behind one seam** (ADR-150): a search asks every index of
  names that runs (skwird's, a plugin of its own, and plocate's database)
  how far it covers the folder searched, and takes the strongest proof:
  live (every change heard), checked (changes looked for first), or as of a
  time (plocate). What an index names is checked as any found file is; its
  holes (a folder denied, a mount below the root, a network mount) are
  walked. Sizes and modification times are asked of an index where it holds
  them live. The footer names the index an answer rests on.
- **skwird's plugin**: the connection made at a search, never at start, one
  per search and given up on with it, an engine that says no hello within a
  few seconds let go of; its Secrets kept out of the index; the folders kept
  live sent as differences, from the Index page's list (Your folders,
  Bookmarks, Added by you) or a folder's menu (Keep Live for Searches); a
  switch for whether a search starts an engine.
- **A search of `/` shown as you type** where the index asked first answers
  it at once, and `/proc`, `/sys` and the Nix store left out of searches as
  indexes leave them out (two categories of Settings › Exclusions); a btrfs
  snapshot (snapper's, timeshift's, btrbk's) passed over below the folder a
  search, a tag count or the timeline starts at, and walked with
  `excluded:yes` or when searched in (ADR-125).
- **The tags index checks a folder from an index's journal**, and Usage
  measures from an index's folder totals where it holds them live, kept
  current by its journal (ADR-150).
- **Names in both forms** (ADR-150): a term is matched as typed, composed
  and decomposed (NFC and NFD), in a search, a filter's words, the name
  filter and `/`; with case ignored, a final sigma is a sigma. An index is
  trusted for such a term only where its engine says it matches alike
  (skwird 0.2.0's `names-both-forms`); plocate is asked each form, a
  sigma as a wildcard, in UTF-8 whatever the locale (under a Turkish one,
  `file` missed `FILE.txt`).
- **Removable drives** (ADR-150): asked once per drive, by the identity
  skwird gives it, as it is plugged in while skwird runs, or from a drive's
  menu (Index Its Names); the drives kept listed on Settings › Index, each
  with Forget; Eject asks skwird to let go of a drive, within a few seconds,
  before unmounting it, as does an unmount another program announces.
- **Of two reads of a file, the later stands**: a search, a tag's place, the
  shelf and Recent files no longer show a file renamed and back as two rows,
  lose one, or keep its old size or tags until opened again.
- **A folder sorted by a date or a size is shown once its files are read**,
  without waiting for their tags and ratings (ADR-121): grouping `/nix/store`
  by Modified took 11.6 s in a debug build, 9.3 of them waiting.
- **Pictures**: a PNG's or a TIFF's part zoomed in is read alone, not the
  whole picture (ADR-146).
- **Copies to a drive**: a file larger than its drive holds (a FAT drive's
  4 GiB) is refused by the Copy and Move checks before its first byte; a copy
  stopped there keeps its partial for Retry without holding the drive busy
  at an Eject; a copy onto a removable drive is flushed as it is written.
- **The "writing" mark ends by itself**, after a program puts a file's time
  back (removing a picture's position did) (ADR-135).
- **A drag from another program after a drop of Skwir's** onto an XWayland
  window or a program that ended at the drop is taken for what it is, with
  its menu (Hyprland; gpui patch 0092).
- **A name's direction controls shown wherever a path is said**: a file
  or folder named with a right-to-left override can no longer read
  reversed in a plan's review and its step lines, the deleting dialog, Run
  Command, Print's Save as or a Save field's completions.
- **Agents**: a call refused says why ("would make the system reach another
  machine"), naming nothing the agent did not send, where it read
  "(private)".
- **A type no system names** is said by its extension in Open With ("Open
  ZQX9 files with") and in a printed listing's Type column, never by its id.
- **A remote mounted by a FUSE program that names no subtype** (davfs2,
  older sshfs) is taken as a network folder, with a lane of its own; a
  KDE network folder Skwir keeps for a server is named without `?`, `#`
  or `%`, which KDE read as part of its address.
- **On the Mac**: a copy Homebrew's cask installed says nothing of new
  versions itself (ADR-142), the cask (ADR-075) waiting for a build whose
  signature macOS accepts; `skwir` started through a link, as Homebrew puts
  it on the PATH, finds the app's helpers, its type database and its
  licences.
- **On Windows** (tried under Wine): a drive's watches let go of when Eject
  asks (ADR-149); programs started inherit none of Skwir's handles; paths
  said with `\` in the sidebar, the address field, Recent files, a group's
  heading and skwird's lists; a date range's last instant on Windows' clock;
  a printed listing named after a place whose name Windows refuses
  (`kind:image`).
- **Tests under Wine before each release**: `release-check` runs every
  crate's tests under Wine, built once (ADR-053).
- **Dependencies** at their newest releases their dependents allow (notify
  9, hyper 1.13, zip 9.8.2, anyhow 1.0.105 among them).

## 0.6.1 (2026-11-23)

Skwir 0.6.1 shows pictures sharp at every zoom and reads JPEG XL, HEIC, AVIF
and camera raw files itself. A folder whose drive or server goes comes back
with it, phone films play upright, and the window speaks Italian, as a draft.

[Installation instructions](README.md#installing)

- **Pictures sharp at every zoom, and quick to step through**: each is decoded
  for the pixels it covers, the next one read ahead and the last two kept; a
  tall or very large picture stays sharp zoomed in.
- **JPEG XL, HEIC, AVIF and raw files**: JPEG XL read by Skwir itself; HEIC
  and AVIF with the new `skwir-heif` package (`libheif` on Arch; the AppImage
  carries its own); a camera's raw file by the full-size photo it carries.
- **Comic and PDF pages zoomed in are drawn sharp**, however tall the page.
- **A folder comes back with its drive or server**: its pane says the drive
  went, with Mount, Unlock or Connect, and shows the folder again once it is
  back, whoever mounted it. Skwir holds nothing open on a drive you can
  unplug, so an unmount is not refused because of a folder it shows.
- **Phone films play upright**, as their thumbnails show them.
- **Italian**, as a draft, in the window, the desktop entry and the software
  centre's page: thanks to @M0Rf30 for it (#14).
- **A file dialog keeps the size you drag it to** on tiling compositors.
- **Plasma's Qt colors and fonts outside Plasma** (`QT_QPA_PLATFORMTHEME=kde`).

**Changed from 0.6.0**: Skwir's Eject and Disconnect leave the panes where
they are, with Mount or Connect, where 0.6.0 sent them home; on an Italian
system the window speaks its draft; JPEG XL needs no ImageMagick.

**Windows and macOS builds to try** come with this release too. They are made
on Linux and have never run on either system: please [try them and tell us what
happens](docs/HELP-WANTED.md). Skwir itself is for Linux, as in 0.6.0.

### All changes

- **A picture is held at the pixels it covers** (ADR-146): the preview decodes
  a picture for the device pixels it covers, at the cheapest scale its decoder
  offers, and shrinks it once; a picture larger than the bound (16.7 million
  pixels) is decoded whole at the bound, and the part shown is decoded again
  sharp when zoomed in, a JPEG's rows alone; one larger than the graphics
  card's largest texture is drawn in pieces. A progressive JPEG shows a first
  view, its eighth, while it decodes. Stepping through pictures shows one up
  to a tenth short at once and sharpens it when the steps stop; the next
  picture is read ahead from the first step, and the last two are kept for a
  minute.
- **Pictures Skwir reads itself** (ADR-148): JPEG XL through jxl-oxide, in
  bands and regions, its eighth read alone for a first view; HEIC and AVIF
  through a new optional helper, `skwir-heif` (libheif, libde265, dav1d;
  LGPL), from their tiles where zoomed in and their own thumbnail first, in
  the Debian, Ubuntu and Fedora packages (HEIC on Fedora needs RPM Fusion's
  `libheif-freeworld`), Arch's `skwir` with `libheif`, the Nix package and
  the AppImage; a camera's raw file (Nikon, Canon CR2 and CR3, Sony, DNG,
  Pentax, Samsung, Panasonic, Fujifilm) by the full-size JPEG it carries,
  turned as the camera says. A raw file that carries none, and HEIC where the
  helper cannot run, go to the thumbnailers and ImageMagick as before.
  Windows and macOS show these by their thumbnails still.
- **A page shows what it covers** (ADR-147): a comic's, a PDF's or a DjVu's
  page zoomed past its whole is drawn by its engine only where it shows,
  plus a margin, so text stays sharp at 400 % on a dense screen and a very
  tall page (a webtoon) opens.
- **A folder comes back with its volume** (ADR-149): a pane whose drive is
  unmounted or removed, or whose server is disconnected, says so in place of
  its files, with Mount (Unlock for a locked drive, Connect for a server) and
  Go Home, and shows the folder again once the volume is back, mounted by
  Skwir or by any other program (on Windows, as the window comes to the
  front). Skwir's own Eject and Disconnect leave the panes there too. A
  folder on a drive you can unplug, or on a server, is read by its path and
  never held open between reads, so another program's unmount is not refused
  because of it; when GNOME or KDE asks to unmount one, Skwir first lets go of
  what it previews, plays or keeps the terminal in there, and names a copy of
  its own still under way, with Cancel. An sshfs server whose connection is
  lost says so as a folder of it fails, with Connect above the files still
  shown. A folder behind an automount that expires while unused stays shown.
  On Windows a folder shown still holds its drive (its watch).
- **Phone films play upright**: a film stored on its side with a rotation
  (a phone's display matrix) is turned as it says, as its thumbnail and
  poster already were, in all eight orientations.
- **Italian** (#14, drafted by @M0Rf30, thank you): every message, the desktop
  entry and the AppStream page, offered as a draft; `docs/glossary-it.md`
  holds its terms. A translation now keeps a number joined to its unit
  where the English does (`just words --check` refuses one that parts them).
- **A dialog keeps the size it is dragged to** on tiling compositors that
  tell a window it is being resized (tried on Sway; ADR-144, gpui 0091).
- **Plasma's Qt theme outside Plasma** (ADR-071): with
  `QT_QPA_PLATFORMTHEME=kde` (Mandara, Noctalia, Dux Shell), Skwir takes the
  colors and fonts Plasma's Qt theme gives every Qt application.
- **Group headings**: a group folded or opened at the top keeps its heading
  in view, and a pinned heading under the pointer stays opaque.
- **Dates**: now is taken in the user's zone wherever a moment is said
  (Today, Yesterday, a trashed file's date).
- **A phone's files are never lost to a swap**: on a phone reached through
  KDE's kmtpd, exchanging two names (Skwir's Swap in a plan, `mv
  --exchange`) deleted one of the files and said it was done, since 0.3.0;
  it is refused now, both files as they were.
- **Dependencies** at their newest releases (jiff 1.0, rusqlite 0.43, gix
  0.91, lopdf 0.47, djvu-rs 0.46, pdfium-render 0.9.6, among 219), url 2.5.9
  for RUSTSEC-2026-0592.

## 0.6.0 (2026-11-21)

Skwir 0.6.0 speaks French and Simplified Chinese, as drafts to review, and
writes numbers, dates and the order of names as your region does. On Linux it
can show files and answer Open and Save dialogs for other programs, and a copy
downloaded from skwir.org can tell you of a new version.

[Installation instructions](README.md#installing)

- **French and Simplified Chinese** (#13): the window speaks your system's
  language, these two as drafts not yet reviewed; Settings › General ›
  Language chooses another, and the draft's notice offers English.
- **Your region's ways**: numbers, sizes, dates and times as your locale writes
  them, names in its alphabetical order.
- **Right to left**: Hebrew and Arabic drawn and edited right in names and
  fields, a document's paragraph from its right; printing as shown, a booklet
  bound on the right.
- **Show in Folder from other programs** opens Skwir once it is the default
  file manager (Settings › General).
- **Skwir answers other programs' Open and Save dialogs** (Settings › General).
- **New versions told**: a copy downloaded from skwir.org asks once whether to
  be told; skwir.org's apt and dnf repositories update it with the system.
- **A document or a picture zoomed in moves with a drag**, the middle button's
  anywhere.
- **A copy onto an rclone mount** shows what the server has, no longer 100%
  while the mount still sends.
- **Shortcuts on other keyboard layouts**: Russian, Greek, Arabic or Hebrew,
  AZERTY's digits.
- **A name's hidden direction controls are shown**, so `gnp.js` reversed can no
  longer pass for a picture.

**Changed from 0.5.1**: sizes count a thousand bytes to a kilobyte (kB, MB), as
disks are sold and GNOME and macOS show them, where 0.5.1 counted 1024 and wrote
KB (Settings › Folders and views › Sizes › Units: Binary, KiB and MiB); names
sort by your locale (accents after their letters, then case; a C locale keeps
0.5.1's order); dates and times are your locale's (a US one writes 2:02 PM);
on a French or Simplified Chinese system the window speaks its draft; a double
click in a text field selects a word, a triple click all; Settings › General
shows the default file manager where Ask what dropped files do was, now under
More settings.

**Windows and macOS builds to try** come with this release too. They are made
on Linux and have never run on either system: please [try them and tell us what
happens](docs/HELP-WANTED.md). Skwir itself is for Linux, as in 0.5.1.

### All changes

- **The window in your language** (ADR-139, #13): everything the window says is
  a message, said in the language Settings › General › Language names:
  Automatic takes the system's languages in their order (`LANGUAGE`,
  `LC_MESSAGES`, `LANG` on Linux; the preferred languages on macOS, the
  display languages on Windows), then English. French and Simplified Chinese
  come with this release, every message translated, as drafts a speaker has
  not reviewed yet: Automatic speaks them, the first start in one says so
  once with **Use English** beside it, and About and Settings say it while
  the window speaks one ("Français — draft, 0% reviewed"). Each language is
  named in itself (Français, 简体中文). The desktop entry and the AppStream
  page are in both too, as drafts. Agents, scripts and the command line still
  read English. A translation is welcome: `docs/invariants/words.md` says
  how, and `docs/glossary-fr.md` and `docs/glossary-zh-Hans.md` hold the
  terms.
- **Sizes counted one way, as you choose** (ADR-139): Settings › Folders and
  views › Sizes › Units is Decimal by default, a thousand bytes to a kilobyte
  (kB, MB, GB), as disks are sold and as GNOME and macOS show sizes, or
  Binary, 1024 (KiB, MiB, GiB), as KDE does. 0.5.1 counted files in 1024s
  written KB and MB, volumes in thousands and limits in MiB; every size now
  follows the setting, at once when it changes. A search still reads `10M` as
  1024-based, as saved searches hold it, and now takes `10MB` (a thousand)
  and `10MiB` (1024) too; the size groups and the Size chip write the units
  shown.
- **Numbers, dates and times as your region writes them**: counts, decimals
  and sizes as the system's number locale writes them (1,234; « 1 234 »,
  « 1,5 Mo »), dates and times as its date locale does: a US locale writes
  2:02 PM and Mar 12, 2024, where 0.5.1 wrote 14:02 and 12 Mar 2024 for
  everyone. The desktop's 12- or 24-hour switch outweighs the locale (GNOME's,
  macOS's, Windows' own). Settings › Appearance › Dates' ISO 8601 now reaches
  every date, Git's commits and a printed listing's included, which wrote ISO
  whatever it said. A file's type is named in your language from the type
  database's translations, Open With's applications in your languages
  (`LANGUAGE`'s list read too), and the paper size is your locale's
  (`LC_PAPER` after `LC_ALL`, as POSIX orders them; the region on macOS and
  Windows, which always took A4). Agents read English's formats.
- **Names in your locale's order** (ADR-139): names sort by the system's
  collation (`LC_COLLATE` on Linux, the region on macOS and Windows): the base
  letters first, then the accents, then the case, numbers by value, spaces and
  punctuation before digits and letters, each language's own alphabet
  (Swedish Ä after Z). 0.5.1 folded case and Latin accents and broke ties by
  bytes; a C or POSIX locale keeps that order. Group by Name heads by the same
  letters (é under E, Swedish Ä apart), in other scripts by CLDR's index
  (pinyin for Han, kana rows, Hangul initials). Tags, Open With's
  applications, rclone's remotes and the themes' lists sort the same way,
  where an accented name went after Z.
- **Text in every script** (gpui 0069 to 0084): Hebrew and Arabic names and
  text fields are drawn, wrapped and edited right, the caret, a selection and
  the arrows following the letters drawn. Lines break as Unicode's rules say:
  Chinese and Japanese by theirs, Thai, Lao, Khmer and Burmese between words by
  dictionary; a line may wrap after a hyphen or a slash. Ctrl+arrows,
  Ctrl+Backspace and Ctrl+Delete go a word at a time in every script; a
  double click in a text field selects a word and a triple click all of it,
  where a double click selected all; the settings search finds words typed
  without spaces. Chinese characters take their Japanese forms on a Japanese
  system. Where no installed font draws a script you read, a notice names the
  font to install, and [the guide](docs/guide.md) each system's package. The
  screen reader is told the window's language (Linux's AT-SPI does not pass
  it on yet).
- **Documents read in their own direction**: a Hebrew or Arabic paragraph,
  heading, list item or table cell in a document (Markdown, a web page in
  reading mode, a book, a mail) starts at its right, its marker, quotation
  bar and indent on that side; a page that says it reads right to left (HTML's
  `dir`, a book's page progression) runs its tables from the right. Code
  reads left to right on every line, whatever letter starts it. A click, a
  selection or a link's hover on a centered or right-aligned text now lands
  where its rows are drawn: a centered title page selected the wrong words.
- **Printing right to left** (ADR-111 revised): each block is laid out in its
  own direction, code left to right, a listing as the window runs; the PDF of
  a document that reads right to left says so to its viewer. A booklet can be
  **Bound on the right**, preset from the document: a PDF's or an EPUB's
  declared direction, a manga's `ComicInfo.xml`, else its text's first
  letters. Print… gives a comic its pages and direction from its own menu
  too, as from the preview.
- **A name's hidden controls are shown** (ADR-139): a name holding Unicode's
  direction controls shows each as a tag wherever the name is drawn alone
  (rows, tiles, tabs, the trail, the title, text fields, an archive's members,
  Rename Several's preview, group headings): `Hello_` + U+202E + `gnp.js`
  reads `Hello_⟨RLO⟩gnp.js`, where 0.5.1 drew `Hello_sj.png`, a picture. The
  name's bytes stay as they are.
- **Shortcuts on other keyboard layouts** (gpui 0076): a shortcut on a
  non-Latin layout (Russian, Greek, Arabic, Hebrew, Persian, Devanagari) acts
  as the keymap's Latin layout or the US keys' positions name it, AZERTY's
  and Persian's digit rows give their digits, and the shifted comma and
  period no longer swap. Keys are named in the window's language (Entrée,
  Maj+F4), and a search of the Keyboard page, Settings or F1 for keys finds
  the names shown.
- **Show in Folder for other programs** (ADR-140): on Linux, with Skwir the
  desktop's default for folders (Settings › General › Default file manager,
  Open With's Always use on a folder, or the desktop's own settings), another
  program's Show in Folder opens the folder in Skwir with its files
  selected, or their Properties, even when Skwir is not running: Skwir
  answers `org.freedesktop.FileManager1`, and keeps a file in
  `$XDG_DATA_HOME/dbus-1/services` for the session's bus to start it
  (`skwir --file-manager`, no window until asked). A program that holds the
  name and does not let go (Dolphin's daemon) answers until it ends, which
  the row says. Home Manager's `programs.skwir.defaultFileManager` sets it.
  Choose another default before removing Skwir:
  [the guide](docs/guide.md#skwir-for-other-programs) says why.
- **Other programs' Open and Save dialogs** (ADR-141): on Linux, Settings ›
  General › Open and save dialogs can name Skwir for the programs that ask the
  desktop portal for one. Each dialog is a Skwir window of its own, attached
  to the asking program's, opening where it asks, else where that program last
  chose, with the name, the program's filters and choices, Cancel and its
  answer; only you answer it, never an agent or a script. Where none runs, the
  bus starts Skwir for it (`skwir --portal`; the portal has it started at
  login too, asking nothing), and it reaches no display until a program asks
  and ends once it has nothing left to answer. The row writes your portal
  configuration, applied once the portal starts again (the next login), and
  leaves one a link keeps (Home Manager's, a dotfiles folder's) to its keeper.
  Home Manager's `programs.skwir.fileChooser.enable` sets it.
- **A dialog's window kept to finding and choosing** (ADR-144, ADR-145): it
  offers places, the address, search, tags, views, the preview and Properties,
  the shelf; of what changes files, New Folder, Rename, Move to Trash, the
  clipboard and Paste, a file's tags, rating and comment, and Undo, Redo and
  Retry of what that dialog did alone. Tabs, the split, the terminal, the
  pinned player, Activity, Settings, Usage, Open With, printing, the commands
  of plugins from outside and the Trash place are gone from its menus,
  buttons, palette, F1 and links, their keys doing there what they would
  unbound, and a desktop notice of its work clicked brings it forward, opening
  no Activity; a place opened in a tab opens in place; Enter and Shift+Enter
  answer with what they name, never opening another program; what the dialog's
  own action asks (a password, names taken) is asked in it, and what it did (a
  tag, a bookmark) is said in it with its Undo; Escape cancels the dialog
  wherever the keyboard is, the name field included, whatever key scheme is on
  (a menu, a list, a question or a form, the changes a paste is working out,
  or what you type there taking it first), and Ctrl+Q cancels it alone; its
  own keys are named in it alone (on the Keyboard page in rows of their own).
  Its sidebar starts with **Skwir Tabs**, what your windows' tabs show (five
  at most, the last used first), then **Recent Folders**, up to five of the
  folders the program last chose in, none gone and none another place shows:
  Remove From Sidebar and Clear Recent Folders say what they did, with Undo
  (which keeps a folder chosen since) then Redo, and every dialog of the
  program follows; the names you gave places are said there as in your
  windows. The dialogs keep a layout of their own (the first takes your
  window's view and no panel), the size you leave them at, a grid for a
  program asking for pictures or films, and an order of their own: the sort,
  the groups, hidden files and Folders first the last dialog was left with (at
  first your window's), and what a folder remembers there is theirs, apart
  from your windows'; an agent's `sort` that sets Folders first asks you
  first. Opening files, Recent comes first and is where a program with no
  folder starts while the desktop's list has a file to give, and what you
  choose is added to the desktop's recently used files, by a Skwir started for
  that dialog alone too, unless your desktop says to remember none; a
  program's own All files is listed once, under its own name (Qt's, sent as a
  type, too); the filter changes a saved name's extension, never one you typed
  that only All files takes; choosing a folder, its files show dimmed; a file
  dropped is gone to, never copied; the answer counts ("Open 3 files"). Every
  Skwir window says what it is for, `main window` or `file chooser` (Wayland's
  toplevel tag, X11's window role), so a compositor rule can float a dialog
  where nothing else does ([the guide](docs/guide.md#skwir-for-other-programs)
  gives Hyprland's, sway's, i3's and KDE Plasma's).
- **General's essentials** (ADR-072 amended): the language, Open at startup,
  the startup folder (dimmed unless Open at startup is A chosen folder), the
  default file manager and, on Linux, Open and save dialogs; Ask what dropped
  files do is under More settings.
- **A copy downloaded from skwir.org can tell you of a new version**
  (ADR-142): it asks once, two days after it was first seen, whether to be
  told; said yes, it reads skwir.org at the first look of each day (nothing
  about the copy is sent; on Linux, not on a metered connection, whose cost
  Windows and macOS do not tell it yet) and tells a new version once, About
  and More saying it until you update. **Check for a new version** in the
  palette answers at once; Settings › Privacy › Updates turns the daily
  check on or off. A downloaded `.deb` or `.rpm` also offers **Update with
  your system…**, which opens the repository commands of your system
  (Fedora, or Debian or Ubuntu and the systems like them);
  copies a package manager updates (the AUR's, Nix's, a repository's), and
  one whose settings file cannot be written (one Home Manager keeps: set
  `updates.tell` there), never ask. What's new is said once after each
  update from this version on (Settings › General › Updates turns it off).
  The AppImage carries its update information, for AppImageUpdate and Gear
  Lever, through skwir.org.
- **Skwir's repositories** (ADR-142): Debian 13, Ubuntu 24.04 and Fedora 44
  can install Skwir from skwir.org's apt and dnf repositories, which update
  it with the rest of the system: the
  [download page](https://skwir.org/download#repository) gives the command.
  Their indexes are signed by the key "Skwir repositories" (F6EB 0DC1 7B1A
  3E87 8C48 2DB3 0CF3 A0EA 4800 4329), and so is each `.rpm` from this
  release on: dnf asks once to import the key (0x48004329) for the packages.
  `skwir-repository` 2, which they now bring, keeps rpm's copy of the key
  current on Fedora (an extended key taken, a retired one let go), keeps a
  local edit of its apt source across its updates on Debian and Ubuntu,
  and, added again after it was removed, brings the repository back.
- **Plugins from outside speak your language** (protocol 2, ADR-045, ADR-046
  and ADR-047 amended): a plugin on protocol 2 is told the window's languages
  and may say its words as messages of its own catalogs (`l10n/<language>.ftl`
  beside its manifest), counts, sizes, names, folders, decimals and dates
  written as the window writes them; agents read its English. A plugin on
  protocol 1 runs as before. A plugin that is off is described on the
  Plugins page in your language. The hex view's module writes sizes as the
  size setting says. [The protocol](docs/plugins/protocol.md) has it.
- **A document or a picture zoomed in moves with a drag** (ADR-143): a
  picture larger than the panel, a page without text, a page's margins and
  pictures, and the room around and between pages follow the pointer; the
  middle button's drag moves them anywhere; **Drag to move the page** in the
  reader's bar (`H`, or Settings › Reading › Pages) makes a drag across a
  page's text move it too, rather than select. The pointer shows what a
  press will do as it moves; a press within a line's text (between its
  words, in the space between a paragraph's lines, just before or after
  the line) selects; a click where nothing selects clears the selection,
  whichever page holds it, a drag that moves the pages keeps it, and a link
  is followed only on a click. A flick of a picture then a quick click
  leaves it where it is; a double click still sends it to the whole
  screen.
- **Thumbnails come sooner and keep less**: a picture's thumbnail shows before
  the desktop's cache keeps it; a progressive JPEG's is read from its first
  scans alone, keeping only their DC coefficients (7 MB for a 45-megapixel
  photo, where 0.5.1 held 130 MB); a document's or a drawing's thumbnail
  takes up to half as much room in the cache. A comic's JPEG page or cover
  over 16 megapixels, shown small, is decoded at a reduced scale (a few MB
  rather than the whole picture), and one over 44 megapixels is shown
  rather than refused. A lossless JPEG, whose thumbnail and preview were
  stripes of its first rows, kept so in the desktop's thumbnail cache, has
  none of Skwir's now: its decoder reads none yet.
- **A copy onto an rclone mount says what the server has** (ADR-113
  amended): 0.5.1's strip said 100% and its bar stood full while the mount
  still sent the files, as it counted what went into the mount's cache. The
  bar now draws what was written, lighter, under what the server has; the
  percent, the strip, Activity's header and the desktop's progress follow
  what the server has. Activity's card no longer runs its line under its
  Pause and Cancel: every popup's text wraps.
- **A server kept with a folder stays its own place once connected**: a
  server added with a folder (Add Server's Folder, or Keep as Server on a
  remote folder's address, `sftp://nas/srv/photos`) gave way, once mounted,
  to the mount's own place, at the top of the server, under the mount's
  name. It now keeps its name, its position in the sidebar and whether it
  is hidden, and opens its folder rather than the top of the server, also
  when a lost connection is made again. Two servers of one host stay two
  places; one kept from a phone's or a camera's folder shows beside the
  device. A server at a mount's top is shown as the mount's place, as
  before.
- **What you are on keeps its place more surely as a view changes size**:
  a grid's tile kept at the foot of the view was left cut by its gutter,
  so the next arrow scrolled it again; a list's place given back (a tab
  come back, the top row it keeps as its text grows) was moved again when
  the view changed size in that frame; a sort or files coming in that
  frame could keep another row, or none; on the Board, the column kept
  was put off by as much as the columns widened with the text, only the
  first column holding a file of two tags was tried, and a column showing
  a selected card never.
- **What a copy brings shows with its notes**: a file a copy or a move
  will bring, shown where it lands while the copy waits or runs, could
  stay for good without its tags, rating and dates, read as the copy was
  asked but lost as its run began; a filter or a sort by them left it out
  of place until it landed.
- **A size just under a unit is said in the next one**: 0.5.1 said
  1,048,570 bytes as "1024.0 KB"; rounded before its unit is chosen, it
  reads "1.0 MB" now, or "1.0 MiB" in Binary units.
- **Grouped by Type, a type the system does not name is headed as its
  files are called** ("PNG file", "File"), where its MIME type headed it
  (`image/png`, among the a's).
- **Settings › Keyboard's new shortcut finds its command as the palette
  does**: whatever its accents and the order of its words, in its title or
  its name.
- **On Windows, no program Skwir starts opens a console window** (#12): the
  Git helper's flashed at each Git state read, and so did the other helpers,
  plugins from outside and the `rclone` behind Add Server. Seen to stop for
  the Git helper on Windows, by the pull request's author; the rest is tried
  under Wine, which shows no console.
- **Wasmtime 48.0.10**, past eight advisories of 48.0.8 (RUSTSEC-2026-0566
  to RUSTSEC-2026-0573): it runs plugins from outside built as WebAssembly
  modules (off until you turn one on) and the WebAssembly grammars Skwir
  finds where editors keep theirs.
- **The English, reworded in places**: counts are grouped (1,234), plurals
  agree, a list takes a comma before "and" ("a, b, and c"), a percent is
  "42%" everywhere (Activity and the text sizes wrote "42 %"), the search
  plugin is titled Search, and a command nobody declared shows its name as
  written (`gone.open`, not "Gone open").
- **An agent asks you first before it keeps a preference** (ADR-044 amended):
  before it changes one through the window's commands (the text size, the Up
  and view buttons, the list's columns and the grid's captions, wrapped lines,
  page mode, the player's and the slideshow's choices…) or keeps a remote
  folder as a server, as it does before changing a setting. What you do in the
  window is done at once, as before.
- **Smaller fixes**: a folder's tab draws the theme's folder icon, as the
  views do, where only the sidebar's places did; two folders' places of one
  sidebar group shown under one name (two bookmarks named `src`) say after it
  the first folder above that tells them apart (`skwir/…`), and a folder's
  place shows its path when pointed at; a place renamed in the sidebar (Home,
  a drive) is renamed in every window, and in every tab title, history row,
  message and search, not only in the window it was renamed in (a section's
  Reset, offered for a rename alone, gives every window the places' own
  names back; upgrading keeps the names each window gave, the window used
  last winning, and 0.5.1's windows still say them if you go back); a notice's
  buttons go under its words where both do not fit beside each other; a
  setting's dropdown leaves its description the room the buttons left, where
  the description wrapped in a third of the row; Tab reaches a toast's buttons
  (Undo, Show, Close), and a key meant for one toast's button never presses
  the button of the toast said after it; a state file cut short (a crash, a
  full drive) or edited into something that is no TOML lost, at the next save,
  what the window had kept unchanged (its tabs, its hints): it is written
  again whole; a tile server that gives no tile says why in words (no
  connection, refused, a certificate refused), where the network library's
  English was shown; a message an action gives, with its Undo, and a question
  it asks (a password or a passphrase, the names a paste found taken, a form)
  appear in the window the action was done in, not whichever window is in
  front, and a desktop notice clicked brings forward the window whose action
  it told of; Escape closes a question, a prompt or a form while one of its
  buttons has the keyboard, even while changes are being worked out, which it
  cancelled instead, and Escape in the terminal reaches the program running
  there (or stops its labelled links) while a paste or a drop is being worked
  out, which it cancelled; on Plasma, the icon theme your global theme or the
  system names is worn where you named none, and colors, fonts, the icon theme
  and whether files are remembered as recently used win over yours where an
  administrator locks them in the system's `kdeglobals`, `system.kdeglobals`
  or `/etc/kde5rc` (KDE's Kiosk, `[$i]`), Plasma's settings read with their
  escapes and `[$e]` values, as in Plasma's own applications.
- **For packagers**: the Linux packages install
  `share/xdg-desktop-portal/portals/skwir.portal` and
  `share/dbus-1/services/org.freedesktop.impl.portal.desktop.skwir.service`
  (ADR-141), the desktop entry's and the metainfo's translations, merged
  from `tools/package/linux/po` with gettext 0.21 or later, and
  `share/skwir/channel`, which says how the copy came: a package manager
  that repackages a release removes it
  ([how](tools/package/channel/README.md)). The Nix package builds
  against a nixpkgs from November 2026 on, whose Rust hook links the
  system's libraries; on macOS zstd stays bundled.

## 0.5.1 (2026-11-16)

Skwir 0.5.1 plays films on in the AppImage, puts the title bar where you want
it, and has fields say what they take. The player follows the file it plays,
and what changes files is worked out beside the window, which no longer waits
for it.

[Installation instructions](README.md#installing)

- **Films play on in the AppImage and the tarball**, 0.5.0's known issue: no
  longer stopped on one frame after a pause and a seek. Their GStreamer is
  1.28.8 throughout, and they decode video on Intel and AMD graphics.
- **The title bar where you want it** (#11): on GNOME the window has its
  buttons and moves and sizes by its edges; Settings › Appearance › Title bar
  puts it where you like.
- **Fields say what they take**: `?` or `F1` in Rename Several's fields, the
  address, Properties' Access and Settings › Exclusions lists what goes there;
  Rename Several offers what can go on as you type, and Run Command… shows the
  line that will run.
- **The player follows the file it plays**: renamed or moved, it plays on;
  deleted, it ends as at its end; a deletion is no longer refused for a file
  it or a preview holds open.
- **What changes files is worked out beside the window**: Delete, a paste or
  Rename Several on a slow server or 100,000 files no longer hold the window;
  past 0.3 s a notice offers Cancel.
- **What you rename is followed into view**, and what you are on stays where
  it was as the split or a panel opens or closes.
- **The sidebar follows other programs**: a remote added with `rclone config`,
  a place added in Dolphin, an fstab entry, a folder mounted anywhere.
- **Extracting into its folder merges**, as a copy does.
- **The volume is a slider** that opens from the speaker.

**Changed from 0.5.0**: Rename Several starts from the names with their
extensions, its case choices side by side; the next film opens once one has
played to its end, with a short gap; More no longer lists volume steps.

**Windows and macOS builds to try** come with this release too. They are made
on Linux and have never run on either system: please [try them and tell us what
happens](docs/HELP-WANTED.md). Skwir itself is for Linux, as in 0.5.0.

### All changes

- **The title bar where you want it** (#11): on GNOME, whose compositor
  draws no title bar, the window had no buttons and could not be moved
  or sized by its edges. Settings › Appearance › Title bar now chooses:
  Automatic, the desktop's way (its title bar where it draws one, the
  window's buttons in Skwir's top row where it does not, as GNOME's
  applications have them), System, Compact or In the top row. The
  buttons are the desktop's, in its order; the empty parts of the top
  rows move the window, and a double click there maximizes or restores
  it (beside the tabs it opens a tab). A choice that does nothing on this desktop
  is shown dimmed, saying why. Built for macOS and Windows too, not yet
  tried there.
- **A folder of notes files says so**: a folder holding only the files
  other programs keep notes in (TagSpaces' `.ts`, a Mac's `._` files,
  XMP sidecars) said "Only hidden files here", and Show hidden files
  then showed nothing, the folder said empty. It now says "Only
  companion files here", with a button that shows hidden and companion
  files (turning on Show companion files, in Settings › Tags and notes,
  for every folder).
- **The sidebar follows what other programs change**: the Network
  section shows at once a remote added or removed with `rclone config`,
  a network folder or a place added in Dolphin, an entry of fstab
  (NixOS's too, as a switch changes it), and a
  folder mounted or unmounted by any program (`sshfs`, `rclone mount`,
  `mount`), where it waited for a refresh or the next start; the drives
  show a volume mounted anywhere, not only under `/run/media`. A server
  you add to KDE's network folders, or edit or remove there, shows at
  once in a Dolphin showing Network, as one Dolphin adds does.
- **An S3 bucket's name is no longer looked up on the network**: Skwir
  sent it to the name resolvers as a server's to tell whether it was
  near, which waited and held the system's name service meanwhile, for
  every program on the machine.
- **The view follows what you rename**: a file whose new name sorts it
  out of sight comes to the middle of the view, selected, the cursor on
  it; renaming several, the first of them does, unless one is still in
  view, where the view stays. Undo and Redo of a rename follow it back.
  A new name starting with a dot shows hidden files (as for what you
  make), and one the filter leaves out is said, under the Renamed
  message, whose Undo stays. Undo and Redo also select what they put back
  in the folder shown, as what a plan makes is.
- **What you are on stays in view as a view changes size**: opening or
  closing the split, a panel beside or under the files, or the window
  resized kept what was at the top of the view, so the files selected
  could go out of sight (a grid of six columns becoming three). The file
  the cursor is on, or else the first selected one in view, now stays as
  far down the view as it was, whole, in every view, the Board's row of
  columns too; opening the split and closing it again gives the view back
  as it was.
- **A dropdown closes on a second click**: in Settings, clicking an open
  dropdown (or a narrow window's page menu) to close it opened it again.
- **Rename Several's case is in sight**: its five choices stand side by
  side, each written as it leaves a name (Unchanged, lowercase, UPPERCASE,
  Title Case, Sentence case), as the Print dialog's and Settings' choices
  do, where one button went through them unseen. `Tab` reaches it, the
  arrows step it, a screen reader hears it, and `Ctrl+K` still gives the
  next from any field; in a narrow window it is a dropdown.
- **Fields say what they take.** In Rename Several, the `?` inside the
  template, the regex and the replacement, or `F1` in one, lists what it
  takes: each placeholder with what it gives the first file, date
  formats, recipes for common renames (spaces to underscores, what is in
  brackets taken away, two parts swapped) and a pattern's and a
  replacement's signs; a placeholder or a sign chosen is written where
  the cursor is, a recipe fills the regex and the replacement, one
  `Ctrl+Z` taking it back from both. As you
  type `{`, `\` or `$` there, the field lists what can go on from there,
  `Tab` taking the first. The preview tints what the regex matched and what it
  put there. The dialog starts from the names as they are (it started
  from them without their extensions), and `{.ext}` writes an extension
  with its dot, nothing for a file that has none. In the address, `F1`
  or the `?` inside it lists everything a search takes without losing
  what is typed. Properties' Access says, as you type, what a mode comes
  to, refuses one `chmod` would not take before Change, and has its `?`
  too, as do Settings › Exclusions' fields, an example of a whole mode
  or path taking the field's place; Run Command… shows, as you type, the
  very line that will run, the selected paths whole and quoted as your
  shell reads them. What a field takes shows in a list under it, as the
  address's does, the keyboard staying in the field, and a screen reader
  hears it.
- **The player follows the file it plays.** Renamed or moved, by Skwir
  or by another program in a folder a window shows, the track plays on
  under its new name, its mark and the desktop's controls with it.
  Deleted, it ends as if it had played to its end: with Play next or
  Shuffle the next track plays, otherwise the player closes; a track
  further on that another program removed is passed over. Before a
  deletion the player closes the file, as do the document readers, the
  archive and comic previews and the map tiles, so the deletion is never
  refused or left half done for a file in use (Windows, some network
  folders). The preview's player plays on through a rename too.
- **Films play on in the AppImage and the Linux tarball**: after a pause and
  a seek (or peek), a film could stop on one frame for good, as in 0.4.0.
  The PulseAudio client library they carried, Ubuntu 22.04's, did this
  with every sound server; they now carry PulseAudio 17's.
- **The volume control shows what a film is heard at**: the desktop gives a
  player's sound back the volume and mute it last had, and its mixer can
  move them; the control said its own value over them, 100 % over a film
  at 0 %. It now shows the sound's own.
- **Video decoding on Intel and AMD graphics in the AppImage**: it carried
  Ubuntu 22.04's libva, which opens neither a VA-API driver built for a
  later libva, as current ones are, nor one outside Debian's folder; it
  now carries libva 2.24, which looks where each distribution keeps them.
- **The AppImage's GStreamer is of one version**, 1.28.8 throughout, built
  for it: the plugins the player uses, as Windows and macOS have them,
  with Linux's own video decoders (VA-API, NVIDIA's). It no longer carries
  Ubuntu's 1.20 plugins beside it, nor GStreamer's network sources,
  tracker and chiptune music, MIDI, MXF, DV or RealMedia.
- **The volume is a slider**: the speaker in a film's or a song's bar, and
  in the dock, opens it above itself, its level, an upright slider and
  Mute; Up and Down step it, as the wheel over the speaker does, which
  shows the popup while it turns. The speaker's waves say how loud. More
  no longer lists five volume steps, nor the time where the bar shows it.
- **A paused film comes back fitted**: a small film paused in the dock,
  shown again in the panel, was drawn at its own size until it played;
  it fills the panel as before.
- **Extracting into the folder there merges**: an archive extracted again
  where its folder is (a few files removed from it since) was offered only
  a second whole copy, replacing the folder, or skipping. Its folder is
  now merged into as a copy's is: what was removed comes back, what is
  there the same stays, a file changed since is asked about, and Undo
  takes back only what it placed. An archive holding one read-only folder
  is extracted again, which it could not be. The question about names
  taken no longer shows a row of choices for all files when no file is
  asked about, as when only folders are.
- **The player's speed is one row**, as the menus' other settings are: its
  name, then its values, Left and Right walking them. Its headings and
  the slideshow's and the timeline's choices are drawn as every menu's.
- **A model's stored picture fits the panel**: the picture a slicer stores
  in a 3MF, shown before the model is turned in 3D, was as wide as the
  panel, and a tall one ran past its foot. It is shown as pictures are,
  whole in the panel.
- **The questions before a permanent deletion and about names taken show
  each item's icon**, as the views do: its type's from the icon theme, a
  link marked as one (in red where it leads nowhere). They showed a grey
  folder or link glyph, and nothing for a file.
- **The wheel takes a step a notch**, on a touchpad under X11, through
  Windows' wheel messages and with a high-resolution wheel: the tab strip,
  Ctrl+wheel's zoom and the structured previews' section and page turns
  took a step for every part of a notch, a short slide going to the end.
- **The player's volume keys and the desktop's media controls lose no step**
  pressed quickly, and a volume moved unmutes the player, as the desktops'
  own volume controls do.
- **A film played after another starts**: the player stood for good at the
  end of the first when the next had subtitles and they were off, or when
  the first had subtitles and the next none (GStreamer 1.28 waiting on
  itself). A film now plays to its end and the next opens then, with a
  short gap; music still goes on without one. A file gone on with
  gaplessly plays its first audio track, and subtitles only where they
  were shown; it kept the tracks of the file before.
- **Films start at once in the AppImage and the tarball after another
  GStreamer program ran**: their player shared that program's plugin
  registry, and each scanned its plugins again after the other.
- **A field full to its 32,767 characters** no longer fills Undo with keys
  that changed nothing; a completion, or the text an agent or a script
  gives the address or a search, is held to that bound as a paste is.
- **On Windows, Skwir asks rclone's remote control only where rclone says
  it serves**: the port was chosen before rclone started, and a program
  taking it meanwhile would have been given the configuration's passwords.
- **The question about names taken stays quick with thousands of them**: it
  read every name taken again for each row it drew.
- **A large folder renamed beside folders opened in place** no longer costs
  their count times its size on the window's thread.
- **Run Command… on a folder's background runs** (Open Folder With): with
  nothing selected it asked for a selection and never ran; it runs in the
  folder, with no paths after the command.
- **A command that names its arguments is given them once**: `cp "$@"
  /backup`, `"$1"` or fish's `$argv` were given the paths a second time
  after the command; they now go only where it names them.
- **Run Command… is no longer offered on macOS and Windows**, where it
  could not start a terminal; asked by an agent or a script, it says it
  is not available there yet.
- **Rename Several** gives a folder no extension (`v1.2` stays whole under
  `{name}` and a case) and keeps the dot a name ends with; a replacement
  that is a space, or has spaces around it, is taken as typed, no longer
  trimmed to nothing; a counter wider than a name can be (`{n:256}`) is
  refused rather than built for every file; Rename waits while no name
  changes; and its preview of many files no longer holds the window back
  at each key.
- **What changes files is worked out beside the window**: Delete, a
  paste, Rename Several's Rename and every command that changes files
  were worked out on the window's thread, which stood still while a
  plan listed a folder or waited on a server, or named 100,000 files
  anew. They are now worked out aside, on what was selected when you
  asked; past 0.3 s a notice says so, with Cancel (or `Escape`). Moving
  and selecting go on meanwhile, what changes files waits its turn, and
  closing the window never waits.
- **Rename Several's names made one** are said by the first three and
  how many more, where the error listed every one of them.
- **What a paste or a new folder selects** is never in another tab's
  pane, nor selected once its wait is over; the note that hidden files
  were turned on for it joins the paste's message, whose Undo stays,
  where it replaced it. The player, fullscreen and the preview no longer
  move the cursor of a pane in a tab not shown.
- **Undo and Redo answer in the window they were asked from**, where
  their message went to the window in front.
- **The address card's row reached by the arrows shows whole**: Up from
  its first row brought the last into view half under the card's foot.

## 0.5.0 (2026-11-14)

Skwir 0.5.0 groups a folder's files under headings, marks them with their Git
state and shows their history, and shows what a copy brings where it will land.
A folder can keep its own order and view and show its README, formulas are
typeset, and Activity is one floating panel.

[Installation instructions](README.md#installing)

- **Groups** (View › Group by): by kind, type, date, size, rating, tags,
  owner, folder, or a picture's date taken, its dimensions or a film's length,
  each under a heading that selects, folds and filters; the Board gives each
  group its column.
- **Git**: every view marks what a file is to its repository (changed, staged,
  new, in conflict), a folder what it holds below; History lists a file's or a
  folder's commits, its renames followed, each opening as its patch.
- **What a copy brings shows where it will land**, dimmed and tinted to how
  far it came, in every view; a file another program is writing says so.
- **A folder remembers its order and view** when asked (View › Remember for
  this folder).
- **Folders first is a setting** (#10): off, folders sort with the files.
- **Every sort is a column**: Created, Accessed, Taken, Dimensions, Duration,
  Owner and Kind, in the list and under the grid's names.
- **Formulas typeset** in notebooks, Markdown, web pages and books, by an
  optional helper; a notebook's tables and HTML results show as Jupyter shows
  them.
- **A folder's preview shows its README or its cover.**
- **Play from the files' menu**: music to the pinned player, a film in the
  quick preview; what plays is marked in every view.
- **Narrow windows**: Settings lists its pages in a menu, and texts wrap rather
  than cut a word.

**Changed from 0.4.0**: Activity is one floating panel that opens by itself
for a long action (Ctrl+Shift+J), its tray and pin gone; Sort by and Group by
are one row each in the View menu, their direction in the submenu; Source, 3D,
Full preview and View as hex stand at the preview bar's end, beside More; a
first start shows the grid; Git marks and a folder's README are on by default.

**Windows and macOS builds to try** come with this release too. They are made
on Linux and have never run on either system: please [try them and tell us what
happens](docs/HELP-WANTED.md). Skwir itself is for Linux, as in 0.4.0.

### All changes

- **Groups** (ADR-130, ADR-131): View › Group by puts a pane's files under
  headings by any criterion the sort takes (Name, Kind, Type, Extension,
  Size, Modified, Created, Accessed, Deleted, Rating, Tags, Owner, Folder,
  Taken, Dimensions, Duration, Git), dates by your calendar (Today, Yesterday,
  … then a year each), or by the sort itself, each with a direction of its
  own. A heading counts its group and stays pinned at the top while you
  scroll, in the list, the tree and the grid. A click on it selects its
  group; its menu selects it, shows only its files, folds it or the others;
  the keys stop on it, Enter selects, Left and Right fold and unfold. The
  Board gives each group its column, a dozen at most, the last holding the
  groups left. A screen reader hears each heading. Each pane comes back
  sorted and grouped as it was left.
- **Sorting a large folder by what it reads stays smooth**: an order that
  needs every file's dates, sizes or types is made once they are read, on a
  worker and every core, the order before shown meanwhile, and the footer
  says "Reading… N of M". Grouping /nix/store's 336,000 files by Kind took
  0.3 s where it took 1.3 s, and the type of a long name is read twice as
  fast.
- **Sort by and Group by are one row each** in the View menu, saying how they
  are ("Modified, newest"), their direction first in the submenu. Folders
  first stands with them, then what is listed, apart from what is drawn
  with the files.
- **Every sort is a column** (ADR-130): Created, Accessed, Taken, Dimensions,
  Duration, Owner and Kind can be shown in the list and under the grid's
  names (View › Under names), each where it applies. Taken, Dimensions and
  Duration are read from the files on demand: a picture's header, a film's
  movie header, else `ffprobe`. The Type column's header sorts.
- **Folders first is a setting** (#10, Settings › Folders and views ›
  Sorting, and View › Folders first): off, folders sort with the files, so
  the newest item comes first by date. A folder has no size of its own:
  by size it sorts below every file.
- **A folder remembers its order and view** when asked (ADR-132, View ›
  Remember for this folder): every pane that shows it shows it so, sorted,
  grouped and in the list or the grid, the pane's own coming back elsewhere.
  It follows the folder through Skwir's renames and moves. Each column of
  the Columns view is in its own folder's order.
- **Git state** (ADR-134, Settings › Folders and views › Git, on by default):
  every view marks a file in a repository on its picture's corner, each state
  its own shape: a sign for a conflict, a dot for a change, a check for what
  is staged, a plus for what is new; a folder holds the strongest state below
  it, what is ignored is unmarked. It is read as `git status` says it, by
  Skwir's own helper, which runs and writes nothing, and changes made
  elsewhere (a commit, `git add`, a checkout) show on their own. A Git column,
  a caption and groups (In conflict, Changed, Staged, New, Unchanged,
  Ignored) sort and show it; a screen reader hears it with the name.
- **History** (ADR-133): a file's or a folder's commits, in the preview's
  History, the branches and tags at each, the top folder's drawn as a graph
  of its merges. A file's follows its renames, as `git log --follow`. A
  commit opens as its patch below the list, colored as a diff; its menu
  copies its hash or its summary.
- **What a copy brings shows where it will land** (ADR-135): a copy, a move to
  another drive, an extraction, a restore, an undo or a redo shows what it
  brings in the folder shown before it lands, where it will be in the pane's
  order and groups, dimmed, tinted to how far it came, with "42 %",
  "waiting" or "paused". Pointed at, it says where it comes from and how long
  is left; pressed, it opens its card in Activity. It shows in every view,
  and a group no file is in yet gets a dimmed heading of its own. Copies by
  rsync, rclone, `sftp`, `gio` and `kioclient` are followed file by file
  where the system tells it.
- **A file another program is writing says so** with a "writing" pill, until
  it is closed (or quiet for 2 s on macOS and Windows).
- **A folder's preview shows its README or its cover** (Settings › Folders and
  views › Previews, on by default): the first of a list of names it holds
  (`README.md`, `README`, `cover.*`, `folder.*` and others), which you can
  edit; a file nothing previews is passed over for the next.
- **Play from the files' menu**: any number of tracks go to the pinned player
  in the pane's order, a film opens in the quick preview and plays there.
  What plays wears a badge on its picture in every view, a click on it
  pausing or playing on; a screen reader hears "playing" or "paused".
- **Formulas are typeset** (ADR-129) in notebooks, Markdown (`$`, `$$`,
  GitHub's math blocks), web pages that load MathJax or KaTeX, MathML in books
  and pages, and footnotes, by `skwir-math-worker` (KaTeX's TeX and fonts,
  through RaTeX), optional as the Mermaid helper is: Linux's packages ship it
  as `skwir-math`, Nix's under `withMath`, Windows' and macOS's carry it.
  Without it a formula stays the TeX it was written in. Equations are
  numbered by their `\tag` alone, as Jupyter has it; a tall formula grows
  its own line only; copied or read aloud, a formula is its TeX.
- **Notebooks show as Jupyter shows them**: each cell read on its own, a
  pandas table as a table, HTML results and pictures pasted into a cell, a
  result's formulas typeset as JupyterLab sets them.
- **Tables size their columns by their content** and a wide one scrolls
  sideways, rather than every column taking an equal share and its words
  broken anywhere. Quotations, lists and paragraphs are spaced as a page has
  them.
- **Contents is in every document's bar** (Markdown, HTML, notebooks, word
  processors' documents, books, messages), disabled where there is nothing to
  list.
- **The preview's bar keeps its tools in place**: Source, 3D, Full preview
  and View as hex stand at its end, beside More, each lit while on, so a
  tool clicked stays under the pointer, and the bar changes once a click,
  as its answer comes. More has Open With and its submenu, as the file menu
  has; View as hex is last there.
- **A film fills its view**: Fit enlarges a small film as players do, where a
  picture keeps its pixels; a film has no Fit width.
- **Activity is one floating panel** (ADR-114 amended) above the footer's
  strip: it opens by itself for an action that lasts, stays open while you
  work elsewhere, and goes once the work has nothing more to show. Its
  chevron folds it until the next long action (Settings › General › Actions
  › Open Activity by itself turns that off); Ctrl+Shift+J gives it the
  keyboard, Escape gives the keyboard back. Earlier is folded at its foot
  with its count. The tray and its pin are gone.
- **Narrow windows** (ADR-010 amended): where its pages no longer fit beside
  it, Settings lists them in a menu at its title, its search under it, and
  a setting's control goes under its words rather than cut them. Everywhere,
  a text beside an icon or a button wraps at its widest word rather than run
  past its card (vendored gpui 0061); tooltips, drags, the palette and menus
  keep their lines whole.
- **Pickers scroll** under a scrollbar, by the wheel too: the palette,
  Choose, the tag editor and a form's choices. A palette row stays one line.
- **The Plugins page has a filter** and lists plugins by name; the Exclusions
  page lists its categories, groups and rows by name (ADR-125 amended).
- **Entering a folder no longer flashes empty**: the folder left stays drawn,
  its pictures too, until the one gone to is whole, 150 ms at most. A folder
  sorted or grouped by dates or sizes appears in its groups at once.
- **A first start shows the grid**, as most file managers do; a window still
  comes back in the view it was left in.
- **A file hidden in a way its name does not say** (Windows' attribute, a
  Mac's flag, a hidden folder a tag's place found it in) wears a crossed eye
  on its picture, never a fade, which says cut. A screen reader hears "cut"
  and "hidden".
- **One line, one item, one folder** are counted in the singular.
- **A remounted GVfs server opens at once**, once its folder answers, rather
  than failing for a second or so after it was ejected and connected to
  again; rclone's servers are waited for however long rclone takes to list
  them.
- **A one-line field takes 32,767 characters at most** (the address, the
  palette, a rename, a prompt, as Qt's fields hold): the paths of 20,000
  copied files pasted into the address held the window while their 600 KB
  were laid out.
- **Settings finds what you type word by word**, whatever its case or
  accents ("editeur" finds "éditeur"), in its search and in every page's
  filter alike, and finds a plugin by where it comes from too.
- **A player opening a track or a playlist on a server that stopped
  answering no longer holds up other folders' work**: it waits in that
  server's lane alone.
- **Without a session runtime folder** (no `XDG_RUNTIME_DIR`), Skwir keeps
  its sockets and mount points in a folder of your own in the temporary
  folder, made private as the runtime folder is, instead of going without.
- **A long text no longer moves sideways after it shows**: its line numbers
  have room for every line from the first frame, where 0.4.0 widened them a
  moment later for a file of 100,000 lines or more. Its scrollbar is about
  the right size from the first frame too.
- **A large download cut short by its server goes on from what is sure**:
  read from an SFTP, GVfs or rclone mount several parts at once, then
  retried once the server answered, it could keep a few kilobytes of zeroes
  the mount gave as its server went. It now goes on from before the last
  32 MiB it was reading, checked against the server.
- **A film's picture comes back after its subtitles are turned off**: now
  and then, turning a film's subtitles off or choosing another of its audio
  tracks left its picture still for good, as GStreamer had already chosen
  the tracks itself. The tracks are now asked for before it chooses.

## 0.4.0 (2026-11-10)

Skwir 0.4.0 opens several windows, draws the window as cards, and keeps what
tools manage and what holds your secrets out of searches and away from agents.
A filter now shows only the folders that lead to a match, a search can show as
a tree, folders appear whole, and Skwir takes less memory at rest.

[Installation instructions](README.md#installing)

- **Several windows** (Ctrl+N): one Skwir, one queue, one History, each window
  with its own tabs and look; Skwir started again opens a window in the one
  running.
- **Cards**, the new look: the panes, the preview and the terminal on the
  window's frame (Settings › Appearance › More settings › Cards off for lines).
- **Exclusions** (#6): Settings › Exclusions lists about 280 kinds of folders
  tools fill and about 245 kinds of secrets, each kept from searches, from
  agents or both.
- **Filters look below**: a filter by tag, type, date, size or rating shows only
  the folders that lead to a match, and in the Tree view a search shows as a
  tree.
- **Folders appear whole**, read and sorted away from the window, which never
  stalls.
- **See-through backgrounds** for the bars, the files and the preview, from 50
  to 100 %.
- **Save as in one line** in Print…, its folders completed as you type, and
  Print Listing… for a search, a tag or the Trash.
- **Activity unfolds** above the footer for an action still going after 1.5 s.
- **The Nix package in variants** (#7), about 1 GB rather than 3.
- **XML and CSV** (#8, #9): XML under other names colored as XML, CSV separated
  by semicolons, tabs or pipes shown as columns.

**Changed from 0.3.1**: the window is drawn as cards; Preview (F11) and
Properties (Alt+Enter, Ctrl+I) are two switches; Skwir started again opens in
the one running (`skwir --new-instance` starts one of its own); Quick filters
and the timeline are each pane's, in the View menu; the private folders of
0.3.1 are read into Exclusions.

**Windows and macOS builds to try** come with this release too. They are made
on Linux and have never run on either system: please [try them and tell us what
happens](docs/HELP-WANTED.md). Skwir itself is for Linux, as in 0.3.1.

### All changes

- **A text preview opens with its colors**: it no longer flashes uncolored
  first, as long as its colors take under about a tenth of a second.
- **Agents and scripts listen whatever ran first**: once Nearby, an rsync copy
  or a Skwir finishing without its window had made Skwir's runtime folder,
  Agents and scripts refused to listen there ("the channel's folder is not the
  user's alone") until the session ended. Each now makes it the user's alone,
  and one made before is closed again.
- **Keys act in the window you are typing in**: after a script or an agent
  moved Skwir's idea of the active window, a paste or a Delete could land in
  another window. The same goes for a second launch at the same moment, which
  now hands over instead of starting a second program, and for a question held
  by a window that closes, which moves to the next window.
- **Delete no longer takes folders shown only as the way to a search's hits**:
  Invert, the rubber band and a sweep leave them out as Select All did.
- **Renaming a folder under a filter keeps it shown and selected**, F5 asks
  again about every folder, and a change now re-checks only the folders above
  it, so a run of small changes no longer leaves folders hidden.
- **Exclusions keep what the list cannot show** through a change, say when an
  entry cannot be read, and ask the login shell apart from the terminal, so a
  shell's start-up can no longer stop Skwir.
- **Names break only between whole characters**, Devanagari and combining marks
  included, in the grid and under a drag.
- **Print and Save follow one reading of a typed path**: `~` then Enter saves
  in your home folder as the name shown, a folder that did not answer is asked
  again, and one you may not list is no longer called missing.
- **Cards draw with less work**: their outline no longer opens a costly pass in
  each frame, and it stays sharp at fractional scales.
- **Properties no longer blanks while a file grows**, and a retry that finds its
  work already done says so.
- **Less memory at rest on Linux**, about 30 MiB: the code a start runs is
  now laid out together in the program, so the rest of it is no longer
  loaded along with it.
- **Skwir starts lighter where rclone is installed**: it no longer runs rclone
  twice at each start to list your remotes, while its configuration is
  unchanged. An encrypted configuration is still asked each time, its names
  never written down, and F5 in the Network section asks again.
- **A search can show as a tree**: in the Tree view, what `Ctrl+F` finds is laid
  out under its folders, which fold; those only on the way are dimmed, and are
  left out of Select All. The List view stays flat.
- **A filter by tag, type, date, size or rating now shows only the folders that
  lead to a match**: they appear as they are found, dimmed when they do not
  match themselves, and the footer says when it is still looking. A folder
  Skwir cannot look into stays. Names and patterns still look in the folder
  shown alone.
- **The address field's text no longer jumps when it is focused**: it stays
  where it first appears as the suggestions arrive. Text fields in dialogs and
  popups now sit centred in their selection and caret, and text set to be
  centred or right-aligned there is drawn so.
- **XML under another name is colored as XML** (#8): a `.ofx` that declares
  itself XML, a dialect such as `.xliff`, `.xsl`, `.atom` or `.rdf`, or a file
  with no extension. A name a grammar knows keeps its colors.
- **Code colors follow a file's type where its name says nothing**: a script
  with no extension by its `#!` line, and JSON, Python or Lisp files under names
  of their own, such as `.geojson`, `.har` or `.wsgi`.
- **Printing goes by what a file holds where its name says nothing**, as its
  preview does: a PDF with no extension prints as a PDF, and code prints in
  its colors, a selection included.
- **Files in UTF-16 or with a byte order mark** are recognized by what they
  declare: XML, and scripts by their `#!` line.
- **CSV files separated by semicolons** (#9), tabs or pipes show as their
  columns: the separator is read from the file, a `sep=` first line included,
  and the preview's details name it.
- **CSV files on Windows with Excel installed** show as tables: the system
  calls them Excel workbooks, and the preview now goes by what the file holds
  when the two disagree.
- **Exclusions, one list of what Skwir treats apart** (#6): Settings ›
  Exclusions lists the folders tools fill with what they manage themselves, by kind
  (version control, project environments, build output, toolchains and
  packages by language, editors, containers, games, AI models and agents,
  caches, the system's), about 280 on Linux from research across
  ecosystems, with what each holds, and about 245 secrets kept from agents:
  keys and key files wherever they are, tools' sign-ins, browsers' and mail
  clients' profiles, password managers, wallets, messaging apps, shell
  histories. Each kind is kept
  from searches (and tag counts and the timeline), from agents, or both, by a
  switch; each folder by a tick; your own folders go in Skwir's kinds or
  yours, as a name (`node_modules`), a path, a pattern (`*.log`,
  `cmake-build-*`, `~/Projects/*/out`, `regex:…`) of files, folders or both, a name only beside the file of the tool
  that makes it (`target` beside `Cargo.toml`), or a folder holding a marker
  (`CACHEDIR.TAG`, `.private`). What you change is kept as what differs, so
  what a later version adds reaches you; the private folders of 0.3.1 are
  read among them. Only you can make a private folder readable: an agent
  asking is refused. A path may start at a variable (`$CARGO_HOME/registry`,
  `${CARGO_HOME:-~/.cargo}/registry`), and Skwir's follow the variables their
  tools read, those your login shell exports included; keyrings, password
  stores and browser profiles are found by what they hold, wherever they
  are.
- **Hidden files in tag places** (#6): a tagged `~/.config` is listed in its
  tag's place; Show hidden files decides what shows, a file inside a hidden
  folder too, as a search without `hidden:true` finds it. A place or a folder
  with only hidden files says so, with Show hidden files.
- **Searches follow Show hidden files**: with hidden files shown, a search
  finds them too, and runs again as you turn them on or off; `hidden:true`
  always finds and shows them, `hidden:false` never does.
- **Searches say what they walked past**: "· 3 excluded" in the
  footer; the where pill's **Excluded files and folders** (`excluded:true`) searches
  them too, as a search of such a folder itself does. A trash is never
  walked.
- **The Nix package in variants** (#7): the closure is about 1 GB, not 3 GB
  (the Rust toolchain no longer rides along); `minimal` (270 MiB) carries no
  optional helper, `full` every reader; `.override { withMedia = false; }`
  and the other flags pick what you need; PDFs open through nixpkgs' PDFium;
  the helpers are off your PATH.
- **Cards, the new look** (on by default; Settings › Appearance › More settings › Cards off
  gives the window of earlier versions, apart by lines): the panes,
  the preview's parts and the terminal are drawn as cards on the window's frame, a
  shade under the files (in a light look the desktop's own window color, the
  cards' bars between the two), each card outlined by a pixel, apart by a 6 px
  gutter rather than by lines; the sidebar and the tabs lie on the frame. The cards run to the
  window's edges, the top excepted, where the frame's own row is, square where
  they meet them and rounded where they stand apart; on a tiled window the top
  gutter goes too. Split, Properties and Preview, and the sidebar's toggle and
  More while it is put away, stay on the frame: the pane's row ends before
  them with a rounded corner, curving down to the files, and the preview's
  card starts under them. While the window is split, the active pane's row is
  underlined in the accent and the other pane steps down a shade. The gutter
  between two cards is the edge to drag, lit under the pointer. With the window
  see-through, the frame lets the desktop through as the bars do, each ground
  painted once.
- **The colors of Hyprland's desktop shells**: Automatic colors now wear the GTK
  style sheet laid over your theme (`~/.config/gtk-3.0/gtk.css`, else GTK 4's),
  where Noctalia, Caelestia and Dux Shell write their colors, and follow it as
  they write it again (a new wallpaper); the color schemes of qtengine and
  hyprqt6engine beside qt6ct's; and, on Omarchy, its theme. Where the sheet names
  a sidebar color of its own (Noctalia's, adw-gtk3's), the cards lie on it.
- **Selected text reads on a dark selection**: where the desktop's selection is
  dark in a light look (Noctalia's), the text selected in a field, a preview,
  the code view, an inspection's table or bytes and the terminal is written in
  the selection's own text color, as Dolphin writes it, instead of staying dark
  on it; a line pointed at and a drop's target are a fainter band there, so
  their text still reads. A button that is on, under the pointer, turns its
  icon back with its words, instead of leaving a white icon on the hover's
  light ground; a menu button's chevron (View's) takes its icon's color while
  its menu is open; the Tags dialog's check box on the highlighted row is
  drawn in the selection's colors instead of the accent, which may be the
  selection's own. Whatever is chosen draws all it holds in the selection's
  text color, whichever way it came to be chosen: the Undo history's chevron
  while it is open, a menu's row while its submenu is open, a popup's row the
  keyboard is on, Activity's pin, a shortcut being edited, a board's card, the
  sidebar's eject under the pointer, the cursor's ring on a selected file, the
  timeline's bars and counts in the range chosen, and the icons of a desktop's
  color scheme on a selected row; and under the pointer, a search's pill
  turns its × dark with its words instead of leaving it white on the hover's
  light ground.
- **See-through fields**: with the window's background let through, the address
  field, the view buttons and the tab shown let it through as their bar does,
  instead of staying solid.
- **Rounded corners keep what they hold**: a folder's pictures in the grid, the
  board's pictures, the dock's cover and the Settings dialog's content stop at
  their rounded corners instead of showing square ones past them.
- **The terminal is written at the code's size**: the desktop's monospace size
  at 100 %, as the code view and the desktop's own terminal write it, and Code
  text's percentage of it. It was drawn about 7 % smaller.
- **The line between split panes snaps to the middle**: dragged within 12 px
  of it, it goes there and stays until the pointer moves on, so the panes are
  even again without a double click. The line between Properties and the
  preview, and between an archive's view and the member it shows, does the
  same where it started.
- **Print Listing… anywhere**: with nothing selected, a search, a tag, the
  Trash, Recent or the shelf prints its listing as a folder does, as the pane
  shows it, filtered or not, titled by its name and what filters it. Where the
  files come from several folders, each one's folder is printed beside it; in
  the Trash, when each was deleted. A tag listed says how many files it holds.
- **Save as, in one line**: choosing PDF in Print…'s dialog shows where it
  goes, folder and name together (`~/Documents/notes.pdf`): beside the file (or
  in the folder listed, a search's folder, Documents for the Trash), the name
  but `.pdf` selected so typing renames it. Folders are completed as you type,
  as in the address field, in a list under it that scrolls and folds once you
  leave it (Tab fills in or takes a folder, Down goes into the list, Alt+Up
  goes to the folder above, Ctrl+Z takes a folder chosen back), keeping the
  name; the other pane's folder, the folders chosen before (kept from one run
  to the next) and the sidebar's places and bookmarks are a click or Down
  away, and a press elsewhere in the dialog folds the list. Choosing PDF with a
  click puts the keyboard in Save as, its name selected to be typed over. A
  folder left without a name gets it back. The name follows the
  layout until you type one. The dialog says when the folder already holds that
  name, and holds Save back, saying why, while the folder is none, relative, or
  the name one no file can have. The folder chosen is kept for the next PDF.
- **Show**: the notice of a PDF saved, an archive made or anything else made
  in a folder no pane shows says where it went and offers Show, which goes
  there with it selected.
- **A dialog's field that offers choices** has its button inside it, at its
  end (up while its list shows), as a combobox does; Save as's list has a
  scroll bar, and a path it cannot save at reddens the field and its note.
- **A choice clicked in a dialog that shows a field to type in** (Pages…'s
  pages) puts the keyboard there; a press elsewhere in a dialog folds the list
  of a choice unfolded.
- **A field of a dialog that offers choices and takes any text** lists every
  choice when unfolded, rather than only the one it holds; what is typed in it
  still narrows the list, and Enter takes what was typed rather than the first
  choice matching it (`~/` saved in the folder first offered, not the home
  folder): Down goes into the list.
- **About**'s buttons stay on one line, the dialog as wide as they need: in
  0.3.1 Licences went to a line of its own. Licences now comes after Copy
  details, before Website and Source code, which open the browser.
- **About and the shortcuts overview stay open when clicked inside** while
  a text is previewed: a click in either closed it, and About's ✕ closed it
  only to open it again.
- **Settings, the shortcuts overview and About close a menu left open** as
  they appear: drawn over them, it stayed over Settings, and a click inside
  the overview or About closed them instead.
- **A folder's preview has no toolbar**: it said how many items the folder
  holds, which Properties says above it, and its More held nothing the pane's
  menu lacks but View as hex, which did nothing. View as hex is no longer
  offered for a pipe, a socket, a device or a link that leads nowhere either.
- **Preview and Properties are two switches**: F11 and the Preview button show
  or hide the preview, Alt+Enter, Ctrl+I and a new Properties button beside it
  show or hide Properties, and the side panel is there while either is on.
  Each press undoes the one before, on a file, a folder or a pipe, from a
  closed panel or an open one: Alt+Enter on a folder used to open the panel
  and never close it. Properties can fill the panel alone, with no preview
  read. With Preview alone, a folder shows its icon and how many items it
  holds; Properties shows only when asked. The card above the panel is no
  longer a button.
- **Properties no longer jump as they fill in**: rows read a moment later (On
  disk, Opens with, the checksums, the drive) are there at once, labelled, and
  their values fill in without moving anything. General ends with what is
  shown measured in its own unit (a folder's Contains, a picture's Dimensions,
  a document's Pages, a track's Duration); the rest of Content is the last
  group. What is beside a file (its sidecars, whatever their form: `x.jpg.xmp`,
  Adobe's `x.xmp`, a Mac's `._x`, TagSpaces' `.ts`) is read with the rest of
  its metadata, and the card keeps its icon's place while the icon is read.
  Copying a folder of photos with Adobe's `x.xmp` sidecars no longer reads the
  folder once for each photo.
- **A search shows its files' tags**: a file a search found had its size and
  date but never its tags, rating or what is beside it, in its row or in
  Properties. Its rows are now read as a folder's are, as they come into view;
  a sort by rating waits for what it sorts by, a sort by size does not. A
  file whose name several types claim gets its Opens with with the rest, and
  with Properties alone at all.
- **Several windows**: Ctrl+N (or More › New window) opens a window on the
  folder shown, looking as the window it came from; a folder's and a place's
  menus have Open in New Window, a tab's Move to New Window. The windows are one
  Skwir: one queue, so two copies to one disk still take turns; one History, so
  Ctrl+Z in any window undoes the last thing done anywhere; one Activity; one
  plays at a time (a play started in a window pauses another's where it is, to
  go on from there when played again; closing a window stops what it plays);
  one Settings dialog. Each window comes back where it was and as big,
  maximized if it was (where it was only where the system lets a program
  say: not on Wayland, whose compositor places windows), and a new window
  takes the size of the one it comes from, a step from it. Each window has its own tabs, split, panels and
  look; what an action did is shown, and its toast said, in the window that
  asked. Ctrl+Shift+W closes a window, as Ctrl+W does on its last tab (the
  last window too, as its close button does); Ctrl+Shift+T brings it back with its tabs. With At startup
  set to come back, every window comes back as it was, remembered as it
  changes: Quit keeps them all, a window closed alone is forgotten. Agents and
  scripts reach every window (`window.new`, `window.close`, `window.select`,
  `window.list`, `window.open`; `tab.move` to a window or a new one).
- **A window last used with the keyboard takes a drop**: files dragged onto it
  from another application landed on nothing.
- **The folder you came from is selected wherever you go up**: a place of the
  trail, two levels up or more, the sidebar's, the columns view's, as Alt+Up
  already did; a hidden folder left no longer turns hidden files on.
- **The Undo history shows why an Undo waits, whole**: the end of the line
  under an action held by a later one ("first: it touched what this did") was
  hidden under a scrollbar once it wrapped, and a long name ran past the
  History's edge; it now wraps and the History is as tall as it. The address
  card's rows of buttons (Add a term, Search in) are no longer cut when they
  wrap either.
- **A narrow pane's row fits**: in a narrow pane the address field gives up
  its Search, Bookmark and Tags buttons (Ctrl+F, Ctrl+D and Alt+G remain)
  rather than drawing the View button over the pane's corner, and the view
  buttons show wherever they fit, however long the folder's path.
- **Up beside Back and Forward, and the view buttons put away**: the view
  buttons' menu (their right-click, or View › Buttons…) has a switch in its
  View buttons heading; off, one button stands for them, the view shown, and
  opens the View menu, as in a narrow pane, its right-click giving the menu
  back. Under
  Navigation buttons, Up adds an arrow after Back and Forward that goes to the
  folder above (or the place before in a tag's trail), as Alt+Up does,
  dimmed at the top. Both are also in Settings › General › Address; Up is
  off and the view buttons on until you choose otherwise.
- **What was already done is said so**: extracting an archive again whose
  folder holds what it lists, pasting a copy where the same one is, moving a
  file into the folder it is in, trashing a file already gone, tagging a file
  with a tag it has, or undoing what you had put back by hand no longer says
  it did it: the notice says “photos.zip” was already extracted to Downloads,
  with Show and no Undo. An action that did part of it says both: "Copied 3
  items to Docs; 2 were already there" (it said "Copied 5 items", or "Copied
  0 items" when all were). A folder that differs from what it would make is
  asked about as a name taken, as before.
- **Activity unfolds for a long action**: an action you asked that is still
  going after 1.5 s (a slider among General's More settings, from 0.5 to 5 s)
  opens Activity above the footer of its window, with its bar, speed, time
  left, Pause and Cancel. It takes room rather than covering the files and
  leaves the keyboard where it is; quicker actions, and those of other
  windows, stay in the footer's strip. Its chevron folds it into the strip for
  that window, remembered; the pin of Activity opened from the strip unfolds it
  again. Every window, pinned before or not, starts unfolded.
- **The sidebar's free space stays current**: a drive's "free of" and its bar
  were measured at start and when drives came and went, so a Skwir open for
  hours showed the morning's numbers, even after copying gigabytes onto the
  drive. They are now measured again when a window comes back to the front,
  when an action ends, and every minute while a window has the keyboard; a
  server's mount when the window comes back and when an action wrote there.
  Asking does not wake a sleeping drive.
- **Skwir started again opens in the one running**: a launcher, a browser's
  Show in Folder or `skwir ~/Documents` opens a window there, on the folder
  asked, rather than a second Skwir that knows nothing of the first; with
  General › Open folders from other programs in set to A tab, it opens as a tab
  of the window used last, and Skwir started with no folder brings that window
  forward. Only a Skwir of the same build, with the same settings, on the same
  display takes a launch; `skwir --new-instance` starts one of its own.
- **Quick filters and the timeline are each pane's**: both are in the View
  menu, side by side, and act on the pane it hangs from, so the panes of a
  split each have their own, and the timeline stays under its pane rather than
  following the active one. A split or a tab takes them from the pane it comes
  from; the window remembers them as it remembers the view. The timeline left
  More, and Quick filters left Settings (on there, they come on in the panes).
  A timeline bar of a folder's own files now filters the folder as Quick
  filters' year does, the filter kept as you go until taken off with its ×,
  and its bars count the folder's files alone; over its folders inside, or by
  when pictures were taken, a bar still opens a search.
- **What plays stays in sight**: a track kept playing goes under Properties
  when Preview is turned off, where it used to vanish while still playing, and
  to the footer's strip when both are off. A click on it there, or on the
  strip's title, turns Preview on and shows the track as it plays; a film's
  Fullscreen goes there too, Preview off or on.
- **The player's seek bar** has a knob, and a drag that leaves the bar still
  moves it: let go anywhere, it seeks there.
- **Sliders in Settings**: a setting judged as it changes can be a slider
  rather than a number to type, first Tags suggested in the sidebar. Left and
  Right step it, Page Up and Page Down by a tenth, Home and End to its ends.
- **See-through backgrounds**: Settings › Appearance › More settings ›
  Background opacity (the bars, the tabs, the sidebar), Files background
  opacity (the files, the terminal) and Preview background opacity (whatever
  a preview shows: text, tables, music, the room around a picture, a page or
  a film, and Properties beside it), from 50 to 100 %. What is behind the
  window shows through, blurred where the desktop blurs it, while text, icons,
  pictures, menus and dialogs stay whole; a table's rows, headers and code
  blocks let it through as the preview around them does. The window stays
  opaque while the desktop asks for more contrast.
- **A dragged file's name** is written under its icon on up to three lines, as
  the grid writes names, a long one keeping its beginning and its end, rather
  than on one line stretching far beside it.
- **Names on several lines break where they read best**, in the grid and under
  a dragged icon: lines about as long as each other, broken at a space, before
  the extension or after a separator rather than mid-word, never leaving a
  character or two alone on the last line (`photograph_final.jp` over `eg` is
  now `photograph_` over `final.jpeg`).
- **Out of the window, a drag keeps its name** (Wayland): other applications
  see the same icon and name as Skwir, as sharp on a scaled display.
- **A drag brought back into the window** no longer shows its icon twice.
- **Dragging files marks only where they would go**: a folder, a place, a tab
  or a column under the pointer, no longer the pane or the sidebar around it as
  well.
- **A folder appears whole**: opened, it shows its files all at once when it is
  listed, rather than streaming in and moving under the eye, and a large one is
  ready sooner (`/nix/store`'s 390 000 entries in about half a second rather
  than 0.72 s). It is read and sorted away from the window, which never stalls
  meanwhile, and says how many items it has read so far. Searches, the Trash
  and Nearby still show what they find as they find it.
- **Sorting a large folder anew** (a column's header, the direction, hidden
  files) no longer stalls the window: the rows keep their order until the new
  one is ready, a moment later.

## 0.3.1 (2026-11-05)

Skwir 0.3.1 writes at your desktop's text size and lets you choose your own:
the whole window from 80 to 200 %, the files, reading and code each apart. It
follows your desktop's fonts and colors more closely, offers twelve palettes,
and comes with its own fonts.

[Installation instructions](README.md#installing)

- **Text sizes**: Settings › Appearance › Text size for the window, Files text
  size for the views, Settings › Reading for documents and code; bars, rows and
  menus grow with the text while icons and pictures keep their size.
- **Fonts from** and **Colors from** choose whose fonts and colors Skwir wears:
  your desktop's, Skwir's own, GTK's or Qt's.
- **Palettes**: Skwir, Paper, Slate, Black, Solarized, Nord, Gruvbox,
  Catppuccin, Dracula, Rosé Pine, Tokyo Night and Everforest, worn as you go
  through the list, saved only when you take one.
- **Skwir's own fonts**, Inter and JetBrains Mono, come with its packages.
- **Breeze's icons** take your color scheme's accent, as KDE's applications draw
  them, and bold text in variable fonts (Noto Sans, Cantarell, Ubuntu Sans) is
  drawn bold.
- **Automatic** says what it comes to: "Automatic (Breeze)", the theme it
  gives, the engine installed.
- **Usage** selects files and folders inside folders, and keeps up with a
  folder whose files keep changing for a quarter to a half of the work.
- **Grammars** settings say where grammars were looked for and why one cannot
  be used.

**Changed from 0.3.0**: at 100 % text is your desktop's size times its text
scaling (on a desktop at 10 pt, 13.3 px rather than 14); buttons, menus and
dialogs are written at the body size, the smaller size kept for shortcuts,
counts and headers; Colors from replaces Desktop colors, and if you had turned
Desktop colors off, Skwir keeps its own colors and fonts.

**Windows and macOS builds to try** now draw in the system's font and colors,
and Windows' follows its Text size. They are made on Linux and have never run on
either system: please [try them and tell us what happens](docs/HELP-WANTED.md).
Skwir itself is for Linux, as in 0.3.0.

### All changes

- **Text sizes**: the whole window's text has a size, from 80 to 200 %
  (Settings › Appearance › Text size), and the file views' a size of their own
  (Files text size, or "Files text: larger" in the palette). Bars, rows,
  menus, labels and columns grow with the text while icons and pictures keep
  their size. Names in the grid are now as large as in the list, and tab titles
  and Properties' values as large as the sidebar's places. At 100 % Skwir now
  writes at your desktop's font size, times its text scaling, as its other
  applications do: on a desktop at 10 pt, text is 13.3 px rather than 14, a
  little smaller than before, while tooltips, settings' descriptions and
  messages are written at that size rather than smaller. **Fonts from**
  (Settings › Appearance) chooses whose fonts and sizes Skwir follows: your
  desktop's, Skwir's own (Inter and JetBrains Mono, at your desktop's sizes),
  or GTK's or Qt's where they are set up apart. **Colors from** replaces Desktop colors with the same choices for
  the colors, Qt's color schemes (qt5ct, qt6ct, LXQt) now read too; if you
  had turned Desktop colors off, Skwir keeps its own colors and fonts. A font's Automatic says the family it comes to,
  each size the points it comes to, written in its list at that size, and About's Copy details says the
  display's scale and the text's sizes. A change made in qt5ct, qt6ct, LXQt or
  GTK's settings is taken in as it is saved, and on Wayland GTK's fonts are
  read in the order GTK's applications read them.
  Reading and code have sizes of their own too (Settings › Reading): each file
  opens at its size, the preview's − and + changing only the file shown, and
  tables and the byte view, which could not be enlarged, now follow them.
- **Text you read or act on is written at the body size**: buttons, menus'
  choices, the toolbar's labels, the footer, dialogs and settings' choices;
  the smaller size is kept for shortcuts, counts, column headers and what is
  said under a name, and badges such as the grid's tags are no smaller than
  any desktop's smallest text. Every dialog's title is written at the title
  size. Dialogs, tabs and tooltips grow with the text, never wider than the
  window, while switches and tags' dots keep their size, as icons do. An
  empty folder's or place's message no longer runs past a narrow pane.
- **Bold text in variable fonts**: on Linux, bold and semibold text in a variable
  font, such as Noto Sans on Fedora and NixOS, Cantarell or Ubuntu Sans, is now
  drawn bold, where it was drawn regular: headings and bold in previews, titles.
- **Breeze's icons in your colors**: folders and the other icons Breeze draws
  in the color scheme's colors now take the accent and the warning, error and
  success colors as KDE's applications draw them, where large folders were
  drawn flat in the text's color, grey or black.
- **Skwir's own fonts**, Inter and JetBrains Mono for code, now come with its
  packages, so choosing them looks the same everywhere, and macOS and Windows
  write code in JetBrains Mono by default. They are read only when drawn.
- **Automatic says what it gives**: in Settings, a setting left on Automatic
  outlines the choice it comes to now (the theme's Light or Dark, GTK or Qt,
  the document, DjVu and video engine installed, where servers are kept), or
  says it beside, "Automatic (Breeze)", as a language's grammar does.
- **macOS and Windows** draw the window in their own interface font (San
  Francisco, Segoe UI) rather than Inter, and Windows' Text size, in its
  Accessibility settings, enlarges Skwir's text as it changes. They wear their
  colors too: on macOS those it draws its own windows in, Increase contrast's
  when it is on; on Windows the accent, and a contrast theme's colors while one
  is on.
- **Palettes**: Colors from also offers twelve palettes, worn whatever the
  desktop says but its more contrast: Skwir, Paper, Slate and Black, and
  Solarized, Nord, Gruvbox, Catppuccin, Dracula, Rosé Pine, Tokyo Night and
  Everforest as their makers publish them, each with its own accent, terminal
  colors and code colors (Reading's Default). Each is drawn in the list as a
  small window in its colors, and the window wears the one highlighted while
  the list is open; nothing is saved until one is taken.
- **The desktop followed more closely**: GNOME's Large Text shows as it is
  turned on or off, and on X11 it no longer enlarges the text twice; a settings
  portal that stops answering no longer stops Skwir following the desktop; on
  Wayland, where the portal names no font, GTK's settings are read as GTK reads
  them; a print is written in the fonts Fonts from chooses.
- **Select inside folders in Usage**: a click on a block inside a folder
  selects that file or folder, at any depth, to open, copy or act on as any
  other, and the arrows move among the blocks inside folders. What is selected
  there follows a rename, and is read only when it changes.
- **Usage while files keep coming**: a folder whose files keep changing is
  counted again at a pace, the map at most a second behind, for a half to a
  quarter of the work it took.
- **Grammars**: Settings › Reading › Grammars says where grammars were looked
  for and what was nearly found (a repository a folder too deep, a
  configuration that does not read), each with what to do. An editor's
  grammar library is colored with its grammar's own repository's queries or
  the system's, never another editor's, checked before it is offered and
  named by both ("tree-sitter CLI, with Emacs's library"); one that cannot be
  used says whether its library or its queries are refused, and what to do. A
  library in the system's folders is the system's, not Emacs's.
- **Dragging** names what it carries on one line, in the window's font,
  where a name broke at each dot or dash, in a font of gpui's choosing.
- **The board** keeps every column filled after another view and back, where
  all but the place's own showed empty.
- **Print Listing…** is what the folder's menu calls printing its listing, as
  the palette does; Print… stays for files.
- **More settings** points down at a settings page's end, and Fewer settings
  up, where the page goes; More settings pointed right, as a link to another
  page does.

## 0.3.0 (2026-11-03)

Skwir 0.3 reaches servers, phones and cameras: type an address and it mounts
the server with a tool you have, lists the servers your network announces and
the phones you plug in, and copies to and from them in batches, going on from
where a server stopped. What runs stands in the footer, saying how fast it goes
and how long it has left, and closing the window no longer stops it. The
address field is now one field to go somewhere, filter the folder and search
below it as you type, and what you filter by stays as you go. Skwir prints
what it previews, booklets included, makes smaller copies of pictures and
PDFs, and colors code with the tree-sitter grammars your editors installed.
Menus open their submenus beside them, F1 lists keys by topic, and a tag looks
the same everywhere. FB2 and Kindle books open beside EPUB. Each release now
offers builds to try on Windows and macOS.

[Installation instructions](README.md#installing)

- **Servers**: `sftp://`, `smb://`, `dav://`, `ftp://`, `nfs://`, `afp://`,
  `s3://` and rclone's remotes open as folders, mounted by sshfs, GVfs, KIO or
  rclone, whichever you have. Passwords are asked in the window and kept in
  your keyring only if you ask. Servers stand in the sidebar's Network section,
  added and set up from Skwir, and Nearby lists those your network announces
  ([the guide](docs/guide.md#servers-phones-and-cameras)).
- **Phones and cameras** are listed as soon as they are plugged in, and mounted
  once you open them. On KDE's desktop, a phone KDE holds opens through it.
- **Copies** to and from a server go in batches, a large file in parts, and
  within one server on the server. Actions that share nothing run at once, and
  an action an error stopped is retried from where it stopped.
- **What runs** stands at the end of the footer, saying how fast it goes and
  how long it has left, and how far the whole queue has come ("2 of 3 · 47 % ·
  1 waiting"); `Ctrl+Shift+J` opens Activity, with each action, what waits its
  turn and what failed this session. An action that lasts more than a moment
  says as it starts that it gets ready, goes, or waits its turn, on a tint.
  Closing the window stops nothing: Skwir finishes without it, an icon in the
  tray, and the desktop is told when a long action ends.
- **Undo history**: the arrow beside Undo in the footer (or `Ctrl+Alt+Z`, or
  More › Undo history…) lists what you did, each with its own Undo. An action
  can be undone on its own unless a later one touched the same files: then it
  says which, and offers to undo them together.
- **The address field**: `Ctrl+Shift+F` filters this folder and `Ctrl+F`
  searches it and its subfolders, both as you type, one switch between them.
  The field offers places, tags, tabs, history and commands; `#tag` finds a
  tag; a Search button ends it.
- **Filters stay as you go**: a kind, a tag, a date or a size you filter by is
  kept in every folder and search you open, until you take it off; Quick
  filters offer what to narrow to anywhere. Back shows each place as you left
  it, and `Ctrl+D` keeps a filtered folder under Saved with its filter.
- **Menus** open their submenus beside them, show a setting as one row of
  choices, and group the file menu by what is done to the file. **F1** lists
  the keys by topic, in columns, and finds a shortcut by what it does or by its
  keys, as Settings › Keyboard does.
- **Tags** are drawn as the same chips everywhere, named on the grid's tiles
  where there is room, each with its menu; a pinned tag is a command you can
  give a key.
- **Tabs** are pills, a split tab named by both its panes, or a list in the
  sidebar.
- **The timeline** counts size as well as files, by the time you choose
  (modified, created, opened, or when a picture was taken), and takes drags and
  the keyboard.
- **Encrypted drives** can remember their passphrase in your keyring.
- **Books** in FB2 and Mobipocket (MOBI, AZW3) open as EPUBs do, and text can
  be read a screen at a time, the wheel turning a page.
- **Printing**: Print… (`Ctrl+P`) prints what a preview shows, or makes a PDF
  of it: the pages you pick, a booklet of two, four or eight pages a side, a
  contact sheet of pictures, a folder's listing, several files as one job
  ([the guide](docs/guide.md#previews)).
- **Smaller copies**: Reduce Size… makes a smaller copy of a picture or a PDF
  beside it; a PDF keeps its text, links and forms, and a scan's black and
  white is written without loss.
- **Code** is colored by the tree-sitter grammars your editors or your system
  installed (Zed, Helix, Neovim, Emacs) as well as by bat's, chosen language by
  language, and folded and outlined as its grammar says.
- **Typing a name** goes to the next one starting so each time, accents and
  case aside, and brings it to the middle of the view.
- **Builds to try on Windows and macOS** (Apple silicon, macOS 12 or later)
  come with the release, opening archives and playing audio and video now. They
  are made on Linux and have never run on either system
  ([how to help](docs/HELP-WANTED.md)).

Changed from 0.2, which you may notice:

- Closing the window stops nothing that runs: Skwir finishes it without the
  window, then ends. Quit asks while something runs: Finish in the background,
  Stop and quit, or Keep the window.
- What runs is in the footer and in Activity (`Ctrl+Shift+J`), no longer in
  cards piled over the last files of the list; toasts say one answer at a time.
- While an action runs the computer does not go to sleep by itself, and one
  that ran 5 s or more and ends while you are in another window is a desktop
  notification (Settings › General › Actions turns either off).
- A notch of the wheel moves a document 120 px, as browsers do, where it moved
  60; a touchpad moves it as before.
- `Ctrl+F` searches the folder and its subfolders as you type, after a short
  pause; a search that reads contents (`content:`), or the subfolders of a
  server, waits for `Enter`. `Ctrl+Shift+F` filters the folder alone, as words
  typed after `Ctrl+L` still do.
- The Jump overlay is gone: `Ctrl+J` opens the address field, your places
  first.
- In a search, a word starting with `#` is a tag: `#print` is `tag:print`.
  Quote a name that starts with `#` (`"#3"`).
- What you paste, drop, make or extract in a folder is selected there.
- The file menu is regrouped: opening it, copying and keeping it, changing it
  (Move to Trash and Delete last), making or finding from it, its views,
  describing it. Compress, Open With and Tags are submenus.
- A toast's Undo takes back the action it reports, and Undo the last thing you
  asked for, waiting for it if it still runs.
- `Ctrl` and the wheel zoom the pane under the pointer, not the one with the
  keys.
- Narrow by is now Quick filters (View › Quick filters), over any place, and
  what it or the address sets that the files hold (a kind, a tag, a date, a
  size) stays as you open other folders and searches until you take its pill
  off.
- Back and Forward show a place with the filters it had when you left it.
- `Ctrl+D` on a filtered folder (or a tag, the Trash) keeps it with its filter
  under Saved, the sidebar's Searches section renamed; a folder's own menu
  still bookmarks it alone. A saved or recent search runs as it was, without
  the filters you have on now.
- A letter typed again goes to the next name that starts with it, not the same
  one.
- The EPUB plugin is Books now; what you set for it is kept.

Known limits: Linux only, as in 0.2. The Windows and macOS builds are to try,
never run on either system ([how to help](docs/HELP-WANTED.md)). Remote folders
need the tools that mount them; Skwir speaks no network protocol itself. They
were tried against servers run on one machine, a phone and a camera, not every
server and network. Undo history is cleared when Skwir exits.

### All changes

- **Remote folders**: type an address (`sftp://`, `smb://`, `dav://`,
  `ftp://`, `nfs://`, `afp://`…) and Skwir mounts it with what you have
  installed for it (sshfs, GVfs, KIO's kio-fuse, rclone, or your fstab's line),
  in the order Settings › Network › Opening addresses gives, then shows its
  folder. A password, or a server ssh does not know, is asked in the window;
  Remember keeps the password in your desktop's keyring, passwords Nautilus
  remembered are used too, and Forget Password in the server's menu removes
  it. On KDE's desktop, `smb://`, `dav://` and `ftp://` open through KIO, with
  the passwords KDE keeps and KDE's own dialogs asking for a password or about
  a certificate; GVfs is used where it is installed, even before anything
  started it. `s3://bucket/` opens through your own AWS configuration, and any
  remote rclone has opens by its address (`rclone://name/`). The address
  completes the servers Skwir knows and your ssh configuration's hosts.
- **The Network section**: every server stands there, mounted or not: rclone's
  remotes, GVfs's and KDE's, and those you added. A server added by its address
  is kept in Skwir's own list or, on KDE's desktop, in KDE's network folders,
  which Dolphin shows too; Bookmarks stay yours, and a bookmark of a server
  becomes one with Keep as Server. A Network place shows how full its server
  is. Settings › Network lists every server, with the actions of its menu.
- **Servers set up from Skwir**: one Add Server for every kind, a server by its
  address or one of rclone's remotes (a cloud storage, an encrypted remote over
  another, a union of several), in forms made from what rclone asks, a
  sign-in through your browser where a cloud needs one; rclone's configuration
  can be encrypted, its password kept in your keyring. A server's menu edits,
  tests or removes it, and has Mount Options… (read only, rclone's cache,
  bandwidth), Connect at Login (by your system's service manager, for a server
  that asks nothing at login) and, for SFTP, Set Up Key Login…, which puts a
  key of yours on the server over one login (on Windows too, where a server
  that offers only SFTP is reached that way).
- **Nearby**, at the end of the Network section, lists the servers your network
  announces (a NAS, a Mac, a Windows PC), found by Avahi and wsdd while you look
  at it, and only then; a server's menu adds it. A Skwir that crashed leaves no
  wsdd of its own searching the network.
- **Phones and cameras**: a phone plugged in for file transfer, a camera and an
  iPhone are listed among the drives as soon as GVfs offers them, and mounted
  once opened, never because they were plugged in. One another program holds
  says which (KDE's kiod6), and on KDE's desktop a phone KDE holds opens
  through KDE itself, by a helper of Skwir's. A phone over MTP takes and gives
  files two to three times faster than before, and a copy
  onto a camera (or a phone in its photos mode) works: it is written in place.
- **A server's folder**: its thumbnails show where it is on your local network,
  and for small files elsewhere once a copy from it proved it fast (its menu
  chooses otherwise). A server that stops answering says so above its files,
  with Go Back and Disconnect, and holds nothing else up; Eject lets go of it
  even then. `Delete` there deletes for good, and asks first: nothing of a
  server is carried to this machine's Trash.
- **Copies to and from a server** go in batches through rsync, sftp or gio
  where those are faster; a large file comes down in several parts at once; a
  copy within one server is made on the server (through rclone's own copy too,
  where its storage copies there); many files are deleted there in one go.
  Copies to and from KDE's remotes go several at once through KIO's own tool,
  three to fourteen times faster than through its folders. Undo of a copy works
  where a server keeps no trash: what was made is removed, while it is
  unchanged. A copy a server refuses as it is finished is said to have failed,
  and a move keeps its original.
- **Actions at once**: a rename, a new folder or a tag no longer waits behind a
  long copy it shares nothing with, and copies between different disks or
  servers run together (four actions at most); two long ones on one disk still
  take turns, which ends sooner than sharing it. Moves to the trash, and tag
  changes in different folders, run together too. A folder made in the
  folder a long copy goes into is made at once: an action waits only for one
  making the same names. Undo takes back the last
  thing you asked for, and waits for it if it still runs; a toast's Undo takes
  back the action it reports, even after an unrelated move to the trash or tag
  change.
- **Retry**: an action an error stopped (a server gone, a disk full, a drive
  pulled out) is retried from where it stopped, from its message or
  `skwir cmd retry`. A large file goes on from what got across once its last
  part is checked; a folder keeps the files it had finished, and the file it
  was sending goes on too (by rsync, sftp or Skwir's own copy; `gio` and KIO's
  copies start it again). Undo takes the whole action back. An action a server
  stopped goes on by itself once the server answers again: its message says it
  waits, and its bar says it goes on.
- **How fast, how long** (ADR-113): an action's bar says how much of how much,
  and under it how fast it goes and how long it has left (`23.4 MB/s · about 3
  min left`), measured from its first byte over the last few seconds, its
  total known from its start. Onto a mount that sends what is copied after
  (rclone's caches) it says "then sent to the server", then the sending's own
  speed and time left. A long action's answer says how much it moved in how
  long ("30.0 MB in 17 s"), and `skwir cmd running` says what runs. Cancel
  stops a copy within a second or two, in the middle of a large file from a
  slow server too; a server's bytes show as they arrive, and a batch counts
  its files as each comes whole.
- **Activity** (ADR-114): what runs is a strip at the end of the last pane's
  footer, before Undo, in as many words as there is room for ("Copy 3 items
  to Backup · 42 % · about 3 min left"), with Pause and Cancel for one action,
  several summed, with Pause all and Cancel all. A click or `Ctrl+Shift+J`
  opens Activity above it: each action's card, what waits its turn (each with
  Cancel, or Cancel waiting), Cancel all over the whole queue, and
  Earlier, this session's answers the Undo history does not hold (what failed,
  with Retry, and messages). Pinned, it stands above the footer while something
  runs, taking room rather than covering the files, three cards high at most,
  Earlier folded to a line.
  An action an error stopped stays in the strip, in red, until it is retried,
  seen or dismissed. Toasts say one answer at a time, at the last pane's lower
  right.
- **The desktop is told** (ADR-114): an action that ran 5 s or more and ends,
  stops or waits for its server while you are in another window is a
  notification, taken back once you come back; a click brings the window
  forward with Activity open. Plasma's task manager, Windows' taskbar and the
  Dock show the progress, and the computer stays awake while something runs
  and is not paused (a closed lid still sleeps). Settings › General › Actions
  turns the notifications, or keeping awake, off.
- **Without the window** (ADR-115): closing the window stops nothing; Skwir
  finishes what runs, then ends by itself. Meanwhile an icon in the tray, or a
  notification that stays where there is no tray, shows how far it went, with
  Open, Pause all and Stop all and quit; every end is told, and a question
  waits there for you. Starting Skwir again opens its window on what runs.
  Quit asks while something runs: Finish in the background, Stop and quit, or
  Keep the window. Logging out or shutting down is held off, naming the
  action, where the desktop lets a program ask (Plasma 6.8 lets none).
- **Encrypted drives**: the passphrase question offers to remember it in your
  keyring, as for a server's password; the drive then opens without asking,
  until its passphrase changes. Forget Passphrase is in its menu. One Nautilus
  remembered opens it too. A wrong passphrase is asked again at once. On a Mac,
  an encrypted APFS drive that is plugged in and locked is listed, and unlocks
  from the sidebar; on Windows, a drive BitLocker locked opens Windows' own
  unlock dialog (macOS and Windows untried).
- **The address field** offers what the text can do, from every source: a
  path's names, the places you go to (Jump's, now in the field: `Ctrl+J`),
  tags, other tabs, where the pane was, saved and recent searches
  (`Shift+Delete` forgets one), commands with their keys. What it understood
  is tinted as you type, and what it cannot read is underlined. A scope stands
  before the text: the folder shown, or another chosen with a click,
  `Alt+Down` or `@` (the folder above, home, the whole disk, a sidebar folder,
  a tag, Recent). Its list stays within the window, scrolling, and `tag:` or
  `#` offers every tag you have, the folder's first, as quickly where each
  file carries dozens.
- **Filters that stay** (ADR-107): what of a filter or a search the files
  hold (a kind, an extension, a tag, a date, a size, a rating) is kept wherever
  you go, a folder below or above, a search, the Trash, a tag, a tab or a split
  opened from the pane, until you take its pill off, Escape shows everything or
  Quick filters change it; the words that find names stay with the folder they
  were typed in. Its pills say they stay, the footer counts what is shown ("12
  of 340 items", "Reading 1,200 files…" while sizes and dates come), and a
  folder it hides everything in says "Hidden by filters", with Show everything.
  **Quick filters** (once Narrow by) show over any place when asked and say why
  they offer nothing; over a search with a tag, or a tag's place, by themselves.
- **Places as you left them** (ADR-109): Back and Forward show each place with
  the filters it had when you left it, a search with its own terms. `Ctrl+D`
  and the bookmark button keep what is shown: a folder as a bookmark, a search
  as a saved search, and a folder, a tag or the Trash shown filtered under
  **Saved** (the Searches section, renamed) with its filter, named after it
  ("Pictures · kind:image"); the button is filled only for it as filtered so. A
  saved one opens as it was kept, a bookmark with the filters you have on. A
  closed tab opened again keeps its filters, as do the last window's tabs when
  Skwir starts. A server's folder is kept by its address, so it connects again;
  with the query plugin off, `Ctrl+D` bookmarks a filtered folder alone and
  says so.
- **A tag's place** is searched and filtered at its own depths (ADR-108): the
  switch reads "This tag | With sub-tags", All Tags' "These tags | Every tagged
  file", the words typed filtering what each lists.
- **Filter and search, one field**: `Ctrl+Shift+F` looks in the folder alone
  and `Ctrl+F` in its subfolders too, the switch at the top of the list going
  from one to the other with the words kept. The files show what the words keep
  as you type: the folder filtered at once, or the search after a short pause.
  A folder's filter is drawn as a search's pills, right after its trail, and a
  search keeps its folder's trail. `dunes jpg` finds `dunes.jpg`; `#print` is
  `tag:print`, and `#` alone offers the tags. A Search button ends the field
  ("Search this folder and its subfolders", "Edit this search"), on a folder,
  a tag or Recent; All Tags, the Trash and the shelf are no place to search in.
  Taking a search's last pill away shows its place whole.
- **Menus**: a submenu opens beside its row, as elsewhere on the desktop; an
  item's state is a check or a choice, never words in its title; a setting
  with a few values is one row of buttons, swatches or stars. View and More are
  rebuilt that way, and popups that are menus look like the context menu. The
  file menu is grouped by what is done to the file, related actions in a
  submenu named by what they do (Compress, Open With, Tags), Edit Tags… first
  among the changes. The context menu stays within the window, and no tooltip
  shows over it.
- **Keys**: F1 lists the keys that work where you are by topic, nearest first,
  in as many columns as fit, an action with several keys on one row, with a
  scrollbar. F1 and Settings › Keyboard find a shortcut by words of what it
  does (`rename`) or by its keys (`ctrl t`). `Ctrl+Shift+Space` works on
  layouts where Shift and Space type another space (French Ergo-L, bépo), and
  `Enter` and `Space` press a dialog's focused button.
- **Tags** are one strip in every view: each tag a chip with its name, giving
  way to dots and then "+N" as room shrinks; named on the grid's tiles where
  they are large enough, and as captions under the names where chosen. Pinned
  tags come first, a tag named after its color is a dot, and a place leaves out
  the tag it says of all it lists. A tag has its menu wherever a file shows it,
  the columns view and the preview's header show tags, a screen reader hears
  them, pointing at a tag in the sidebar rings its files, and each pinned tag
  is a command to bind to a key. The sidebar, menus and the trail draw a tag
  as the same chip, and Properties' folded Notes heading too. The sidebar no
  longer suggests a tag found only in hidden folders or on a server mounted
  under your home, and a tag refused beside a Mac's `._` file Skwir won't
  rewrite says so.
- **Tabs** are pills, the tab shown a card, the × on it and on the one under
  the pointer. A split tab is named by both its panes, the one without the keys
  dimmer, and its icon draws its layout. General › Tabs lists them in the
  sidebar instead.
- **Your desktop's colors**: on Plasma, Skwir wears your color scheme;
  elsewhere the colors of the GTK theme your desktop names (adw-gtk3, Materia
  and most others), each with your accent, and follows them as you change them.
  Appearance › Desktop colors turns it off. Text in the accent now reads at a
  text's contrast (the address's scope, a selected folder), and the sidebar
  stands apart from the files.
- **Timeline**: the period pressed is the one shown, and each place opens on
  the finest that shows all its dates. Day or week can still be picked over
  years: part of the bars shows, and the wheel or the new arrows move along.
  Bars are labelled with their months and years (or days) where there is room,
  and say their count above them when they are wide enough. Clicking a bar in
  the list a bar opened narrows it further (a year, then a day) instead of
  failing. A file dated far from all the others no longer squeezes the rest
  into a few bars: it is counted aside.
- **Timeline, more to it**: bars of **size** as well as of files; a menu for
  which time they count, modified, created, last opened, or when a picture or
  a video was **taken** (its camera's clock, so photos copied later still fall
  when they were shot); drag across bars to list them all; the files selected
  marked at the foot of their bars, today's bar underlined. The strip takes the
  keyboard (`F6`: arrows, `Shift`, `Enter`), and a screen reader hears each
  bar.
- **Search** by when a picture was taken: `taken:2023-04`,
  `taken:2023-04-15..2023-04-17`, `taken>=last-year`, with a Taken filter;
  Created and Accessed filters too.
- **A search of the whole disk** that plocate answers says how old its answer
  is ("as of Yesterday 03:00", plocate's database at its last update): a file
  made or renamed since is not in it. Agents and scripts are told too
  (`entries` answers `as_of`).
- **View buttons**: choose which views have a button beside the address.
  Right-click the buttons (or press Menu on one, or View › Buttons…) and check
  the views you switch to, the tree, the board, Usage or the map among them;
  uncheck those you never use. The view shown keeps its button. Default buttons
  brings back list, grid and columns.
- **Columns view**: a click on a file in a column to the left goes up to that
  folder with the file selected, as in Finder, so it is previewed; it did
  nothing.
- **Typing a name** in the files goes forward, as in Dolphin: a new name, and
  one letter typed again and again, look past the file the cursor is on, so
  each press reaches the next name, round the end after the last; a name typed
  on stays on its file while its name still begins so. Names are matched as
  the order sorts them, case and accents aside ("ecole" reaches "École"), Space
  goes on with a name where one goes on so (else it peeks), the file reached is
  brought to the middle of the view, and a pill at the foot of the pane shows
  what is typed, "No match" once the folder is listed. A key stepping past the
  list's bottom edge moves it one row, not a page.
- **Usage's map** is drawn in soft tiles: rounded blocks apart from each other,
  open folders as pale trays under a header, in tints of one lightness that
  tell neighbours apart, the chosen block ringed in the accent. A block keeps
  its tint as files come and go, and where the desktop asks for more contrast
  its labels read at 7:1.
- **Zoom**: `Ctrl` and the wheel zoom the pane under the pointer, and the
  cursor stays in sight through a zoom.
- **What you put in a folder is selected**, as in other file managers, and
  scrolled to: a new folder or file (or the folder of that name that was there
  already), what you paste or drop, a copy of a file beside itself, an archive
  you make or extract. Copied to the other side of the split (Shift+F5), it is
  selected there, as what you restore from the Trash is where the other side
  shows its folder. A selection you make while it is being done is kept.
- **Properties** show when anything about a file last changed (Changed: a new
  name, permissions or tags move it, Modified only its contents), and each time
  says which it is in a tooltip. A folded group says more where its heading has
  room: "Modified 2026-10-25 14:02", "Owned by…", "Downloaded from…", rather
  than the bare value.
- **Deleting permanently**: a file's sidecars (XMP, a Mac's `._` files,
  TagSpaces' notes) show as a small "+ metadata" mark after its name, and where
  they are when you point at it. A long name keeps the room: a sidecar's name
  no longer cuts it to "…", and it is cut in its middle, keeping its extension,
  as in the file views. A plan's review lists every name found taken, scrolled,
  no longer cut at 200, and a long plan shows, and can be cancelled, while it
  is checked.
- **Contents** highlight the part you are in (a PDF's section, a book's
  chapter, a heading) and follow you as you read. They no longer close when a
  book moves to its next chapter, and the new pin at their top keeps them open
  beside the text, which narrows to make room; the pin is remembered. A book's
  sections are indented under their chapters, and its parts are in its contents
  with their chapters under them; a PDF's outline nests as deep as it goes
  (with PDFium, all below its second level stood at the second); a file's
  headings are indented by the headings they fall under, never two steps for a
  level skipped. A book's contents no longer list the chapter's own headings
  again above its chapters: those its contents leave out stand under the
  chapter you are reading.
- **Books**: FB2 (and FB2 in a zip) and Mobipocket books (MOBI 6, KF8/AZW3, and
  PalmDOC) open in the books plugin, once EPUB's, with their covers, contents
  and pictures; a book protected by DRM, or in Amazon's KFX, says so. Settings ›
  Reading's book engine is one choice: Automatic reads them with Skwir's own
  engine, MuPDF chosen reads those it reads well.
- **Text read a screen at a time**: with Continuous scrolling off (its button
  after Full width, or Settings › Reading), Markdown and HTML in reading mode,
  word processors' documents, reflowed books and e-mail turn a screen at a
  time, never cutting a line; a notch of the wheel, Down, Page Down or Right
  turn one on, Up, Page Up or Left back. It is a choice of its own beside the
  documents' continuous scrolling.
- **A server's previews** read each file once: a small text on a cloud remote
  opened with up to thirteen downloads, now one, and the file shown before is
  kept a minute for coming back to it. rclone's mounts keep what they read
  (`full` cache), and a copy onto one ends only once the server has it; a file
  another program left to send says so on its place ("Sending 1 file to the
  server…").
- **Previews**: a file of several sections (a workbook's sheets, a book's
  chapters, a font's character sheets) keeps both arrows and its tools
  (Contents, the text size, Full preview) as you go from one to the next. Read
  a page at a time, a notch of the wheel turns one page, from a page that fits
  the panel too; read continuously, it moves the pages 120 px, as browsers do,
  where it moved 60, a touchpad as before. A table's columns (a CSV, a
  spreadsheet, a database) are sized by dragging the edge of their header, a
  double click fitting one to its content again. Find says that nothing matches in
  its own popup, under what you typed, rather than at the bottom of the
  window; so does the hex view's
  "Match at 0x…". A protected EPUB says so rather than show its encrypted
  chapters, and a film made to be stretched (anamorphic) shows its poster in
  its own shape. Mermaid's architecture diagrams are drawn, and a STEP or IGES
  model whose curved faces close on themselves without a seam (a cylinder, a
  dome, a torus) is drawn whole, most parts faster and with fewer triangles.
  Spreadsheets and SQLite databases are recognised by their type, not their
  name: a database named `.sqlite` or `.db3` shows when it holds SQLite, and a
  file of such a name holding something else is no longer opened as one. A
  document whose first page is slow to draw (a scanned cover) shows it at once,
  blurred, then sharp, and its first page is drawn at the size the panel needs
  rather than a fixed large one. The wheel past the end of a font, or of any
  file, opened from an archive turns that file's view, no longer closing it.
- **Printing** (ADR-111): Print… (`Ctrl+P`, the file's menu, the preview's
  More menu) prints a file as its preview shows it: a PDF as it is, an office
  document as its pages, a text or source file numbered and colored, a table
  with its header on every page, a Markdown document or a book as it reads, a
  picture fitted to the page. Skwir's dialog asks first: to a printer or a PDF
  beside the file; all pages, the page shown, what is selected or pages typed
  (`1-3, 7, 10-`); as shown, or a booklet of two, four or eight pages a side,
  each drawn with the pages where they land, its folds marked in the margins
  and how to fold said once it is made; for a PDF, its paper. Your system's
  dialog then chooses the printer, the paper, the copies and the sides.
  Several files selected print as one job, or make one PDF or one each; with
  pictures among them, a contact sheet prints them several to a page; with
  nothing selected, Print… prints the folder's listing as a table. A print
  shows its progress, with Cancel, while its PDF is made, and a PDF saved can
  be made smaller (Smaller file). Scripts save PDFs with or without the window
  open (`skwir cmd --apply print.save_pdf`).
- **Smaller copies** (ADR-112): Reduce Size… (Compress in the menu of JPEG
  and PNG pictures and PDFs, the preview's More menu) makes a smaller copy
  beside each file, `scan (reduced).pdf`, the file itself untouched (Undo puts
  the copy in the trash): Lossless, Print, Screen or Small, in gray if you
  like, without a photo's location and camera details (its date stays), or at
  most a size. A PDF keeps its text, links, forms and outline: only its images
  change (at most 300, 150 or 96 dots per inch as its pages draw them, below
  Lossless), a scan's black and white written without loss (JBIG2), and a
  page that would look different keeps its own. A copy that would not be
  smaller is not made, and a PDF protected by a password or signed is left as
  it is; Skwir says so. It shows its progress with Pause and Cancel, and is
  made by Skwir's own engine, the same on every system; `shrink.reduce` makes
  the plan for scripts and agents.
- **Code colored by grammars** (ADR-110): code is colored with bat's grammars,
  those you added to bat or Sublime Text, or a tree-sitter grammar: one in
  Skwir's grammars folder (`~/.local/share/skwir/grammars`), or one an editor
  or your system installed (Zed's extensions, Helix, Neovim, Emacs, the
  tree-sitter CLI, `/usr/lib/tree_sitter`). Settings › Reading › Grammars lists
  the languages with the files each colors and what colors it: Automatic (bat
  first, unless you choose otherwise), bat, the tree-sitter grammar of each
  place one was found, or Plain text; a language bat does not know, such as
  Svelte, is colored by its tree-sitter grammar. Both wear one theme. A
  tree-sitter grammar reads the file whole, so a string open across a jump is
  colored right; the code view folds where it says, and Contents lists the
  file's definitions, each leading to its line. Code blocks in documents are
  colored the same way. Grammars are read by a helper of their own, sandboxed,
  let go of a minute after its last answer.
- **Settings' lists** (map tile servers, rclone's remotes, the languages and
  their grammars) are drawn as lists inside their card, saying so when empty,
  a long one with a filter and its rows folded past eight.
- **Faster with many files**: selecting all of 100,000 files and acting on
  them, a plan's checks, the tags index, a tag's places, a listing's renames
  and a filter's tests stay in proportion to what changed: finding a whole
  selection's files took 100 s there, now 43 ms. A text field's drag selects
  past its ends, scrolling; the address field's rows hold still as you type,
  and `Enter` or `Tab` waits for the folder typed.
- **Fixed from 0.2**: a document read in continuous scrolling had a scrollbar
  that ended at the last page visited; it measures every page. A long name in
  the grid wraps on up to three lines again. Going from one PDF to another in
  an archive no longer redraws the first a page at a time while the next one
  opens, nor does turning to a PDF's hex view. Files copied (not cut) and
  pasted in the Trash are refused, rather than the files themselves being
  trashed; the same goes for Shift+F5 to a pane showing the Trash. A drag onto
  the Trash still trashes, whatever keys are held. Undoing a move to the trash on
  another drive whose original stayed (it changed during the copy, or could
  not be removed) no longer fails with "is there again": the trash's copy is
  taken back when nothing would be lost. A name whose accents are stored apart
  from their letters (as macOS writes them) sorts beside the same name written
  whole, and typing finds it either way.
- **Scripts and agents**: a file selected, a folder opened or a sort changed by
  `skwir cmd` or an agent shows in the window at once, not at the next move of
  the mouse. An agent's changes are always reviewed and its private folders
  withheld, whatever its client says, scripts reaching the window by a way of
  their own; no server is reached for an agent unasked.
- **Player**: the rates are said over MPRIS, and a rate set there is taken.
  The media keys, the desktop's style and plugged-in phones keep being
  followed after the session's bus restarts.
- **About** and `skwir --version` say the commit a build between releases was
  made from (`0.2.0+8ef7a93f6d38`); a release says its version alone.
- **Safer**: a copy skips a file as already there only once it proved both the
  same; a private folder stays private through a link to it; programs run in
  the sandbox get only the environment they need; the archive helper never
  reads the files an archive's mtree names; a page's resource that climbs out
  of its folder by name is refused; a path copied for PowerShell or a shell is
  quoted so that nothing in its name runs (typographic quotes, control
  characters).
- **Builds to try on Windows and macOS**: Windows' as a zip and a per-user
  installer, macOS's as `skwir.app` for Apple silicon in a disk image or a zip,
  for macOS 12 or later. Both open, extract and make archives (libarchive
  linked in) and play audio and video (GStreamer's own build carried). They are
  made on Linux, Windows' tried under Wine, macOS's looked over: neither has
  ever run on its system.
- **Under the hood**: gpui from Zed's main of 2026-10-27, built with Rust
  1.99.1; PDFium chromium/8125 in the packages; every other dependency at the
  newest release the others allow. tokio, rustls-webpki, Wasmtime and
  pulldown-cmark were updated for security advisories (RUSTSEC-2026-0422,
  0423, 0424 and 0433, a Markdown file of nested wikilinks that could hold a
  worker); plugins from outside now run on Wasmtime 48.0.8, a long-term
  release supported until 2028 and the one tree-sitter's grammars run on
  (ADR-110), and each is compiled once more, on its first start after the
  update. Two helpers are new in the `skwir` package:
  `skwir-tree-sitter-worker` reads grammars, `skwir-print-worker` makes PDFs
  to print and smaller copies.
  The 3D model helper is built with ogeom 0.14, under the LGPL 2.1, its source
  published beside every build (ADR-042, amended). The packages suggest the
  tools remote folders use (sshfs, rclone, GVfs's backends, kio-fuse, rsync,
  FUSE, Avahi, wsdd). The AppImage, the tarball and the macOS build carry
  their own SQLite, as Windows' does: the newest rusqlite needs one newer than
  older systems have (ADR-022, amended). Distributions' packages still use the
  system's.

## 0.2.0 (2026-10-20)

Skwir 0.2.0 turns 3D models in the preview, opens DjVu books, takes the
desktop's accent color and fonts, and can be followed with a screen reader. It
now draws with gpui from Zed's main branch, on wgpu.

[Installation instructions](README.md#installing)

- **3D models** turn in the preview, drawn by the GPU: drag to turn them, Shift
  or the middle button to move them, the wheel to zoom. STEP, IGES and the
  meshes Rhino files store join STL, OBJ, PLY, glTF and 3MF, each in its own
  colors. Perspective and smooth shading are settings, and the 3D button shows
  the model's picture instead, remembered for its type.
- **DjVu** books and scans open in the reader, with search, text selection,
  links and contents, through DjVuLibre where it is installed
  (`skwir-djvulibre`), else the built-in djvu-rs reader.
- **The desktop's look**: Skwir wears the accent color and the higher contrast
  your desktop asks for, and writes in its interface, document and monospace
  fonts, following them as they change. Every color is now kept at a readable
  contrast.
- **Fonts**: the interface, reading and code fonts can each be any installed
  family, chosen from lists that narrow as you type and show each font in
  itself.
- **Screen readers** (AT-SPI, such as Orca) follow the file views, the sidebar,
  the path, fields, dialogs, menus, notifications, the previews (a document's
  page, tables, archives, maps, bytes) and the terminal. F6 goes round the
  sidebar, the files and the preview.
- **Fullscreen** for pictures, documents and text, not only films (`F`, or a
  double click), with a slideshow (`Space`) and the arrows walking the folder's
  pictures. The screen stays awake while a slideshow or a film plays.
- **Previews**:
  - Ctrl and the wheel zoom every preview around the pointer, the arrows scroll
    and turn pages, and what is wider than the panel scrolls sideways, with a
    bar.
  - Find marks every match and goes from one to the next.
  - Full preview shows a file past the limits that keep previews quick.
  - Source view is remembered for each type, and a file that fails to render
    shows its text.
  - The next picture is decoded ahead, in the panel, in Peek and on the whole
    screen. Films show their first picture sooner and sharper.
  - Code previews use far less memory, freed a minute after code was last
    shown. PowerShell, Sass, LiveScript, Salt, ARM assembly and Babel's
    JavaScript are colored too.
  - In books converted from a word processor, a note marked by a plain `[1]`
    opens under it.
- **Links in what you read**: paths written in text, code and Markdown are
  links under Ctrl, looked up on this machine only; a link to a heading or a
  line (`#setup`, `#L12`) lands there; Obsidian's `[[links]]` work; links
  inside an archive lead to its own files; Back returns to the document.
- **Address bar** completion: folder and file names as you type, ranked by
  where you go (zoxide); Tab completes, and `~/d/pr/` finds
  `~/Documents/projects/`, as in fish.
- **Clipboard**: files copied or cut in Skwir paste in other file managers
  (GNOME Files, Dolphin, Thunar and others), and theirs paste in Skwir. Copy
  Path (`Ctrl+Shift+C`, `Ctrl+Alt+C`) copies plain paths.
- **Terminal**: `Ctrl+Shift+C` and `Ctrl+Shift+V` copy and paste; a menu with
  Select all and Clear history; files dropped on it, or the selection with
  `Ctrl+Shift+Enter`, are typed at the prompt, quoted.
- **Browsing**:
  - The columns view shows the folder under the cursor as you move, as Finder
    and yazi do, and scrolls sideways when the pane is narrow.
  - Up selects the folder you came from, Escape leaves a search, and after a
    deletion the next file takes the cursor.
  - Several files dragged fan out behind the one taken, as thumbnails or icons
    (Appearance › Dragged files has other layouts).
  - Extract Here gives an archive's single folder or file as it is, whatever its
    name.
  - A key held down repeats only what moves; `Space` held shows Peek until it is
    released. Typing hides the pointer until the mouse moves.
- **Reviewing changes**: deleting permanently lists what goes, with sizes and
  counts; a proposal's review lists every step, scrolled, from the folder they
  share; items of the Trash are named as they came.
- **Settings** are arranged by subject, each page showing the few that matter
  first. Changed by you lists everything that differs from the defaults.
- **Tags in names** (TagSpaces, filetags) can follow tag edits: Settings › Tags
  and notes, Tags in names, Write: Update existing.
- **Properties**: a folded group says its gist (size, dimensions, tags…).
- **Arch**: `skwir-bin` installs the release's own build without compiling;
  `skwir-git` builds the latest commit.
- **Under the hood**: wgpu draws over Vulkan, or OpenGL where no Vulkan driver
  can draw to the window. rustls, Wasmtime and zip were updated for security
  advisories.

Changed from 0.1, which you may notice:

- Skwir takes the desktop's accent color and fonts. Turn Appearance › Desktop
  colors off to keep its own.
- `Ctrl+Shift+C` copies paths as plain text, no longer quoted for a shell: that
  is "Copy paths for a shell" in the palette.
- Escape with nothing selected no longer forgets files cut or copied.
- The wheel scrolls along its own axis only: Shift and the wheel scroll
  sideways.
- The commands `ui.media_fullscreen` and `ui.media_controls` are now
  `ui.preview_fullscreen` and `ui.fullscreen_controls`: a shortcut or a script
  naming the old ones needs the new names.
- Settings moved to pages by subject; their keys and the settings file are
  unchanged.

Known limits: Linux only, as in 0.1 ([how to help](docs/HELP-WANTED.md) with
macOS and Windows). Screen reader support is new and was checked through
AT-SPI, not yet in daily use; a tree's levels are not read out yet. Undo history
is cleared when Skwir exits.

## 0.1.0 (2026-10-13)

Skwir 0.1.0 is the first release of an experimental file manager for Linux.
Folders stream into view, searches can be saved as places, and bulk changes are
reviewed before they run. It supports Wayland and X11 and requires Vulkan.

[Installation instructions](README.md#installing)

- **Browsing**: list, grid, columns, tree and board views; two panes and tabs; a
  sidebar you arrange, with drives mounted and unlocked from it; recent folders;
  a shelf for gathering files; the Trash, with files restored to their original
  location or wherever you drop them.
- **Searching** (`Ctrl+F`): names, types, sizes, dates in your local time zone,
  tags, ratings, contents and geographic coordinates. Search terms appear as
  editable pills. Save searches in the sidebar and filter their results by
  metadata.
- **Tags, ratings and comments** kept on the files, using formats shared with
  Dolphin, darktable, Lightroom, Finder and TagSpaces. Notes from different
  stores are merged, tags can be browsed as places, and copies preserve them.
- **Changes as plans**: copies, moves, renames and edits to tags are undoable.
  Bulk renames, editing a folder as text, and changes proposed by agents or
  plugins are reviewed before they run. Irreversible operations ask for
  confirmation.
- **Copies and moves** with progress, pause and cancellation. Space is checked
  before starting, and copies to USB drives report progress at the drive's pace.
  When destination names are taken, choose once: keep both, replace into the
  Trash, replace if newer, or skip. Folders merge, and hard links are preserved.
- **Archives and drag and drop**: choose to move, copy, link or extract. Create
  ZIP, 7z and tar archives from a selection, including encrypted ZIPs.
  Extraction asks for passwords and handles destination conflicts.
- **Properties** (`Alt+Enter`): folder contents counted on demand, space used on
  disk, editable permissions, application associations, and SHA-256, MD5 and
  BLAKE3 checksums you can compare with a copied value.
- **Previews**: text and code, Markdown, tables, PDFs, office documents, books,
  comics, e-mail, pictures, audio and video, fonts, 3D models, circuit boards,
  maps, archives and raw bytes. The player keeps playing while you browse. Some
  previews require optional packages or external tools.
- **Other ways to explore**: disk usage by size, file count, age or type; a
  timeline; a map; and an integrated terminal that follows the folder.
- **Keys and settings**: editable shortcuts with conflict checks, an optional
  Vim scheme based on yazi, and settings shared across running instances and
  reloaded when their file changes.
- **Agents and scripts**, off by default: `skwir cmd` and `skwir mcp`, with
  permissions and review for agent actions. Folders marked private are withheld
  from agents and external plugins.
- **External plugins** as WebAssembly modules or isolated programs. Their
  protocol is experimental and may change.
- **Packages** for Debian 13, Ubuntu 24.04, Fedora 44 and Arch Linux; an
  AppImage and tarball for x86-64 Linux with glibc 2.35 or later; and a Nix
  flake with a Home Manager module.

Known limits: Linux only for this release. The macOS and Windows code compiles,
and Windows tests run under Wine, but neither port has been tested on its native
system ([how to help](docs/HELP-WANTED.md)). Screen readers are not supported
yet. Undo history is cleared when Skwir exits.
