# Helping Skwir reach macOS and Windows

Skwir is released for Linux only. Its code for macOS and Windows
compiles (`just check-cross`), each release offers builds to try on both,
and the Windows build's tests pass under Wine, but none of it has run on
a real Mac or Windows machine: nobody working on Skwir has one. If you
do, you can help.

Below are the steps each release needs, best done in order. Details are in
[`docs/PORTING.md`](PORTING.md) ("PORTING"); ADR-035 explains the split.

- **try**: no programming. Run Skwir and report what happened.
- **code**: needs someone who writes Rust on that system.

## Before you start

**Build.** Install Rust with [rustup](https://rustup.rs); in the repository
it uses the version `rust-toolchain.toml` pins (Skwir builds with 1.97 or
later). On a Mac, install Xcode's command line tools
(`xcode-select --install`); on Windows, the MSVC build tools. Then:

```
cargo build --release -p skwir
target/release/skwir
```

The helpers that link native libraries (Poppler, MuPDF, GStreamer,
libarchive) are not needed to start.

**Test.**

```
cargo install cargo-nextest
cargo nextest run -p skwir-core -p skwir-platform
```

nextest first runs `tools/test/isolate-xdg.sh` (with `sh`: Git's on
Windows, as in CI). On Linux that keeps the tests away from your Trash,
settings and cache; on macOS and Windows it does not: skwir's folders and
the trash there are the system's. Tests that trash a fixture put it in
your Trash or Recycle Bin: on Windows they take theirs back out, on macOS
they stay there (folders named `t-…`, from `~/.cache/skwir-tests`), to
empty with the Trash. Run them in an account of your own if that matters.
A failing test is a finding: report which and what it printed.

**Report** in [the issue tracker](https://skwir.org/issues): open a new
issue with its "macOS or Windows" form, naming the step (for example
"macOS 3, Files"). Include:

- the system's version and the machine (processor, GPU);
- what you did, what you expected, what happened;
- the log: run with `RUST_LOG=skwir=debug` (PowerShell:
  `$env:RUST_LOG="skwir=debug"` first).

Rename anything personal in paths and screenshots before sharing: a folder
called `taxes 2026` can be `folder a`.

## macOS

A build to try is made on Linux for Apple silicon (ADR-075), offered
beside Windows' on each release's page: `skwir-<version>-macos-arm64.dmg`, a disk image to drag
`skwir.app` from to Applications, or the same in a zip,
`skwir-<version>-macos-arm64.zip`; for macOS 12 or later. It is signed ad hoc but not notarized, so macOS refuses
it at first: open it once from System Settings, Privacy & Security ("Open
Anyway"), or run `xattr -dr com.apple.quarantine skwir.app`. Every
build to 0.7.0 failed macOS's check of its signature in the GStreamer
framework it carries (`codesign --verify --deep --strict`), so macOS
could say the app is damaged, with no Open Anyway: the `xattr` command
was then the way to try it. The app now seals that framework once, and a Mac
has checked it: Homebrew's cask job installs the app on GitHub's macOS
runner and `codesign --verify --deep --strict` accepts it. So Homebrew
installs it too (`brew install skwir-org/tap/skwir`, after `brew trust
skwir-org/tap`), still quarantined: Open Anyway the first time. If macOS
says the app is damaged all the same, the `xattr` command still works,
and please tell us. It reads PDFs,
DjVu, 3D models and archives and plays audio and video; the Poppler and
MuPDF readers are not in it yet. It has never run anywhere: everything below is
new. Intel Macs have no build yet. It carries skwird, the index that
answers name searches (`skwir.app/Contents/MacOS/skwird`), which a
search starts on its own. Before moving the app to the Trash, or
`brew uninstall --cask skwir` where Homebrew installed it, run
`skwir.app/Contents/MacOS/skwird logon remove --if-mine`
(it takes back a LaunchAgent that copy's `skwird logon add` made, and
leaves one of a skwird installed on its own), then
`skwir.app/Contents/MacOS/skwird stop` (it stops that copy's engine), and,
if you ran `sudo skwird service add` from it, `sudo
skwir.app/Contents/MacOS/skwird service remove`; or macOS keeps trying to
start a program that is gone.

1. **It opens** (try). The window draws, a folder lists, the sidebar shows
   the home folder's places and the volumes under `/Volumes`, scrolling a
   large folder stays smooth, and idle CPU returns to about 0% (Activity
   Monitor). The window compiles its shaders as it starts: say how long it
   takes to appear (`first frame … after start` in the log, run
   `skwir.app/Contents/MacOS/skwir` from a terminal to see it). PORTING
   sections 1, 6.
2. **Tests** (try). The tests above pass natively. PORTING "Tests that run
   on Linux alone" lists what is skipped and why.
3. **Files** (try). Copy, move, rename, swap two names (rename each to the
   other's), move to Trash, and undo each; Finder's tags survive a copy.
   These use `renameatx_np`, `clonefile` and `trashItemAtURL`, which have
   never run (PORTING sections 3, 4, 5). Nothing may be lost: compare the
   files before and after. Properties names you as your files' owner,
   not a number (read from Directory Services).
4. **Types and pictures** (try). Files show the right kind and icon (UTType,
   `NSWorkspace`); thumbnails come from Quick Look (PORTING sections 7, 8).
   Report which files look wrong. Open With… lists the applications
   Finder's Open With lists, the default first, each with its icon; Always
   use for… changes the default Finder's Get Info shows, and Undo puts it
   back (PORTING section 7).
5. **Colors** (try). With Colors from on Automatic, the window wears the
   colors macOS draws its own windows in, light and dark: compare a
   folder with Finder's. Change the accent and turn Increase contrast on
   in System Settings, then come back to Skwir: it reads them again as it
   is activated. Never run on a Mac (ADR-071, PORTING section 6).
6. **Archives** (try). Open a ZIP, a 7z, a RAR and a tar.gz in the preview;
   extract one, and one downloaded, whose files should stay in quarantine
   (Gatekeeper asks before a program from it first runs); compress a
   folder in each format and open what is made in Archive Utility. Names
   with accents and other scripts should come through both ways. The
   helper carries its libarchive, built on Linux and never run (PORTING
   section 8).
7. **Audio and video** (try). Play films (MP4, MKV, an iPhone's HEVC),
   music (MP3, FLAC, AAC), change a film's audio track and subtitles, its
   speed, seek, and play it on the whole screen. Say whether the hardware
   decodes (Activity Monitor: the helper's CPU stays low on a 4K film) and
   how long the first file takes (GStreamer reads its plugins once). It
   plays through the GStreamer the bundle carries (ADR-076), never run on
   a Mac (PORTING section 8).
8. **Keys** (try). Cmd is the standard modifier; Ctrl where macOS keeps Cmd
   for itself (PORTING "10–15"). Report shortcuts that do the wrong thing.
   In a text field (the address, a rename), Option and the arrows or
   Backspace go by words, Cmd and the arrows to the ends, Cmd+Backspace
   deletes to the start, and Control-A, E, K act as in TextEdit's fields.
   A drag's copy modifier should be Option (not done).
9. **Isolation** (code). Converters (LibreOffice, Pandoc, ImageMagick) and
   plugins from outside run under `sandbox-exec` with Skwir's profile
   (`platform/src/sandbox.rs`, ADR-039). Find what the profile must let
   through for each to start; without it they are refused.
10. **What is not written** (code): ejecting a volume (DiskArbitration);
   Usage's reclaim marks (`~/.Trash`, `~/Library/Caches`); Finder's favorites as bookmarks; user folders
   named in your language; the menu bar; Option as the drag's copy key;
   the screen kept awake during a film; media keys (Now Playing).
   PORTING's Parity table lists each, with the rest that says nothing
   when missing ("Missing (silent)").
11. **The package** (code). `tools/package/macos.sh` makes `skwir.app` on
   Linux (ADR-075); try it on a fresh account, and moved to Applications.
   An Intel build and the helpers that link libraries (Poppler, MuPDF)
   are not done.
   Notarization needs an Apple developer identity: the project decides that
   with you.
12. **CI** (code). The `native` job in `.github/workflows/full.yml` builds,
   lints and tests on `macos-latest`. It does not block merging until it
   passes.

13. **The title bar** (try). Settings › Appearance › Title bar: Compact
   and In the top row make the title bar transparent and put the traffic
   lights in skwir's first row, in its middle, with room before the
   sidebar's button; System gives macOS's back, on the open window too.
   Dragging the row's empty parts moves the window, a double click does
   what System Settings say (zoom or minimize), but beside the tabs opens
   a tab. Say where the lights sit and whether anything overlaps them
   (ADR-138).

14. **Your language** (try). With French, Italian, Portuguese (Brazil's
   or Portugal's) or Simplified Chinese first in System Settings ›
   General › Language & Region (or chosen for Skwir alone there), the
   window speaks it, saying once that it is a draft;
   dates, times, numbers and the order of names are your region's (sorted
   by name, a Swedish region puts Ä after Z), the 12- or 24-hour switch
   followed. Hebrew or Arabic in a file's name, a text field and a
   Markdown document is drawn, wrapped and edited right, and a code
   file's line that starts with an Arabic comment keeps its `//` at the
   left. Compiled only (ADR-139, PORTING "10–15").
15. **Show in Finder** (try). With Skwir chosen as the file viewer (the
   guide's "macOS Show in Finder"), Show in Finder in another program
   opens the file's folder in Skwir with the file selected, a package
   (an `.app`) too, and a name with an accent in it or in its folder. The
   eleven cases are checked by `just macos-reveal-check` (or
   `python3 tools/package/macos-reveal-check.py --app skwir.app`),
   against an app `just macos-dev` builds from the tree or one you
   downloaded: it chooses its own copy of the app as the viewer for the
   run and puts your choice back, and stops only its own copies. GitHub's
   runners run it too; a Mac of yours says more (ADR-140, 7).
16. **Open With** (try). Right-click a file of a type not opened since
   Skwir started: the menu's Open becomes "Open With" its default
   application while it is open, and Open With › lists the others, as
   Launch Services answers. Other Application… lists them all; with
   Always use for checked, the one chosen becomes the default, and Undo
   sets the one before back (PORTING section 7).
17. **Recent** (try). The sidebar's Recent lists what Finder's Recents
   lists: the documents, pictures and media you opened in the last 30
   days, never a folder or an application; Jump ranks them by how lately
   you used each. It asks Spotlight (`kMDItemLastUsedDate`), so it lists
   nothing where Spotlight is off.
18. **Files on the clipboard** (try). Copy two files in Skwir (Cmd+C), one
   with an accent in its name, and paste them in Finder (Cmd+V): both are
   copied. Copy files in Finder and paste them in Skwir: they are copied
   there. Cut in Skwir and paste in Skwir: they move, and their rows stop
   being dimmed. Cut in Skwir, then copy text in another application and
   come back to Skwir: the rows are no longer dimmed. Paste Skwir's files
   in TextEdit set to plain text: their paths, one a line (and in rich
   text: say what comes). A Mac's pasteboard has no cut, so Finder copies
   what Skwir cut (Cmd+Option+V moves it).
19. **The Trash** (try, ADR-165). Open the Trash in Skwir's sidebar before
   giving Skwir Full Disk Access: it says Skwir needs it, and its button
   opens that page of System Settings. Give it, open Skwir again: the
   Trash lists what Finder's lists, from your home's, a USB stick's and
   iCloud Drive's (say whether iCloud Drive's shows). Move files to the
   trash from Skwir and from Finder, one with an accent in its name and
   two of one name: each shows the name it had, the folder it came from
   and when; Restore puts each back where it was, a Finder's too (say
   which do not). A file put there by another program shows no folder,
   and Restore says why. Lock a file in Finder (Get Info, Locked), trash
   it and Empty Trash in Skwir: the question says it is locked, and it
   goes. With an administrator's password, put a file and a folder of
   root's in the trash (`sudo touch ~/.Trash/root.txt`, `sudo mkdir
   ~/.Trash/root`), and lock a file of yours there as the system does
   (`sudo chflags schg ~/.Trash/mine.txt`): Empty Trash deletes root's
   file, and its question says 2 items stay, the folder and the locked
   file (say whether Finder then removes them). Say whether the Dock's
   trash shows empty after, and whether Finder's Put Back still works
   for what Skwir left. Then trash a file from Finder, Empty Trash in
   Skwir, and move a file of that name into the trash by hand in
   Terminal (`mv a.txt ~/.Trash/`): Skwir shows no folder for it, where
   Finder's Put Back would take the first file's (say whether it does,
   and whether the trash was open in Finder meanwhile: Finder writing
   its records again makes them speak of it).
   Drag an item Finder trashed out of the trash to another folder and
   trash it again from Finder: Skwir shows that folder. Before giving
   access: move a file to the trash from Skwir, then ask an agent to
   restore it by the path it had (`skwir cmd`, a plan naming its path
   alone): it says Skwir needs Full Disk Access, not that the file is
   not in the trash; once access is given, say whether the Trash shows
   the folder that file came from (Skwir marks what it trashes, which
   the system may have refused without access). Say whether starting
   Skwir, given access or not, ever asks about iCloud Drive's folder:
   Skwir looks for iCloud Drive's trash at each start, and a question
   each time would be wrong.

## Windows

A build to try is made on Linux (ADR-074) and offered on each release's
page (the first are on 0.2.0's, built from the changes since): a zip,
`skwir-<version>-windows-x86_64.zip`, to unpack anywhere and start
`skwir.exe` from, or an installer, `skwir-<version>-windows-x86_64.msi`,
which puts it in `%LocalAppData%\Programs\skwir` with a Start menu entry
and asks no administrator. Neither is signed: Windows warns first ("Windows
protected your PC": More info, then Run anyway). It reads PDFs, DjVu, 3D
models and archives and plays audio and video; the Poppler and MuPDF
readers are not in it yet. Wine started its programs and installed it, but cannot draw its
window: everything below is new. Both carry skwird, the index that
answers name searches (`skwird.exe` beside `skwir.exe`), which a search
starts on its own. Removing the installer's copy stops the engine it ran
and takes back the logon task it registered (`skwird logon add`), and
leaves those of a skwird installed on its own; updating it stops that
engine and keeps the task, but an update from a skwir whose skwird has
no `stop` stops nothing: where that engine still runs, Windows replaces
its files only at the next restart. The zip unpacks into a folder named
by its version: before deleting one, a newer one unpacked beside it
included, run its `skwird.exe logon remove --if-mine`, then
`skwird.exe stop`, and `skwird.exe logon add` from the newer folder to
keep the task; a zip whose skwird has no `stop` knows neither command
(run its `skwird.exe logon remove`, then end `skwirdw.exe` in Task
Manager). Do not register skwird's system service (`skwird service add`)
from either: they sit in your own folder, which a program of yours could
change under a service running as the system.

1. **It opens** (try). The window draws, a folder lists, the drives are in
   the sidebar, scrolling stays smooth, and idle CPU returns to about 0%
   (Task Manager). The window compiles its shaders as it starts: say how
   long it takes to appear (`first frame … after start` in the log), and
   whether a console opens behind it (it should not). PORTING sections 1, 6.
2. **Tests** (try). The tests pass natively, not only under Wine. Those that
   need what Wine lacks (the shell's Recycle Bin, alternate streams) run
   only here: PORTING sections 1, 3, 4.
3. **Files** (try). Copy (with progress and Cancel), move, rename, Recycle
   Bin, and undo each; a downloaded file keeps its mark of origin (an
   alternate stream). A swap is refused by design; a bulk rename parks a
   name instead (PORTING section 3).
4. **The terminal** (try). The terminal panel (ConPTY) starts, takes keys,
   and follows the folder shown (PORTING section 9).
5. **Colors** (try). With Colors from on Automatic, Skwir wears the
   accent chosen in Settings › Personalization › Colors, changed while it
   runs; a contrast theme (Settings › Accessibility › Contrast themes)
   replaces its colors with the theme's own. Wine answers its blue accent
   and no theme (ADR-071, PORTING section 6).
6. **Archives** (try). Open a ZIP, a 7z, a RAR and a tar.gz in the preview;
   extract one; compress a folder in each format and open what is made in
   Explorer or 7-Zip. Names with accents and other scripts should come
   through both ways, a tar made on Linux included (PORTING section 8).
7. **Audio and video** (try). Play films (MP4, MKV, H.264 and HEVC),
   music (MP3, FLAC, AAC), change a film's audio track and subtitles
   (turning them off while paused stalled under Wine), its speed, seek, and
   play it on the whole screen. Say whether the GPU decodes (Task
   Manager's "Video Decode" graph) and how long the first file takes
   (GStreamer reads its plugins once). It plays through the GStreamer the
   package carries (ADR-076) and played clips under Wine (PORTING
   section 8).
8. **Control channel security** (try). With Agents and scripts on
   (Settings › Plugins), `skwir cmd` reaches the window through the pipe
   `skwir-control-<SID>` (`whoami /user` says your SID). Another account
   on the machine cannot open it: in PowerShell there,
   `$p = [System.IO.Pipes.NamedPipeClientStream]::new('.', 'skwir-control-<SID>', 'InOut'); $p.Connect(2000)`
   fails with access denied. Nobody has tried two accounts
   (`plugins/control/src/channel.rs`, PORTING "10–15").
9. **Isolation** (code). Windows has none yet (ADR-039): converters that
   need it are refused, and plugins from outside that run as programs do
   not run. The plan is an AppContainer (`platform/src/sandbox.rs`).
10. **What is not written** (code): ejecting a drive; drives plugged in
   appearing in the sidebar at once (the panes follow `WM_DEVICECHANGE`);
   owners by SID; Quick Access as bookmarks; user folders named in your language; mapped
   drives and shares other programs connected; where a download came from
   (`Zone.Identifier`); paths copied for PowerShell (they are quoted for
   a POSIX shell); names edited in your editor (edit-as-buffer says it is
   not available yet: `$EDITOR` is read by a POSIX shell); Windows Search
   for hints; media keys (SMTC). PORTING's
   Parity table lists each, with the rest that says nothing when missing
   ("Missing (silent)").
11. **The package** (code). `tools/package/windows.sh` makes the zip and the
   installer on Linux (ADR-074); try the installer on a fresh account:
   installing, the Start menu entry, updating over an older one, removing.
   With skwird: remove or update the installed copy within a minute of a
   search, and after `skwird logon add` from it, and say whether Windows
   asks for a restart or leaves `skwird.exe` or `skwirdw.exe` in its
   folder (the installer stops this copy's engine first, and as it
   updates, the older copy's; one an older skwir's copy ran, skwird
   0.2.0, it cannot: ADR-074), whether the logon
   task is still there after an update and gone after a removal, and
   whether a window flashes as it is removed.
   The helpers that link libraries (Poppler, MuPDF) need those built for
   Windows. Signing needs a
   code-signing certificate: the project decides that with you.
12. **CI** (code). The `native` job runs on `windows-latest` too.

13. **The title bar** (try). Settings › Appearance › Title bar: Compact
   and In the top row hide Windows' title bar and draw its three buttons at
   the end of skwir's row; Maximize under the pointer shows Snap Layouts,
   Close turns red; dragging the row's empty parts moves and snaps the
   window, a double click maximizes it (beside the tabs, opens a tab
   instead), the right button opens its menu; System gives Windows' bar
   back, on the open window too, at the window's new size (ADR-138).

14. **Your language** (try). With Windows' display language French,
   Italian, Portuguese (Brazil's or Portugal's) or Simplified Chinese
   (Settings › Time & language › Language & region),
   the window speaks it, saying once that it is a draft; dates, times
   (Windows' short time, 12 or 24 hours), numbers and the order of names
   follow the region's formats. Hebrew or Arabic in a file's name, a text
   field and a Markdown document is drawn, wrapped and edited right
   (DirectWrite's right-to-left runs, never drawn yet), and a code file's
   line that starts with an Arabic comment keeps its `//` at the left. The
   installer stays in English (ADR-139, PORTING "10–15").
15. **Open With** (try). Right-click a file: Open becomes "Open With" its
   default application, and Open With › lists those Windows recommends
   for its type (the menu fills in as Windows answers, the first time a
   type is asked). Choose one: the file opens with it. Other
   Application… lists every application Windows registers for the type.
   With Always use for checked, Windows' own Open with dialog comes up for
   the file: choosing there with "Always use this app" makes the default,
   and Skwir then says what opens the type (PORTING section 7).
16. **Recent** (try). The sidebar's Recent lists what Explorer's Recent
   files lists: the files you opened, never a folder; nothing once "Show
   recently opened items" is off (Settings › Personalization › Start).
   It reads the shortcuts of your Recent folder, which the shell writes;
   under Wine only the reading was tried.
17. **Files on the clipboard** (try). Copy two files in Skwir (Ctrl+C),
   one with an accent in its name, and paste them in Explorer (Ctrl+V):
   both are copied. Cut them in Skwir and paste them in Explorer: they
   move (say whether Skwir's footer still counts them after). Copy or cut
   files in Explorer and paste them in Skwir: copied, or moved. Copy text
   in another application after a cut in Skwir: the rows are no longer
   dimmed. Paste Skwir's files in Notepad: their paths, one a line. Files
   copied from a phone or from inside a zip in Explorer are not read yet
   (Skwir says there is nothing to paste). Under Wine only gpui's own
   round trip was tried.

## When a system is ready

A release on a system needs:

- every step done, or stated as not needed;
- its tests passing in CI;
- a package that installs and runs on a fresh machine;
- `docs/PLAN.md` saying what is left there.

The model is the Linux release's checklist (`docs/PLAN.md`, "Release 0.1").
