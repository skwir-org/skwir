<p align="center">
  <img src="crates/ui/assets/org.skwir.skwir.svg" width="112" height="112" alt="">
</p>

<h1 align="center">skwir</h1>

<p align="center">
  A fast file manager that can be driven equally by humans and AI agents.
</p>

<p align="center">
  <a href="https://skwir.org"><b>Website</b></a> ·
  <a href="https://skwir.org/download"><b>Download</b></a> ·
  <a href="https://skwir.org/docs"><b>Documentation</b></a> ·
  <a href="CHANGELOG.md"><b>Release notes</b></a> ·
  <a href="CONTRIBUTING.md"><b>Contributing</b></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.png">
    <img src="docs/images/screenshot-light.png" width="100%"
         alt="Skwir showing a folder as a grid of pictures and documents, the tags of each as colored dots, and a Markdown file read in the preview panel beside it">
  </picture>
</p>

Skwir is written in Rust on gpui, Zed's GPU-accelerated toolkit. Its releases
are for Linux (Wayland or X11, with Vulkan). Each also offers builds to try on
Windows and macOS, made on Linux and never run on either system: see
[how to help](docs/HELP-WANTED.md).

## Features

- **Fast on any folder**: entries stream in as they are read, however many;
  list, grid, columns, tree and board views; two panes and tabs.
- **Servers, phones and cameras**: type an address (`sftp://`, `smb://`,
  `dav://`, `s3://`…) and Skwir mounts it with a tool you have (sshfs, GVfs,
  KIO, rclone), asking for a password in the window; servers nearby, phones and
  cameras are listed in the sidebar, and copies to and from them go in batches.
- **Searches are places**: names, kinds, sizes, dates, tags, ratings and
  contents in one query, kept in the sidebar if you like.
- **Tags, ratings and comments** kept on the files, where Dolphin, darktable,
  Lightroom, a Mac's Finder and TagSpaces read them.
- **Previews of almost anything**: code, Markdown, tables, PDFs, DjVu, office
  documents, books, pictures, audio and video, fonts, 3D models, maps,
  archives ([the list](docs/previews.md)).
- **Print and shrink**: print what a preview shows, booklets included, or make
  a PDF of it; make smaller copies of pictures and PDFs.
- **Every change undoable**: copies, moves and renames are plans with
  inverses; changes to many files are reviewed first; a name already taken is
  asked about once.
- **Copies you can trust**: pause and cancel, a USB drive's pace, room checked
  before starting, speed and time left in the footer, and going on when the
  window closes.
- **Games**: what Steam, Heroic, Lutris and other launchers installed, by
  their covers in one place, played from there (turn it on in Settings).
- **Views of data**: disk usage, a timeline of changes, a map of where
  pictures were taken.
- **Properties** of anything selected: what a folder holds, the room a file
  takes, who may use it in words (changed and undone like any change), the
  application it opens with, its checksums.
- **Keys, scripts and agents**: every action is a command, from the palette,
  `skwir cmd` or an MCP client, with private folders that never leave the
  machine.
- **Light**: no daemon or database of its own (the index of names a search
  asks is skwird's, installed apart, and one started for a search or a drive's
  index ends a minute after the last); the desktop's thumbnails, icons and
  bookmarks; everything beyond a small core is a plugin you can turn off.

## Installing

Each [release](https://github.com/skwir-org/skwir/releases) has packages for
x86-64 Linux, named alike on Debian, Ubuntu, Fedora and Arch. Install one of
three:

| Package         | Installs                                                                   |
| --------------- | -------------------------------------------------------------------------- |
| `skwir`         | Every feature that shows with nothing added: the packages below but the last three |
| `skwir-base`    | The program alone: places, views, copies, the Trash, searches, thumbnails, archives |
| `skwir-full`    | `skwir`, the last three below, and GStreamer's bad and ugly plugin sets     |

Each of the others adds a group of features, and any of them can be installed
beside `skwir-base` alone:

| Package             | Adds                                                  |
| ------------------- | ----------------------------------------------------- |
| `skwir-documents`   | PDFs through PDFium, DjVu, Mermaid diagrams, formulas |
| `skwir-media`       | Audio and video, through GStreamer                    |
| `skwir-maps-models` | 3D models, drawings and G-code                        |
| `skwir-remote`      | Servers by their address, and the phones KDE holds    |
| `skwir-tools`       | Git's state and histories beside the files            |
| `skwir-print`       | Printing, booklets and smaller copies                 |
| `skwir-heif`        | HEIC and AVIF pictures through libheif                |
| `skwir-tree-sitter` | Code colored by the grammars your editors installed   |
| `skwir-wasm`        | Plugins from outside that run as WebAssembly          |
| `skwir-poppler`     | PDFs through Poppler (GPL), beside PDFium             |
| `skwir-mupdf`       | PDFs and books laid out in pages through MuPDF (AGPL) |

Where a feature's package is missing, Skwir says which package brings it, and
Settings › Plugins says what each group lacks. `skwir-base` was called
`skwir-minimal` up to 0.9.1: an update puts it in that one's place by itself.

Some previews use programs you may already have, such as LibreOffice or
ffmpeg: [Previews](docs/previews.md) says which. Remote folders use sshfs and
GVfs, which `skwir-remote` installs, and the other tools you have (kio-fuse,
rclone): the [guide](docs/guide.md#servers-phones-and-cameras) says which opens
what.

Each release also offers builds to try: for Windows, a zip and a per-user
installer; for macOS 12 or later on Apple silicon, an app in a disk image or a
zip. They are made on Linux and have never run on Windows or a Mac:
[how to help](docs/HELP-WANTED.md) says what to try, and how to report it.

### Debian 13 and Ubuntu 24.04

Skwir's own apt repository keeps it updated with the rest of the system: the
[download page](https://skwir.org/download#repository) gives the command that
adds it, then `sudo apt install skwir` (or `skwir-base`, `skwir-full`). Or
download the `.deb` files for your system from the release: Debian's end in
`-1_amd64.deb`, Ubuntu's in `-1ubuntu24.04_amd64.deb`. A package needs the
others it names, which apt finds only in a repository, so install them
together, in the folder holding them:

```sh
sudo apt install ./skwir*_0.11.0-1_amd64.deb             # all of them; Ubuntu: ./skwir*_0.11.0-1ubuntu24.04_amd64.deb
sudo apt install ./skwir-base_0.11.0-1_amd64.deb         # the program alone
```

`skwir-djvulibre`, `skwir-mermaid`, `skwir-math` and `skwir-minimal` hold
nothing: a system that had them (`skwir-minimal` up to 0.9.1, the others up
to 0.7.2) is updated to these, which bring `skwir-documents` and
`skwir-base` in their place, and they can be removed afterwards. The first
line above installs them too, on a system that never had them: remove them
afterwards (`sudo apt remove skwir-djvulibre skwir-mermaid skwir-math
skwir-minimal`). Installed by its name where it never was (0.9.2 and
after), `skwir-minimal` brings `skwir-base` as its dependency only: mark
that one as yours before removing it (`sudo apt-mark manual skwir-base`),
or `apt autoremove` takes the program with it.
Update with `sudo apt upgrade`: `apt-get upgrade` installs no new package,
and so keeps skwir back.

### Fedora 44

Skwir's own dnf repository keeps it updated with the rest of the system: the
[download page](https://skwir.org/download#repository) gives the command that
adds it, then `sudo dnf install skwir`. Or download the `.rpm` files from the
release and, in the folder holding them, install them together:

```sh
sudo dnf install ./skwir*-0.11.0-1.x86_64.rpm            # all of them
sudo dnf install ./skwir-base-0.11.0-1.x86_64.rpm        # the program alone
```

Fedora's libheif reads AVIF but not HEIC: for HEIC pictures, install RPM
Fusion's `libheif-freeworld` beside `skwir-heif`.

### Arch Linux

From the AUR, with an AUR helper or by hand:

```sh
paru -S skwir                                          # or: yay -S skwir
git clone https://aur.archlinux.org/skwir.git && cd skwir && makepkg -s
sudo pacman -U skwir-base-*.pkg.tar.zst                # and the others you want
```

The AUR's `skwir` builds every package of the tables above; `skwir-base` and
`skwir-full` are the other sizes. Two other bases make the same packages:
`skwir-bin` installs the ones each release builds for Arch, nothing compiled
(`skwir-bin`, `skwir-base-bin`, `skwir-full-bin`…), and `skwir-git` builds
the latest commit (`skwir-git`, `skwir-base-git`…). `skwir-mermaid` and
`skwir-math` (and their `-git` twins) hold nothing: an AUR helper updates a
system that had them (0.7.2 and before) to these, which bring
`skwir-documents` in their place, and they can be removed afterwards. So
does `skwir-minimal` (and its `-bin` and `-git` twins) on a system that had
it (0.9.1 and before), bringing `skwir-base`, its new name. Mark that one as
yours before removing `skwir-minimal` (`sudo pacman -D --asexplicit
skwir-base`, or `skwir-base-bin`, `skwir-base-git`): the helper may have
installed it as a dependency, which a sweep of orphans, or `pacman -Rs
skwir-minimal`, would remove with the program; pacman says so as it
updates or installs `skwir-minimal`. On such an update, yay
installs the new packages a few at a time: it shows pacman's file conflicts
on the way, and may ask whether to remove an old package (`skwir-minimal`,
or from 0.7.2 `skwir-bin`): answer no, the default, and its next step
updates it. paru, or one `sudo pacman -U` of them all, installs them at once
and asks nothing.

### Any other distribution: AppImage or tarball

Both hold the same files, the optional readers and the player among them, and
need x86-64 Linux with glibc 2.35 or later and the system's fontconfig and
FreeType (`libfontconfig.so.1` and `libfreetype.so.6`). They were tried on
Ubuntu 22.04 and 24.04 and on Fedora 44. The AppImage runs as it is:

```sh
chmod +x skwir-0.11.0-x86_64.AppImage
./skwir-0.11.0-x86_64.AppImage
```

A link to it named `skw` shows a file's preview in a window of its own
(`skw notes.md`, [from a terminal](docs/guide.md#a-files-preview-from-a-terminal)):

```sh
ln -sfn "$PWD/skwir-0.11.0-x86_64.AppImage" ~/.local/bin/skw
```

The tarball needs no FUSE and goes where you like, here `~/.local/opt`:

```sh
mkdir -p ~/.local/opt ~/.local/bin
tar -xzf skwir-0.11.0-linux-x86_64.tar.gz -C ~/.local/opt
ln -sfn ~/.local/opt/skwir-0.11.0-linux-x86_64/skwir ~/.local/bin/skwir
ln -sfn ~/.local/opt/skwir-0.11.0-linux-x86_64/skw ~/.local/bin/skw
```

To list it among your applications, add its desktop entry and icon:

```sh
cd ~/.local/opt/skwir-0.11.0-linux-x86_64/usr/share
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps
sed "s|^Exec=skwir|Exec=\"$HOME/.local/bin/skwir\"|" applications/org.skwir.skwir.desktop \
  > ~/.local/share/applications/org.skwir.skwir.desktop
cp icons/hicolor/scalable/apps/org.skwir.skwir.svg ~/.local/share/icons/hicolor/scalable/apps/
```

A later version goes beside it; run the `ln` lines again with its name.

### NixOS and Nix

```sh
nix run github:skwir-org/skwir
```

The flake's package comes in the three sizes the Linux packages have
([ADR-124](docs/adr/124-the-nix-package-in-nixpkgs-manner.md)): `default`, every
feature that shows with nothing added; `base`, the program and its archives
alone (`minimal`, its name up to 0.9.1, still names it); and `full`, with the
other PDF engines, WebAssembly plugins and
GStreamer's bad and ugly plugin sets. Each package of the tables above has a
flag, and each reader one of its own; any other mix is an `override`. Following your nixpkgs shares the libraries
your system already has:

```nix
inputs.skwir = {
  url = "github:skwir-org/skwir";
  inputs.nixpkgs.follows = "nixpkgs";
};

# One of these:
environment.systemPackages = [ inputs.skwir.packages.${pkgs.stdenv.hostPlatform.system}.default ];
environment.systemPackages = [ inputs.skwir.packages.${pkgs.stdenv.hostPlatform.system}.base ];
environment.systemPackages = [
  (inputs.skwir.packages.${pkgs.stdenv.hostPlatform.system}.default.override {
    withArchive = true;     # open and extract archives (libarchive)
    withDocuments = true;   # documents: djvu-rs, and the readers below by default
    withPdfium = true;      # PDF reader (PDFium)
    withDjvulibre = true;   # DjVuLibre's DjVu reader, preferred where built
    withMermaid = true;     # Mermaid diagrams
    withMath = true;        # formulas typeset (RaTeX)
    withMedia = true;       # audio and video player (GStreamer)
    withMapsModels = true;  # 3D models, drawings and G-code
    withRemote = true;      # the phones KDE holds (Linux)
    withTools = true;       # Git's state and histories
    withPrint = true;       # printing, booklets and smaller copies
    withHeif = true;        # HEIC and AVIF pictures (libheif)
    withTreeSitter = true;  # code colored by your editors' grammars
    withWasm = false;       # plugins from outside as WebAssembly
    withPoppler = false;    # Poppler's PDF reader, to choose in the settings
    withMupdf = false;      # MuPDF's reader, to choose in the settings (AGPL)
    gstPlugins = ps: [ ps.gst-plugins-base ps.gst-plugins-good ps.gst-libav ];  # its formats
  })
];
```

The flake also has an overlay and a Home Manager module, whose `package` takes
any variant. The module
installs skwir and writes the settings you declare, checked by skwir while the
configuration builds; they are linked read-only, or with `mutableSettings`
merged into a writable file at each activation. Skwir keeps the window's state
and what you make in it (saved searches, pinned tags) in files of their own, so
both work
([ADR-056](docs/adr/056-the-window-s-state-is-not-a-setting.md),
[ADR-057](docs/adr/057-what-you-make-is-not-a-setting.md)):

```nix
imports = [ inputs.skwir.homeManagerModules.default ];
programs.skwir = {
  enable = true;
  # package = inputs.skwir.packages.${pkgs.stdenv.hostPlatform.system}.base;
  settings = {
    core.startup = "last";
    plugins.control.enabled = true;
  };
};
```

`mutableSettings` needs a recent Home Manager, one with mutable settings. On
NixOS, the AppImage runs through `appimage-run`.

The module can also make skwir other programs' Open and Save dialogs, and what
opens folders for them, through Home Manager's own `xdg.portal` and
`xdg.mimeApps`, which they need enabled. Name the desktops whose portal file
you configure (a desktop's file is read before `portals.conf`), and remove a
file chooser you named there yourself. Settings' "Open and save dialogs" then
shows the choice as kept by Home Manager. Both apply at the next login:

```nix
programs.skwir = {
  fileChooser = {
    enable = true;
    desktops = [ "hyprland" ];  # as in xdg.portal.config.hyprland
  };
  defaultFileManager = true;
};
```

Searches are answered from an index where skwird, Skwir's index of names,
runs ([skwir-org/skwird](https://github.com/skwir-org/skwird)). Its flake has
a Home Manager module of its own from its 0.2.0 on, `services.skwird`, the
engine for your session: enable it beside `programs.skwir`, and skwir finds
it, with no setting of its own:

```nix
# flake.nix
inputs.skwird.url = "github:skwir-org/skwird";

# your Home Manager configuration
imports = [
  inputs.skwir.homeManagerModules.default
  inputs.skwird.homeManagerModules.default
];
services.skwird.enable = true;
```

### From source

With Rust 1.97 or later and the libraries `flake.nix` lists (the Nix flake has
everything):

```sh
direnv allow                # or: nix develop
just run ~/Documents        # or: cargo run --release -p skwir -- ~/Documents
```

Maintainers build and check the packages of a release with
`just release-build v<version>` ([Releasing](docs/RELEASING.md)).

## First steps

| Keys                     | Action                                        |
| ------------------------ | --------------------------------------------- |
| `Ctrl+Shift+P`           | Command palette: every command, with its keys |
| `F1`                     | The keys that work where you are              |
| `Ctrl+L`, `Ctrl+F`       | Type a path; search                           |
| `Ctrl+1`, `2`, `3`       | List, grid, columns                           |
| `Space`, `F11`           | Peek at a file; the preview panel             |
| `F3`, `Tab`              | Split into two panes; switch pane             |
| `Ctrl+T`, `Ctrl+W`       | New tab; close tab                            |
| `F2`, `Ctrl+Shift+N`     | Rename; new folder                            |
| `Delete`, `Shift+Delete` | Move to Trash; delete for good                |
| `Ctrl+Z`, `Ctrl+Shift+Z` | Undo; redo                                    |
| `Ctrl+D`                 | Keep this place in the sidebar                |
| `Ctrl+,`                 | Settings                                      |

The [user guide](docs/guide.md) covers the rest.

## Scripts and agents

Turn on **Agents and scripts** in Settings › Plugins. The open window then
listens on a channel only your user account can reach. It is off by default
because any program running as you can use it.

- **Scripts:** `skwir cmd [--apply] <command> [<JSON arguments>]` runs one
  command and prints its result as JSON (`skwir cmd entries` lists what the
  active pane shows). A command that changes files prints its plan; `--apply`
  applies it as your own action, undoable in the window.
- **Agents:** an MCP client starts `skwir mcp` (Claude Code:
  `claude mcp add skwir -- skwir mcp`). Every command is a tool. Changes an
  agent wants are proposed in the window for review; a command that acts without
  a plan waits until you allow it.

**Private folders** (Settings › Exclusions, kept from Agents) never leave the
machine: agents never see their names or contents, and plugins from outside
Skwir are never handed them. Secrets are private from the start: keys
(`~/.ssh`, `~/.gnupg`, key files wherever they are), tools' sign-ins, browsers'
and mail clients' profiles, password managers, wallets, messaging apps and shell
histories, as is any folder holding a file named `.private`. An agent may never
make a private folder readable.

## Plugins from outside Skwir

A plugin can be a folder with a `plugin.toml` and either a WebAssembly module or
a program speaking JSON lines. It can provide fields, thumbnails, previews and
commands, stays off until you turn it on in Settings › Plugins (which shows what
it may do), and gets nothing it did not declare. The protocol is still
experimental: [writing a plugin](docs/plugins/README.md).

## Documentation

The documentation is online at [skwir.org/docs](https://skwir.org/docs), and in
this repository ([index](docs/README.md)):

- [User guide](docs/guide.md): views, searching, tags, previews, files,
  settings, where things are kept.
- [Previews](docs/previews.md): every kind of file Skwir previews, and what each
  needs installed.
- [Writing a plugin](docs/plugins/README.md) and
  [its protocol](docs/plugins/protocol.md).
- [Contributing](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md), the rules the
  code follows, for people and agents.
- [The plan](docs/PLAN.md): status and what is left; [decisions](docs/adr/) that
  closed a door.
- [Helping with macOS and Windows](docs/HELP-WANTED.md).

## License

Skwir is under the Apache License 2.0 ([`LICENSE`](LICENSE)), and so are
contributions to it (section 5 of the licence). The Poppler, DjVuLibre and
MuPDF readers are separate programs that link libraries under the GPL and the
AGPL; distributed, they are under the GPL version 3 (Poppler's and
DjVuLibre's) and the AGPL version 3 (MuPDF's). Skwir itself links none
([ADR-042](docs/adr/042-apache-2.0.md)). Each package carries the notices of the
crates its programs are built from (`THIRD-PARTY-NOTICES`).
