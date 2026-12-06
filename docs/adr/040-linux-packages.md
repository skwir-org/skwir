# ADR-040: Linux packages: Debian's, RPMs and the AUR

Status: accepted, 2026-10-06 (Phase 5; the user chose the formats).
Amended the same day by ADR-041 (packages carry PDFium; rarely needed
helpers are separate packages, optional libraries on Arch) and ADR-042
(Apache-2.0 alone; the Poppler reader under GPL-3.0).
Amended 2026-10-11 by ADR-052: a conventional AppImage built in an
Ubuntu root, including from a Nix host, supplements these formats; since
2026-10-13, its tree as a tarball too.
Amended 2026-10-11 by ADR-053: local release builds and draft uploads;
hosted package builds are a manual fallback. Decision 7, `skwir-bin` and
`skwir-git` on the AUR, added 2026-10-17. Amended 2026-11-19 by ADR-142
(built): signed apt and dnf repositories of these
packages, added by a `skwir-repository` package from the site. Amended
2026-11-26 (ADR-050, ADR-142): the packages recommend skwird. Amended
2026-11-28 (ADR-041, ADR-153): packages by group in three tiers,
`skwir-minimal`, `skwir` and `skwir-full`; `skwir-bin` made of the release's
Arch packages. Amended 2026-12-06 (ADR-041): `skwir-minimal` is
`skwir-base` (issue #35).

## Context

Skwir's Linux packages were Nix's (the flake and an AppImage, ADR-035).
A Nix build carries Nix's libc and cannot load another distribution's
GPU driver, so the AppImage likely fails there. People install what
their distribution installs.

Rejected: **Flatpak**. Its sandbox hides the system programs Skwir runs
and the folders it manages unless all are granted, and bubblewrap
(ADR-039) cannot run inside it.

## Decision

1. **Three formats, each built on its distribution:**

   | Format | For | Built with |
   |---|---|---|
   | `.deb` | Debian, Ubuntu | cargo-deb, `tools/package/deb.sh` |
   | `.rpm` | Fedora and other RPM distributions | cargo-generate-rpm, `tools/package/rpm.sh` |
   | PKGBUILD | the AUR | a release's source, Arch's Rust (`tools/package/aur`) |

   `.deb` and `.rpm` use rustup's Rust: a distribution's may be too old.
2. **One layout:** `skwir` in `/usr/bin`; helpers in `/usr/lib/skwir`
   (Debian, Arch) or `/usr/libexec/skwir` (Fedora), where Skwir looks
   after its own folder (`process::helper_folders`), so no wrapper; a
   desktop entry `org.skwir.skwir.desktop` (the window's application
   id) and AppStream metainfo. The shipped programs are one list,
   `tools/package/programs`, which builds and file lists follow.
3. **Dependencies:** what programs link (found by each tool: `$auto`,
   auto-req; by hand for the AUR), plus the Vulkan loader and
   fontconfig, opened at run time. Recommended: a Vulkan driver,
   bubblewrap, basic GStreamer plugins. Suggested: programs Skwir uses
   when present (LibreOffice, Pandoc, ImageMagick, ffmpeg, exiftool,
   plocate, other GStreamer plugins), so no package pulls an office
   suite.
4. **Every helper ships**, MuPDF's included (EPUB pages are MuPDF's).
   Packages state the Poppler reader is GPL and the MuPDF reader AGPL
   (ADR-014), sources in Skwir's repository. A packager may drop both
   (ADR-014).
5. **Each package installs the licence text** (`LICENSE` since ADR-042;
   first `LICENSE-MIT` and `LICENSE-APACHE`).
6. **Tried without containers:** `tools/package/try.sh` downloads a
   distribution's root filesystem (checked against published sums),
   builds the package in it as root in a user namespace (bubblewrap),
   installs it into a fresh copy with the distribution's package
   manager, and checks every program finds its libraries. The host is
   untouched; any Linux with bubblewrap runs it.
7. **Two more packages on the AUR** (2026-10-17, the user asked for
   them), each a package base of its own under `tools/package/aur`:
   `skwir-bin` installs the release's portable tarball (ADR-052) as it
   is, in `/opt/skwir` with `skwir` linked into `/usr/bin`: one package,
   every helper and the libraries it carries with it, standing for the
   three `skwir` makes (it provides and conflicts with them), x86-64
   only. `skwir-git` builds `main` into the same three packages, named
   `-git`, each providing its release twin; its build and package
   functions are the release PKGBUILD's word for word
   (`release-tools-check` compares them). `aur-prepare` publishes all
   three bases at each release.

## Consequences

- A release is four builds (CI, or `try.sh`), each needing the glibc
  it linked or newer: the `.deb` from Debian 13 needs 2.39; Ubuntu's own,
  built on 24.04 since 2026-10-12, depends on Ubuntu's library packages
  and is named apart (`-1ubuntu24.04`); the `.rpm` from Fedora 44 needs
  2.43 (Fedora 44+). In the roots `try.sh` enters as a namespace's only
  user, dpkg runs under fakeroot: Ubuntu's package scripts give folders
  to groups the namespace does not have.
- The AUR package disables makepkg's LTO (`options=('!lto')`): it would
  compile crates' C (MuPDF) to GCC bytecode, which Rust's linker (lld)
  cannot read.
- No font is a dependency. A system lacking one with a symbol Skwir
  draws as text (the sort arrow) shows a box; every desktop has one
  (DejaVu, Noto).
- The Debian maintainer field says "The Skwir authors" until someone
  answers for the package. The AUR maintainer is whoever publishes it
  there; publishing is the user's to do.
- Skwir's icon (2026-10-11; before, the desktop entry named the theme's
  file manager icon) is one SVG, the UI's own
  (`crates/ui/assets/org.skwir.skwir.svg`), installed as
  `/usr/share/icons/hicolor/scalable/apps/org.skwir.skwir.svg`, which
  the desktop entry names and `linux/check.sh` checks.

## Amendments

- 2026-11-08 (ADR-124): the Nix package, the fourth Linux format, built
  by Nix from the git tree (`tools/package/nix/package.nix`): `skwir` in
  `bin`, its helpers in `libexec/skwir` as Fedora's are, one wrapper
  naming where PDFium and the player's plugins are; its helpers chosen
  by flags, in three variants (`default`, `minimal`, `full`), checked by
  `just package-nix-check`.
- 2026-11-19 (ADR-142, built): the `.deb` and `.rpm`
  packages `release-build` made and `try.sh` tried are published in
  signed apt and dnf repositories on skwir.org. The indexes are the
  site's files, and the packages are the release's, reached through the
  site's redirects. A `skwir-repository` package, installed by a command
  the site gives, adds them, never these packages. Each package writes
  how it came in `share/skwir/channel` (`deb`, `rpm`; none for the
  AUR's). Copr and OBS were weighed and not taken.
- 2026-11-24 (ADR-075, ADR-142): beside the AUR's bases, one package
  manager outside Linux, Homebrew. The Mac app's cask in skwir-org's tap
  is written at each release (`just cask <tag>`) and published by the
  user, as the AUR's bases are (`docs/RELEASING.md`). A copy it installs
  is Homebrew's, and never checks for a new version.
- 2026-11-26 (ADR-050, ADR-142, the user's choice that Skwir's packages
  bring skwird): the `.deb` and the `.rpm` recommend `skwird`, Skwir's
  index of names (decision 3's Recommended), and Skwir's repositories list
  skwird's own packages. apt and dnf install it by default where the
  repository is added. Installing it turns nothing on: its package makes
  the system service's user, `skwird` (`systemd-sysusers`, its home
  `/var/lib/skwird`), and installs its units (a user's socket and
  service, the system service), and enables and starts none; its engine
  starts at Skwir's first search. Where no repository has it (a `.deb`
  installed without the repository; Fedora, until skwird's `.rpm` is
  signed by the repositories' key), Skwir is installed without it and
  walks for its searches. The AUR's three bases suggest it
  (`optdepends`, the same words in each). `skwir-bin` installs the
  release's tarball, which carries skwird; a skwird pacman installs is on
  `PATH`, where Skwir looks first, and takes the carried copy's place.
- 2026-11-28 (ADR-041's amendment of that day, ADR-153): packages by
  group in three tiers, named alike in every format: `skwir-minimal` (the
  program and the archive helper), the groups' and helpers' packages
  (`skwir-documents`, `skwir-media`, `skwir-maps-models`, `skwir-remote`,
  `skwir-tools`, `skwir-print`, `skwir-heif`, `skwir-tree-sitter`,
  `skwir-wasm`, `skwir-poppler`, `skwir-mupdf`), `skwir` (the default: all
  but the WebAssembly helper and Poppler's and MuPDF's) and `skwir-full`
  (those, and GStreamer's bad and ugly sets). Decision 7 changes: the
  AUR's three bases make the same packages, `skwir-bin` from the Arch
  packages each release builds, not the portable tarball. Designed, not
  built.
- 2026-12-06 (ADR-041's amendment of that day, issue #35): the package
  every other builds on, the program and the archive helper, is
  `skwir-base`, named for that; `skwir-minimal`, its name from 0.8.0 to
  0.9.1, is made again empty, depending on it, so that an update brings
  it (Fedora's `skwir-base` obsoletes and provides it). Nix's `minimal`
  variant is `base`, `minimal` kept as its alias.
