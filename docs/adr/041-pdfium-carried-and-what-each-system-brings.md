# ADR-041: PDFium carried, and what each system brings

Status: accepted, 2026-10-06 (Phase 5, as the user chose). Amends
ADR-040; builds on ADR-004 (PDFium), ADR-005 (Poppler), ADR-014
(MuPDF). Built on Linux; macOS and Windows compiled only. Amended
2026-11-28 (ADR-153): packages by group in three tiers, `skwir-minimal`,
`skwir` and `skwir-full`, the same in every format; `skwir-bin` made of
the release's Arch packages; built 2026-11-29, Install… aside. Amended
2026-11-30: the packages merged made again, empty, so that an update
that removes nothing takes them along; Fedora's packages conflict with
the skwir whose files they took; `skwir-git`'s words name its packages.
Amended 2026-12-01 (the user's decisions on the review's design calls):
what a format GStreamer lacks names the sets, and `skwir-full`, only
where one of them is missing; skwir's packages ask each other at their
own version; Debian's GVfs backends one of three alternatives, so that
apt's `upgrade` updates skwir from 0.7.2. Amended 2026-12-06 (issue
#35): `skwir-minimal` is `skwir-base`, the package every other builds on,
its old name made again empty so that an update brings it. Amended
2026-12-07 (the review before 0.9.2): a package merged into another asks
it from below alone, and Arch's packages replace it below its version
alone; who removes `skwir-minimal` is told to keep `skwir-base` first.

## Context

Skwir reads PDFs through a helper for PDFium, Poppler or MuPDF (`auto`:
PDFium, then Poppler; MuPDF only when chosen), all with the same reader
features.

- No distribution packages PDFium, so Linux packages relied on Poppler
  (33-39 MB of libraries on a minimal system). macOS and Windows had no
  PDF engine and no `pdftoppm`, which drew PDF and office thumbnails.
- PDFium's prebuilt libraries (bblanchon/pdfium-binaries) are
  self-contained: 3.5-3.9 MB per system, 7.9 MB installed on Linux,
  needing only glibc 2.16, all licences permissive (BSD-3-Clause and
  FreeType, HarfBuzz, ICU, zlib…).
- Packages from outside a distribution bring what it lacks (Chrome, VS
  Code, Zed do). macOS and Windows have no package manager but have
  frameworks (Quick Look, shell thumbnail handlers, AVFoundation, Media
  Foundation).

## Decision

1. **Skwir's packages carry PDFium**, pinned in
   `tools/package/pdfium.lock` (tag, SHA-256 per archive), fetched and
   checked by `tools/package/pdfium.sh` (the PKGBUILD checks the same),
   with its notices. The helper looks for it after the library the
   settings name and before the system's: beside itself, or in a Mac
   bundle's `Frameworks`.
2. **A PDF is drawn by the reader's engine first**, thumbnails and
   office documents included (`document::first_page`, `auto`'s order);
   `pdftoppm` only where no engine is.
3. **Linux packages bring only what the distribution lacks** (PDFium);
   packaging tools find the rest:

   | Distribution | Packages |
   |---|---|
   | Debian, Fedora | `skwir` (app, PDFium, archive and 3D helpers); `skwir-media` (recommended: GStreamer); `skwir-poppler`, `skwir-mermaid`, `skwir-mupdf` (suggested) |
   | Arch | `skwir` with the Poppler reader and player, their libraries optional; `skwir-mermaid`, `skwir-mupdf` |

   A helper missing its libraries says so (`--probe`); Skwir shows its
   engine as not installed.
4. **macOS and Windows: system frameworks first.** Packages carry PDFium
   (bundle `Frameworks`; beside the program on Windows) and the type
   database (ADR-037), without Mermaid or MuPDF.
   - Thumbnails (`system_thumbs`) and icons (`system_icons`, added the
     same day) are the system's: Quick Look and `NSWorkspace`;
     `IShellItemImageFactory` and the system image list. Icons by
     extension, by path for a file's own (an app, a shortcut), stock
     icons for trash and drives; no icon theme.
   - Installed programs (LibreOffice, Pandoc, ImageMagick, ffmpeg,
     exiftool) are searched in Homebrew's and MacPorts' folders (a
     Finder-started app has only system paths) and LibreOffice's own.
   - Audio and video will use AVFoundation and Media Foundation (system
     codecs and hardware decoding), not a bundled GStreamer (100-200 MB,
     codec licensing): a helper per system, written on the machines
     (5b).
   - The archive helper links libarchive statically, built on the
     machines (5b).
5. **We answer for the PDFium we carry:** updated with each release, or
   sooner for a security fix.

## Consequences

- PDFs work out of the box everywhere; Poppler becomes a suggested
  alternative.
- Linux packages grow 7.9 MB and depend on less: a minimal Debian 13 no
  longer pulls Poppler's libraries.
- PDFium security updates are ours. Its helper runs sandboxed where the
  system can (`docs/invariants/reader.md`): a hostile PDF reaches its
  document and scratch folder, nothing of the user's.
- Point 4 has not run on the machines: Quick Look and the packages are
  compiled only. Under Wine, the Windows shell drew no thumbnails and
  the PDF helper loaded the pinned `pdfium.dll` beside it.

## Amendments

- 2026-10-20 (ADR-074, ADR-075): the archive helper's libarchive is built
  on Linux, as Windows' and macOS's packages are, not on the machines
  (`tools/package/libarchive.sh`): static, from nixpkgs' sources as
  nixpkgs patches them, pinned by the flake's lock, with xz's liblzma,
  zstd and lz4, and on Windows zlib and bzip2. macOS gives its own zlib,
  bzip2, iconv and Expat, Windows its cryptography (CNG) and XmlLite; the
  helper reads what Linux's libarchive reads, LZO aside. Its security
  updates are ours, as PDFium's: they come with nixpkgs' (`nix flake
  update`).
- 2026-10-20 (ADR-076): audio and video are not a helper per system: the
  GStreamer helper Linux has plays on Windows and macOS too, GStreamer's
  own build carried, FFmpeg's decoders with it, which reverses point 4's
  "codec licensing".
- 2026-11-08 (ADR-124): "No distribution packages PDFium" was wrong for
  nixpkgs, which builds it from source (`pdfium`). The Nix package
  carries none: its wrapper names nixpkgs' (`SKWIR_PDFIUM_LIBRARY`,
  `--set-default`, so a setting naming another still wins), behind
  `withPdfium` (on). Nix's split is by flags, not packages: Poppler and
  MuPDF off by default, as suggested elsewhere; the player, DjVuLibre,
  archives and Mermaid on (`tools/package/nix/package.nix`).
- 2026-11-28 (ADR-153, the user's choices, from issue #15): **packages
  by group, in three tiers named alike everywhere.** Every plugin is in
  the one binary (ADR-153): a package carries helpers and pulls what they
  need, and splits the disk, never the window. Arch's `skwir` of 0.7.2 is
  197.6 MiB installed, 122.3 of it the program; the helpers built from
  Skwir's own code that were in every package are 58.9 MiB more (module
  16.7, tree-sitter 16.6, print 12.8, model 9.1, kmtp 3.7).
  - **The rules.** The core is the program and what Essentials needs. A
    helper one group uses is in that group's package, `skwir-<group id>`;
    one that two groups use, or none, is a package of its own, which the
    groups that need it depend on. Each depends on the core and on what
    its helpers link and run. The applications Skwir uses where they are
    installed (LibreOffice, Pandoc, ImageMagick, ffmpeg, exiftool, plocate)
    stay optional in every tier (ADR-000, 4).
  - **The packages**, the same names in Debian's, Fedora's and Arch's:

    | Package | Holds | Pulls |
    |---|---|---|
    | `skwir-minimal` | the program (`skwir`, `skw`), the archive helper, fonts, desktop entries, metainfo, the portal's files | the window's libraries, libarchive, the Vulkan loader and a driver, fontconfig |
    | `skwir-documents` | PDF (PDFium and its helper), DjVu (DjVuLibre's helper and djvu-rs's), Mermaid, formulas | `skwir-print`, DjVuLibre |
    | `skwir-media` | the player's helper | GStreamer and its base, good and libav plugins (bad and ugly optional) |
    | `skwir-maps-models` | the 3D models' helper | |
    | `skwir-remote` | the helper for phones KDE's kmtpd holds | fuse3, sshfs, GVfs and its SMB backend (rclone, KIO, GVfs's other backends, rsync, Avahi and wsdd optional) |
    | `skwir-tools` | the Git helper | `skwir-print` |
    | `skwir-print` | printing, booklets, Smaller copies | |
    | `skwir-heif` | HEIC and AVIF pictures (ADR-148) | libheif and its decoders |
    | `skwir-tree-sitter` | code colored by the grammars editors installed (ADR-110) | |
    | `skwir-wasm` | plugins from outside that run as WebAssembly (ADR-046) | |
    | `skwir-poppler`, `skwir-mupdf` | the other PDF engines (MuPDF's under the AGPL, ADR-014) | Poppler; nothing for MuPDF, built in |

    Tags and notes and Finding and overview carry no helper and have no
    package.
  - **Three tiers**, each a package depending on its tier's packages:
    `skwir-minimal` alone; **`skwir`**, every package above but
    `skwir-wasm`, `skwir-poppler` and `skwir-mupdf`; `skwir-full`,
    `skwir`, those three and GStreamer's bad and ugly plugin sets. The
    default is the plain name, as Nix's `default` is: every feature that
    shows with nothing added, DjVuLibre included (Automatic's first DjVu
    engine, its library 2.1 MiB). Full adds the other PDF engines, the
    helper that serves only plugins from outside added by hand, and
    GStreamer's bad and ugly sets: 258 MiB of Nix's closure, most of it
    libraries no playback uses (Flite's voices 60.5 MiB, FreePats 31.8,
    PipeWire 16.9, librsvg 15.7), for formats fewer files are in (MPEG-TS,
    ASF, AV1 through dav1d). Each is installed alone as well: GStreamer's
    sets are the system's packages, which the player uses wherever they
    are installed (`gst-plugins-bad`, `gstreamer1.0-plugins-bad`,
    `gstreamer1-plugins-bad-free`, and their ugly kin), `skwir-media`
    naming them as optional; `skwir-wasm` is a package. Arch's, installed,
    Skwir's own files: about 125 MiB (`skwir-minimal`), 218 (`skwir`), 244
    (`skwir-full`), and the libraries they pull where the system lacks
    them.
  - **Debian and Fedora:** the tiers' packages depend on their packages
    (not recommends: the three names mean the same as Arch's). skwird is
    recommended by `skwir` and `skwir-full` where Skwir's repository has
    it.
  - **Arch:** three package bases make the same packages. `skwir`, from a
    release's source; `skwir-git`, from main; `skwir-bin`, from the Arch
    packages each release builds and uploads, no longer the portable
    tarball: nothing to compile, and no copy of a library Arch has. A
    package of `skwir-git` or `skwir-bin` takes the base's suffix
    (`skwir-minimal-bin`, `skwir-documents-git`, `skwir-full-bin`) and
    `provides` and `conflicts` its plain name. makepkg fetches every
    source of a base, so a `-bin` package downloads the release's every
    Arch package. A `-bin` package holds while the sonames Arch's
    libraries had at the release do (`libpoppler-glib.so.8`,
    `libarchive.so.13`, `libheif.so.1`, GStreamer 1.0,
    `libdjvulibre.so.21`), as any of the AUR's: one that moves asks for a
    rebuild. skwird is an `optdepends` of `skwir` and `skwir-full`. The
    release uploads every package.
  - **Upgrading:** the program moves from `skwir` to `skwir-minimal`.
    Debian's `skwir-minimal` `Replaces` and `Breaks` the `skwir` before it;
    RPM and pacman take a file that moves between packages updated
    together (checked in `just package-try`'s roots when built). Who had
    `skwir`, `skwir-bin` or `skwir-git` has the default tier after the
    update: what they had, but Poppler's and MuPDF's readers and the
    WebAssembly helper, which `skwir-full` brings (Arch's `skwir` carried
    the Poppler and module helpers; `skwir-bin`, the tarball, those three
    and GStreamer's every set), and Mermaid and formulas now in it on
    Arch.
  - **Nix** (ADR-124): the variants are the tiers. `default` loses the
    module helper and GStreamer's bad and ugly sets, now `full`'s;
    `minimal` becomes the core (archives on, every helper off, those
    without a flag given one); `full` is unchanged. A Nix copy's player
    sees only the plugin sets its build names: the bad and ugly ones come
    by `gstPlugins` in an override, or `full`.
  - **The AppImage, the tarball, Windows' and the Mac's packages** are one
    bundle each, with its libraries: the full tier, as before (no Mermaid
    or MuPDF on Windows and macOS, decision 4).
  - **A helper missing** shows as its plugin's requirement does today
    (decision 3: `--probe`, the engine not installed), the words naming
    the package that brings it; a Nix build, told so as it is built,
    names its flag. Its group says it too (ADR-153, 8).
  - **A format GStreamer lacks says what would play it**, which is what
    leaves the bad and ugly sets to `full` safely. Today the player says
    only when playback itself is missing ("Install GStreamer base playback
    plugins"); a file whose demuxer or decoder no set installed has fails
    with GStreamer's general error.
    - The player's helper reads GStreamer's missing-plugin message
      (`gstreamer-pbutils`, of the base libraries it already needs) and
      answers it: what is missing, as GStreamer describes it, and its
      installer detail. The preview says: "Playing this needs a GStreamer
      plugin that is not installed: MPEG-2 Transport Stream demuxer.
      GStreamer's bad and ugly plugin sets bring most formats; skwir-full
      installs them." A Nix build names `gstPlugins` and `full` instead.
      No list of formats or packages is kept: GStreamer says what is
      missing, and the words name the sets, not what is in them.
    - Where the system has GStreamer's installer
      (`gst-install-plugins-helper`, which PackageKit brings on GNOME and
      KDE), the message offers Install…, which hands it GStreamer's detail
      as the user's own action: the window starts it
      (`process::command`), and the system's tool finds the package and
      asks for what it needs. Skwir fetches nothing itself.
    - The helper's `--probe` says too whether each set is there (an
      element of each: `tsdemux` for bad, `asfdemux` for ugly), so that
      Audio and video says on the Plugins page what it lacks for more
      formats (ADR-153, 8), an optional need that never switches it.
    - **Built 2026-11-29**, the package split aside: the message, read
      from the missing-plugin messages' own fields (`name`, else the
      caps or element asked) rather than through `gstreamer-pbutils`,
      a dependency for what the message holds; `Reply::Missing` before
      an `Error` about a plugin it lacks. Its words name the bad and
      ugly sets alone (no `skwir-full` before the split, no Nix flag
      before a build marker), and none where the GStreamer is one a
      package carries (Windows, macOS, the AppImage), to which nothing
      is added.
      The probe's `set bad|ugly yes|no`, listed as the media plugin's
      needs on its row, not as a line of its group's: they are the
      system's packages, and with the sets out of the default tier a
      group's line would stand for nearly everyone (ADR-153's amendment).
      Install… is not built: the helper runs isolated, and whether it
      may start the system's installer is to be settled.
  - **The split, built 2026-11-29**, as the user chose that day (before
    the review round, for this release):
    - **One table**, `tools/package/packages`: each program, the package
      holding it and Nix's flag for it; what a package needs of skwir's
      others; the tiers. Debian's and Fedora's metadata
      (`crates/skwir/Cargo.toml`), the AUR's release PKGBUILD and Nix's
      flags are held to it (`tools/release/test_packages.py`,
      `test_nix.py`), and the notices (one file a package),
      `linux/check.sh` and `try.sh` read it; `tools/package/optional`
      is gone.
    - **The `skwir` tier is the base** of Debian's and Fedora's metadata,
      every other package a variant named by its key: a variant inherits
      what the base sets, and cargo-deb writes a relation set empty as an
      empty field, so the base sets none a package holding files could
      inherit.
    - **Unversioned dependencies** between skwir's packages, as
      `skwir-media`'s on `skwir` were: cargo-deb has no way to put the
      version in one. A helper from another build is refused by its
      `--build` all the same. (Versioned since 2026-12-01, below.) The packages merged away are taken out by
      the versions before the split: Debian's `Replaces` and `Breaks`
      `(<< 0.7.3~)` (every package holding a file `skwir` held, and
      `skwir-documents` for `skwir-djvulibre`, `skwir-mermaid` and
      `skwir-math`), Fedora's `Obsoletes` `< 0.7.3`, Arch's
      `conflicts` and `replaces`. Named so, the next release may be
      0.7.3 or 0.8.0. As built that day, apt's `upgrade` kept skwir back
      where one of the three was installed and `full-upgrade` took it
      out; since the amendment of 2026-11-30 below, the three are made
      again, empty, and an update (apt's `full-upgrade`, an AUR helper's
      `pacman -U`) updates them rather than taking them out. Fedora's
      `Obsoletes` take them out as dnf updates.
    - **The licences** stay in the folder named as the package is,
      `-git` and `-bin` alike (`/usr/share/licenses/skwir-minimal`), where
      About looks first (`skwir_platform::about`).
    - **`skwir-bin`** unpacks the Arch packages a release uploads,
      fourteen sources, each summed from the bundle by `aur.py`.
    - **Sizes**, Skwir's own files as Arch's packages install them
      (their `.PKGINFO`, built 2026-11-29): `skwir-minimal` 125.2 MiB,
      `skwir` 213.2, `skwir-full` 238.4; of the packages,
      `skwir-documents` 40.9, `skwir-tree-sitter` and `skwir-wasm` 16.8
      each, `skwir-print` 13.0, `skwir-maps-models` 9.2, `skwir-mupdf`
      7.7, `skwir-remote` 3.7, `skwir-tools` 3.0, the others under one.
      The libraries a tier pulls where the system lacks them are beside
      these.
    - **Nix**, as ADR-124's amendment designs it: a flag a package
      (`withDocuments`, `withMapsModels`, `withRemote`, `withTools`,
      `withPrint`, `withTreeSitter` and `withWasm` new), the engines'
      flags defaulting to `withDocuments`, defaults the `skwir` tier's,
      `gstPlugins` without bad and ugly; a build carries the notices of
      each package it builds a helper of, naming, where it builds some of
      a package's helpers, what the others link too.
    - **A helper missing names what installs it** (`skwir_platform::
      packaged`): a build of the Linux packages is told so
      (`SKWIR_PACKAGES=linux`, by `deb.sh`, `rpm.sh` and the PKGBUILDs),
      Nix's (`nix`, by `package.nix`), the table compiled in; a plugin's
      row and a group's line on the Plugins page, and each preview's
      words, name the package (`skwir-documents installs it`) or the flag
      (`turn on withMermaid in Skwir's Nix package`), and the helper as
      before in a build from the source or a bundle. A format GStreamer
      lacks names `skwir-full`, or Nix's `full` and `gstPlugins`.
    - **`just package-try`** installs each tier in turn and checks it
      holds its programs, working, and none of the others'; then updates
      a root holding the last release's `skwir`, what it recommended and
      the three packages merged since, as the amendment of 2026-11-30
      below has it: from a repository of the root's own with apt's
      `full-upgrade`, checked to remove nothing, and dnf's `upgrade`; on
      Arch, with one `pacman -U` of the packages as an AUR helper installs
      them.
  - **Updates that remove nothing, amended 2026-11-30** (the review
    before the release, the user's approval that night). An update from
    0.7.2 should need no package removed. Before this, it did:
    `skwir-documents` breaks `skwir-djvulibre`, `-mermaid` and `-math`
    before 0.7.3, and with no newer version of them apt's `upgrade`, which
    never removes, kept the whole update back, and `full-upgrade` took
    them out; an AUR helper's `pacman -U` of what it built ignores
    `replaces`, which pacman applies from a repository alone, and left the
    removal to pacman's question, whose answer is no by default
    (`--noconfirm` fails). Debian's update is now `full-upgrade` (below),
    which, the three being made again, removes nothing.
    - **The table names them**, `merged <name> <into> <first version
      without it> <formats that had it>` in `tools/package/packages`
      (`skwir-djvulibre` deb and rpm, `skwir-mermaid` and `skwir-math`
      deb, rpm and Arch). Debian's and Arch's make each again, empty, at
      the release's version, depending on `skwir-documents` (Debian's in
      `oldlibs`, Arch's holding only its licence, `skwir-git`'s with
      their `-git` twins). `skwir-documents` breaks and replaces
      (Debian) or conflicts with (Arch, versioned, `<0.7.3`) the versions
      before, so the update updates them to the empty ones, brings
      `skwir-documents`, which takes their files in the same
      transaction, and asks nothing. They can be removed afterwards.
      Fedora's keep the `Obsoletes`, which dnf's `upgrade` applies:
      none is made again. `skwir-bin` makes none either: it was one
      package until the split, its update taking every file along.
      test_packages.py holds each format's metadata to the table
      (`packages.py made <format>`), and release.py takes their names
      from the metadata and the PKGBUILD as before.
    - `apt-get upgrade` (without `--with-new-pkgs`) still keeps skwir
      back for everyone, since `skwir` now depends on packages not yet
      installed.
    - **Debian's update is `full-upgrade`** (found in Debian's root the
      same night). `skwir-remote` depends on `gvfs-backends`, which
      0.7.2's `skwir` only suggested: it is new where GVfs's backends
      were not installed (KDE, a minimal system), and Debian 13's
      recommends a `wsdd` Debian 13 lacks (only `wsdd2`). apt's
      `upgrade` keeps a new package whose recommends cannot be met, and
      with it `skwir-remote`, `skwir` and every package of the update;
      `full-upgrade` installs it and, the merged packages being updated
      rather than taken out, removes nothing. The README says
      `full-upgrade`, and why plain `upgrade` may keep Skwir back; where
      GVfs's backends are installed (GNOME), `upgrade` updates it too.
      `skwir-remote`'s dependency is the user's to settle.
    - **Fedora's packages that took a file of skwir 0.7.2** (the eight
      Debian's break it) conflict with `skwir < 0.7.3`. Installing one
      beside 0.7.2 (`dnf install skwir-full`, whose `skwir` the old one
      satisfies) then updates skwir in the same transaction, rather than
      failing on `/usr/bin/skwir`. A test holds the two formats to one
      set.
    - **`skwir-git` names its own packages**: its build says
      `SKWIR_PACKAGES=linux-git`, and the words name
      `skwir-documents-git` and `skwir-full-git`. Named as the release's,
      they led to installing a release's helpers beside main's program.
      `skwir-bin` is the release's own build and keeps the plain names,
      which its packages provide.
    - **`just package-try`** now updates as users do: Debian and Ubuntu
      with `apt full-upgrade`, checked to remove nothing (every package
      installed before is installed after), Fedora with `dnf upgrade`,
      Arch with one `pacman -U --noconfirm` of the base's packages that
      are installed and of what they need of it. It then checks that every
      skwir package installed is the tree's version (none kept back), that the
      merged ones were updated to the empty ones (Debian, Arch) or
      obsoleted (Fedora), removes the empty ones, and checks the root as
      `skwir`.
  - **The sets named only where one is missing, amended 2026-12-01**
    (the user's decision on the review's PK-9). Who has GStreamer's bad
    and ugly sets (`skwir-full`, or Fedora's `-free` sets, which lack
    some formats) was told to install them again. Once a file needs a
    plugin GStreamer lacks, skwir asks the helper's probe, which says
    each set (`set bad|ugly yes|no`, read by the media plugin's needs
    too): one missing, the words name the sets and what installs them
    as before (`skwir-full`, Nix's `full` and `gstPlugins`); both there,
    they say only what is missing, which no set installed here has; the
    probe saying nothing of them, the sets are named. A carried
    GStreamer names none, as before.
  - **Skwir's packages ask each other at their own version, amended
    2026-12-01** (the user's decision on the review's PK-6). Unversioned,
    a partial update (`apt install --only-upgrade skwir-media`, `dnf
    upgrade skwir-media`, one `.deb` of a later release installed by
    hand) put one build's helpers beside another's program, which skwir
    tells apart only once a call fails. Every relation of one of skwir's
    packages to another (a helper's package to `skwir-minimal` and
    `skwir-print`, a tier to its packages, a merged package to
    `skwir-documents`, from below alone since 2026-12-07) carries the
    version:
    - Arch: `skwir-minimal=$pkgver`, which makepkg fills; `skwir-git`'s
      and `skwir-bin`'s alike, with their names.
    - Debian: `skwir-minimal (>= V-1), skwir-minimal (<< V-1.~)`, the
      version and the revision `deb.sh` gives. One literal serves Debian
      and Ubuntu, whose revision adds `ubuntu24.04` to it (`1ubuntu24.04`
      sorts between `1` and `1.~`); a revision `2` is outside it.
    - Fedora: `= V-1`, the version and cargo-generate-rpm's release.
    Neither cargo-deb nor cargo-generate-rpm puts the package's own
    version in a relation, so the version bump writes it
    (`tools/package/packages.py pin`, RELEASING's step 1) and
    test_packages.py holds every such relation, in the three formats, to
    the workspace's version.
  - **`skwir-bin`'s update from 0.7.2, tried 2026-12-01** (in an Arch
    root of its own, the AUR checkout's 0.7.2 and 0.8.0 PKGBUILDs, the
    release's packages; no AUR remote touched). 0.7.2's `skwir-bin` was
    one package, the tarball in `/opt/skwir`, its links in `/usr/bin`.
    makepkg on 0.8.0's base, then:
    - paru's way, one `pacman -U` of `skwir-bin` and what it needs of
      the base: updated at once, nothing asked, `/opt/skwir` gone, and
      `check.sh tier=skwir` passes.
    - yay's way, a dependency layer at a time, deepest first, a failed
      layer rolled into the next: `skwir-minimal-bin` alone and with the
      next layer fail on `/usr/bin/skwir` and the other files 0.7.2's
      `skwir-bin` owns; the third asks "Remove skwir-bin? [y/N]" (its
      `provides` of `skwir-mermaid` meet `skwir-documents-bin`'s
      conflict), and the last, with `skwir-bin`, installs. Answered no or
      yes, it ends updated, and `check.sh` passes. No relation avoids
      the layers: a conflict on 0.7.2's `skwir-bin` would only ask
      earlier. The README says so.
  - **Debian's GVfs backends one of three alternatives, amended
    2026-12-01** (the user's choice of the review's option c, tried
    first). `skwir-remote` depended on `gvfs-backends`, whose Debian 13
    package recommends a `wsdd` trixie lacks; apt's `upgrade` keeps a
    new package whose recommends cannot be met, and with it
    `skwir-remote`, `skwir` and the whole update, where the backends
    were not installed (from 0.7.2, which only suggested them), so the
    README said `full-upgrade`. In Debian 13's root, at a throwaway
    0.8.1, `apt upgrade` simulated with each of `skwir-remote`'s
    dependencies:

    | Depends (beside `fuse3`, `sshfs`) | from 0.7.2 | from 0.7.2, kio-fuse installed | from 0.8.0 |
    |---|---|---|---|
    | `gvfs-fuse, gvfs-backends` (0.8.0's) | kept back | kept back | updated |
    | `gvfs-fuse, gvfs-backends \| kio-fuse` | kept back | updated | updated |
    | `gvfs-fuse \| kio-fuse, gvfs-backends \| kio-fuse` | kept back | updated | updated |
    | `gvfs-fuse, gvfs-backends \| kio-fuse \| sshfs` | updated | updated | updated |
    | `gvfs-fuse, gvfs-backends` recommended, not depended on | kept back | kept back | updated |

    The third alternative is taken: `gvfs-fuse, gvfs-backends | kio-fuse
    | sshfs`. `sshfs`, there anyway, lets the update go on without the
    backends, which 0.7.2's system never had. Nothing anyone had goes:
    from 0.8.0 the backends stay, and `apt autoremove` takes nothing
    afterwards; a fresh `apt install skwir` takes them, the first
    alternative, on a system without kio-fuse, and on KDE's, with
    kio-fuse, it takes kio-fuse's place (KIO opens SMB, WebDAV and FTP,
    sshfs SFTP; GVfs's phones, cameras, AFP and NFS come with the
    backends, installed by hand). `try.sh` updates Debian and Ubuntu
    with `apt upgrade` again, from 0.8.0's and 0.7.2's packages, checked
    to remove nothing and keep nothing back; the README says `apt
    upgrade`. Fedora's (`gvfs-smb`) and Arch's (`gvfs`) are as they
    were: dnf and pacman have no such rule.
  - **`skwir-minimal` is `skwir-base`, amended 2026-12-06** (issue #35,
    the maintainer's agreement). The package holding the program and the
    archive helper is the one every other depends on, and the tiers'
    smallest: named `skwir-minimal`, it read as a lesser skwir rather than
    the base the others build on. It is `skwir-base` from the release
    after 0.9.1, in every format and every base of the AUR's
    (`skwir-base-bin`, `skwir-base-git`), and Nix's `minimal` variant is
    `base`, `minimal` kept as its alias (ADR-124's amendment). Nothing
    the window says names it (a missing helper names its own package, a
    format GStreamer lacks `skwir-full`), so no word changes.
    - **The table names it merged**, `merged skwir-minimal skwir-base
      0.9.2 deb rpm arch bin`: the first package merged that held the
      program itself, and the first that `skwir-bin` had a twin of. `bin`,
      new beside the formats, says so: `skwir-bin`, one package until the
      split, had none of the three merged before, and makes again only
      those the table marks (`skwir-minimal-bin`, the release's empty
      `skwir-minimal` unpacked). Named for 0.9.2, the next release may
      be 0.9.2 or 0.10.0.
    - **Debian:** `skwir-base` breaks and replaces `skwir-minimal (<<
      0.9.2~)`; `skwir-minimal` is made again, empty, in `oldlibs`,
      depending on `skwir-base` at its version. apt's `upgrade` updates it
      and installs `skwir-base`, which takes its files in the same run.
      Its section is one of `APT::Move-Autobit-Sections`: apt moves the
      mark of installed by hand from it to `skwir-base`, so removing it,
      or `apt autoremove`, leaves the program.
    - **Fedora:** `skwir-base` obsoletes `skwir-minimal < 0.9.2` and
      provides it at its own version, as Fedora renames a package, so
      that `dnf install skwir-minimal` still installs it; every merged
      package's holder now provides it alike (`skwir-documents` the three
      it took), which test_packages.py holds. `skw`, which skwir-base's
      scriptlets make, stays: 0.9.1's `skwir-minimal`'s `%postun` runs
      once `skwir-base`'s skwir is in place.
    - **Arch:** `skwir-base` conflicts with `skwir-minimal<0.9.2` and
      replaces it; `skwir-minimal` is made again holding only its licence,
      depending on `skwir-base`, and its `-git` and `-bin` twins alike. An
      AUR helper may install `skwir-base` as a dependency of it, so the
      README says to mark it explicit (`pacman -D --asexplicit`) before
      removing `skwir-minimal`: else `pacman -Rs` or a sweep of orphans
      would take the program. `skwir-base-git` conflicts with
      `skwir-minimal-git<0.9.2` too, compared with `git describe`: built
      from main before v0.9.2's tag, the base conflicts with itself, as
      `skwir-documents-git` did before v0.8.0's.
    - **About** looks for the notices in `skwir-base`'s folder, then
      `skwir-minimal`'s (a build whose packages still say it, as the
      AUR's `skwir-git` of 0.9.1 building main), then `skwir`'s.
    - **Tried 2026-12-06** in Debian 13's, Ubuntu 24.04's, Fedora 44's
      and Arch's roots (`just package-try`), at a throwaway 0.9.2 in a
      worktree, never merged: each tier installed and checked, then the
      update from 0.9.1's `skwir`, its packages and the packages merged
      since, removing nothing, every skwir package left at 0.9.2,
      `skwir-minimal` updated to the empty one (Debian, Ubuntu, Arch) or
      obsoleted (Fedora), and `skwir` checked after. By hand, in the
      roots the tries kept, from 0.9.1's `skwir-minimal` alone: `apt
      upgrade` installed `skwir-base` marked as installed by hand and
      left `skwir-minimal` marked automatic (`apt autoremove` would take
      it, then nothing of skwir's); `dnf upgrade` installed `skwir-base`
      as the user's, `skw` kept, and `dnf install skwir-minimal` installs
      `skwir-base`; one `pacman -U` of both updated it, nothing asked,
      while `skwir-base` alone asks to remove 0.9.1's `skwir-minimal`
      (no, by default: yay's first layer, which its next one passes).
      With `skwir-base` marked a dependency, as an AUR helper may leave
      it, `pacman -Rs skwir-minimal` would remove it too; marked
      explicit, `skwir-minimal` alone. Not tried: `skwir-bin`'s and
      `skwir-git`'s updates (they need a release's uploaded packages
      and the AUR), what reason paru or yay gives `skwir-base` (the
      roots have neither), Fedora's packages signed.
  - **A package merged into another asks it from below alone, amended
    2026-12-07** (the review before 0.9.2). Asked at its own version
    (2026-12-01, above), the empty package a system keeps would hold its
    holder at that version once a release no longer makes it, as PLAN
    plans for `skwir-minimal`: apt's `upgrade`, which never removes a
    package, would then keep `skwir-base`, and with it every package of
    skwir's, back at every release after, saying only that they were
    kept back; pacman would refuse the new `skwir-base` (it breaks the
    dependency the empty one has). An empty package holds no file a
    partial update could mix with another build's, so it asks its holder
    from below alone: Debian's `skwir-base (>= V-1)` (`packages.py pin`
    writes it as before; Ubuntu's `1ubuntu24.04` is above `1`), Arch's
    `skwir-base>=$pkgver`, `skwir-git`'s and `skwir-bin`'s alike, for
    `skwir-minimal`, `skwir-djvulibre`, `skwir-mermaid` and `skwir-math`.
    test_packages.py holds them to it, and every other relation between
    skwir's packages to both bounds. Made so in 0.9.2, the copies systems
    keep take it at that update, whichever release drops them later.
  - **`release-metadata` checks each `merged` line's version** (the same
    review), the first version without the package, written before the
    release is named (0.9.2, where 0.10.0 may come first). It is at most
    the release's: above it, the holder would break the empty package made
    at the release's own version, which then cannot be installed beside
    it. It is after the last release whose table did not name the package
    merged yet: at or below that one, the holder's breaks, conflicts and
    obsoletes would leave out the package that release made, holding the
    files the holder takes. Older lines are held alike (`skwir-mermaid`'s
    0.7.3 after v0.7.2, the last release before the table named it).
  - **Arch's `replaces` below the version alone** (the same review), as
    the `conflicts` beside them: `skwir-base` replaces
    `skwir-minimal<0.9.2`, `skwir-documents` `skwir-mermaid<0.7.3` and
    `skwir-math<0.7.3`, the `-git` and `-bin` twins their own twins
    (`skwir-minimal-bin<0.9.2`). pacman applies `replaces` from a
    repository alone, and a repository built from a base (aurutils') also
    holds the empty package made again: an unversioned one offered to
    replace it at every `-Syu` until accepted. test_packages.py holds the
    versions to the table, test_pkgbuilds.py what `skwir-git` and
    `skwir-bin` conflict with and replace.
  - **Who removes `skwir-minimal` is told to keep `skwir-base` first**
    (the same review). Installed by its name after 0.9.1 (as the site said
    up to then), `skwir-minimal` is the empty one, and `skwir-base` its
    dependency alone: apt moves the mark of installed by hand only from a
    version it updates, so removing `skwir-minimal`, then `apt
    autoremove`, would take the program; on Arch, an AUR helper updating
    0.9.1's `skwir-minimal` installs `skwir-base` as its dependency too.
    Debian's description of `skwir-minimal` says to run `sudo apt-mark
    manual skwir-base` first, and Arch's pkgdesc `sudo pacman -D
    --asexplicit skwir-base`; so does pacman as it installs the empty
    package, or updates it from one that held the program, once (an
    install script beside each PKGBUILD, `skwir-minimal.install` and its
    `-git` and `-bin` twins' own, since `skwir-bin`'s `_unpack` leaves the
    release package's out; it compares the old version with 0.9.2 through
    `vercmp`). Only a package merged into `skwir-base` has one: who had
    `skwir-mermaid` or `skwir-math` had `skwir`, which needs
    `skwir-documents`. `aur.py` publishes the install scripts a PKGBUILD
    names with it and takes out one no longer named; `aur/build.sh`
    copies them beside the PKGBUILD, where makepkg looks; `just
    package-try arch` checks that the update from the last release says
    it. test_pkgbuilds.py runs each script, test_packages.py holds
    Debian's description.
