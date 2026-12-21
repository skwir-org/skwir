# ADR-171: Linux builds for arm64, and a lighter one for musl

Status: accepted 2026-12-20 (proposed 2026-12-18, the user's word the
same day: aarch64, and a lighter musl build explored; both asked by
Mandara, issue #47). The user chose, 2026-12-20: arm64 cross-built here;
its tarball and `AppImage` first; skwird asked for arm64 now; the musl
tarball explored at once, lighter as recommended (nothing published
before its numbers are read). 0.11.0 waits for arm64 to pass on
GitHub's arm64 runners.
Would amend ADR-052 (what a release carries), ADR-053 (where it is
built and checked) and ADR-169 (one update target).

## Context

- **A release is x86-64 Linux's alone**, built on this machine
  (ADR-053): `release.py build` refuses another host, the `AppImage`
  and the tarball are built in an Ubuntu 22.04 root under bubblewrap
  (`tools/package/appimage.sh`, glibc 2.35 and later), the `.deb` and
  `.rpm` built and installed in x86-64 roots (`package-try`), and the
  manifest says `linux-x86_64`. ADR-052 already says another
  architecture waits for build inputs and checks of its own, never the
  x86-64 payload.
- **Most of it is ready for arm64.** The `.deb`, `.rpm` and AUR recipes
  name PDFium's `linux-arm64` already; the native helpers' libraries
  (GStreamer and libheif built from source, libarchive, Poppler and
  DjVuLibre from the distribution, MuPDF vendored) build on arm64; the
  AppImage tools publish `-aarch64` builds. What is tied to x86-64:
  the roots' downloads and `stage.py`'s library paths
  (`/usr/lib/x86_64-linux-gnu`), GStreamer's VA driver path, the window
  checks' lavapipe file (`lvp_icd.x86_64.json`), skwird's release (no
  arm64 build), and ADR-169's single update target (`linux-x86_64`).
  The startup layout (ADR-128) is x86-64's alone; an arm64 build goes
  without it. The semantic search's AVX2 path falls back to the
  portable one, which scores the same.
- **A musl build cannot be static.** gpui loads Vulkan or GL, Wayland
  and fontconfig at runtime, and the tree-sitter helper loads the
  grammars it builds: a binary that cannot `dlopen` draws no window.
  Mandara builds its musl copy in an Alpine container, dynamically
  linked to Alpine's libraries (`-C target-feature=-crt-static`); a
  Nix `pkgsMusl` build carries Nix's libc and loads no other
  distribution's GPU driver (ADR-040). Skwir's allocator is mimalloc,
  so musl's slow allocator does not matter to it; skwird has none of
  its own (its DESIGN rules a musl build out for that reason).
- **Of the helpers,** djvu-rs, Mermaid, math, model, Git (gitoxide),
  module (Wasmtime), print and the phone's FUSE helper are pure Rust;
  PDFium publishes `linux-musl-x64` and `linux-musl-arm64`; GStreamer,
  libarchive, libheif, Poppler and DjVuLibre are libraries Alpine
  packages.

## Decision (proposed)

1. **arm64 is cross-built here, in an arm64 root's libraries**
   (recommended), keeping releases built on this machine (ADR-053): the
   Ubuntu 22.04 root gains arm64's `-dev` packages (`dpkg
   --add-architecture arm64`, from Ubuntu's ports archive) and a cross
   compiler, Rust builds `aarch64-unknown-linux-gnu`, GStreamer and
   libheif build with a Meson cross file. Other ways: an arm64 root run
   under `qemu-user` (no cross files, but a build many times slower), or
   GitHub's `ubuntu-22.04-arm` runners building it (Mandara's way, the
   one release step not on this machine).
2. **It is tried on GitHub's arm64 runners**: the release's arm64
   tarball unpacked and run there by `smoke`, `a11y-check` and
   `frames-check` (lavapipe has an arm64 build; the checks name the
   file for the architecture they run on), and the tests built there,
   in the full workflow (ADR-053), as macOS's reveals are
   (`macos-reveal.yml`). Until those pass, arm64 is "built, tried on a
   runner", said in `docs/PORTING.md`; nothing is said to work on a
   machine it never ran on.
3. **What arm64 gets, first:** the tarball (`.tar.gz` and `.tar.zst`,
   what Mandara installs) with ADR-169's patch sets, now one set a
   target (`linux-x86_64`, `linux-aarch64`), and the `AppImage`
   (recommended). The `.deb`, the `.rpm` and `skwir-bin` follow once
   `package-try` installs them in arm64 roots (under `qemu-user`: they
   are installed and started, not built there).
4. **skwird publishes arm64 too**, built the same way in its own
   repository; Skwir's `skwird.lock` names it per architecture.
5. **musl is explored before anything is published:** a tarball built
   in an Alpine root (its oldest supported release), dynamically linked
   to musl, with skwir, the pure-Rust helpers, MuPDF and PDFium's musl
   build carried (recommended: "lighter"), and the helpers linking
   GStreamer, libarchive, libheif, Poppler and DjVuLibre built against
   Alpine's libraries but those libraries not carried: each helper's
   `--probe` (ADR-041) says what is missing, and Settings says which
   packages bring it (`apk add gstreamer libarchive libheif`). What is
   measured, against the glibc tarball: its size, the first frame, idle
   memory (`just idle-pss`), `bench-check`. Whether it is published,
   and for which architectures, is decided on those numbers, in an
   amendment.
6. **skwird under musl** is built with mimalloc, as Skwir is, in that
   exploration; without it, the musl tarball carries no skwird and a
   search walks, as where none runs.

## Consequences

- `release.py` builds and checks per target: its manifest lists each
  platform, `update.json` each target's sets, and `SHA256SUMS` (signed,
  ADR-170) every file of both.
- `tools/package/appimage/` takes an architecture: its downloads, its
  library paths and the VA driver path follow it.
- The window checks name lavapipe's file by the running architecture.
- A release takes longer: a second cross-built bundle and its patch
  sets. Measured once built.

## Choices made (the user, 2026-12-20)

1. Where arm64 is built: cross-built here, in the arm64 root's
   libraries (recommended).
2. What arm64 gets in 0.11.0: the tarball and the `AppImage`
   (recommended); the `.deb`, the `.rpm` and `skwir-bin` later.
3. The musl tarball: lighter, explored now; published or not on its
   numbers, in an amendment.
4. skwird is asked for arm64 now, and for musl once measured.

## As built

- `just package-appimage aarch64` builds arm64's `AppImage` and tarball
  (`.tar.gz`, `.tar.zst`) in a root of its own beside x86-64's
  (`target/appimage/root-aarch64`): Ubuntu 22.04 for x86-64, arm64's
  libraries installed beside its own from Ubuntu's ports archive
  (`tools/package/appimage/aarch64/`), Ubuntu's cross compiler, Rust's
  `aarch64-unknown-linux-gnu`, Meson's and CMake's cross files for
  GStreamer, libva, PulseAudio's client and libheif.
- A library installed for both architectures must be of one version, and
  Ubuntu's two archives are at times out of step (a Kerberos security
  update an hour later in the ports', 2026-12-21: apt refused, the
  runner's build with it). Where the newest differs, the root takes the
  newest both have, and says which (`aarch64/same_versions.py`); in step
  again, the next build has the update.
- Nothing of arm64 runs here, so neither `ldd` nor linuxdeploy (which
  runs what it deploys) is used for it: `stage.py` reads each ELF's
  needed libraries and paths (`readelf`) and finds them as arm64's
  loader would, of that machine alone; the `AppImage`'s entry, icon and
  `.DirIcon` are laid out as linuxdeploy lays them.
- What can be read of it without running it is checked here
  (`foreign.py`: every ELF built for arm64, `check.py`'s ELF checks with
  each library found that way); the rest of `check.py` (helpers, PDFs,
  a film, the window) runs on GitHub's `ubuntu-22.04-arm` runners,
  `packages.yml`'s `appimage-aarch64-try`, on the artifacts its
  `appimage-aarch64` cross-builds as release-build does.
- Passed there on 2026-12-21: every helper starts, PDFium, Poppler and
  MuPDF pass their checks on PDFs, a HEIC and an AVIF are decoded, a film and a sound play, a folder is listed, searched,
  tagged, changed and undone, an archive is extracted in its sandbox,
  the window opens. Not run on arm64 yet, of what 2 asks: `smoke`,
  `a11y-check`, `frames-check` and the tests; nor any GPU, which the
  runner lacks.
- The layout of what a start runs (ADR-128) is x86-64's alone; arm64's
  `skwir` links as Rust links it.
- skwird: its tarball carries skwird once `skwird.lock` pins an arm64
  archive (`skwird.py`'s `linux-aarch64`); until then it carries none, and
  says so in its checks.
- release-build packages arm64 after x86-64 (`package-appimage
  aarch64`), makes each architecture's sets apart (`skwir-delta` reads
  the platform from the tarball's name; a set across platforms is
  refused) and writes one `update.json`, a target for each: arm64's
  first, at 0.11.0, with no set (no earlier tarball). The bundle's
  manifest is schema 5.
