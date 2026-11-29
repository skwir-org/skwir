# ADR-041: PDFium carried, and what each system brings

Status: accepted, 2026-10-06 (Phase 5, as the user chose). Amends
ADR-040; builds on ADR-004 (PDFium), ADR-005 (Poppler), ADR-014
(MuPDF). Built on Linux; macOS and Windows compiled only. Amended
2026-11-28 (ADR-153): packages by group in three tiers, `skwir-minimal`,
`skwir` and `skwir-full`, the same in every format; `skwir-bin` made of
the release's Arch packages; designed, not built, but what a format
GStreamer lacks says and the probe's plugin sets, built 2026-11-29.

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
