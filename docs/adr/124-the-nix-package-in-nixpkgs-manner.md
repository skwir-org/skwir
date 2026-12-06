# ADR-124: The Nix package in nixpkgs' manner, in variants

Status: accepted 2026-11-08 with the user, from issue #7 (the package's
closure was 3 GB); built on Linux (x86_64), aarch64-linux and
aarch64-darwin evaluated only. Amends ADR-040 (a row for Nix), ADR-041
(nixpkgs has PDFium), ADR-042 (the licences follow the flags), ADR-064
(the git pins in a nixpkgs copy) and ADR-118 (the font archives named in
the package). Amended 2026-11-28 (ADR-041, ADR-153): the variants are the
tiers, a flag per package, `minimal` the core. Amended 2026-12-06
(ADR-041, issue #35): `minimal` is `base`, `minimal` kept as its alias.

## Context

- **The closure was 3 GB, 2.6 GiB of it the Rust toolchain.** The
  package was built with the dev shell's toolchain (rust-src,
  rust-analyzer, clippy, rustfmt, llvm-tools, the docs and three cross
  targets). With rust-src in its sysroot, rustc writes the paths of std's
  sources into the panic messages of the code it inlines, so every
  binary named the toolchain's store path (6 to 62 such strings each,
  kept by `strip`), and Nix's reference scan kept all of it.
- **Everything else was all or nothing:** GStreamer with every plugin
  set (about 700 MiB of closure, plugins-bad alone pulling a long list),
  Poppler and MuPDF beside PDFium's helper, which found no PDFium on
  NixOS (none carried, none on any path), so `auto` fell back to Poppler.
  Every package elsewhere splits these (ADR-041: `skwir-media`
  recommended, Poppler and MuPDF suggested).
- **Also:** the `release` profile (debug = 1), thirteen helpers on the
  users' PATH, and `LD_LIBRARY_PATH` set by the wrapper for the window's
  libraries, which every program skwir starts inherited.
- **Nix has no "recommends":** what an output references is in its
  closure, so what is optional is chosen when the package is built. A
  library already on the machine from the same nixpkgs is one store
  path, kept once (`follows`).
- **The standard:** nixpkgs makes a package a function with an argument
  per optional part (`withX ? true`), its default sensible, its other
  forms `.override` or ready-made attributes (`gitMinimal`/`gitFull`,
  `ffmpeg-headless`/`ffmpeg-full`). nixpkgs builds PDFium from source
  (`pdfium`, since it replaced the prebuilt `pdfium-binaries` on
  2026-08-23) and its applications name it from a wrapper (stump:
  `--set-default PDFIUM_PATH`).

## Decision

1. **One function, `tools/package/nix/package.nix`,** written as
   nixpkgs writes a package, but for three arguments the flake gives:
   `src` (its git tree), `version` (the workspace's) and `cargoLock` (the
   lock file, its git pins fetched as it names them). A copy in nixpkgs
   gives `fetchFromGitHub`, a literal version and `cargoHash` instead.
2. **A flag per helper with libraries of its own, or that few want,**
   each default the engine `auto` uses:

   | Flag | Default | Brings |
   |---|---|---|
   | `withPdfium` | on | the PDF helper, nixpkgs' `pdfium` named by the wrapper (`SKWIR_PDFIUM_LIBRARY`; a setting naming another still wins) |
   | `withPoppler` | off | Poppler's reader (poppler-glib, cairo, glib) |
   | `withMupdf` | off | MuPDF's reader (bundled, AGPL) |
   | `withDjvulibre` | on | DjVuLibre's reader (djvu-rs's stays) |
   | `withArchive` | on | archives (libarchive) |
   | `withMermaid` | on | Mermaid diagrams (no library, large) |
   | `withMedia` | on | the player (GStreamer and its base plugins) |
   | `gstPlugins` | base, good, bad, ugly, libav | the player's formats: `ps: [ … ]`, of the package's own GStreamer; base always added |

   The helpers with nothing of their own (djvu-rs, the 3D model reader,
   modules, MTP, tree-sitter, print) are in every variant. The flag names
   are `passthru.features`, the one list the variants come from.
3. **Three variants:** `default` (the table's defaults), `minimal` (every
   flag off) and `full` (every flag on); anything else is
   `.override { … }`. The overlay and the Home Manager module take
   `default`; `programs.skwir.package` takes any.
4. **The toolchain stays out:** the flake builds the package with the
   pinned Rust's `minimal` profile (rustc, cargo, std: no rust-src), and
   the package refuses to reference either (`disallowedReferences`).
5. **Laid out as the other packages:** `skwir` in `bin`, its helpers in
   `libexec/skwir` (`process::helper_folders`); the `dist` profile; the
   window's libraries added to skwir's own search path
   (`patchelf --add-rpath`, after fixup has shrunk it), so nothing skwir
   starts inherits them; skwir's wrapper says only where PDFium is, and
   the player's helper's own wrapper where its plugins are, which what
   skwir starts must not inherit either. Fonts, desktop entry, metainfo and icon as
   before; `LICENSE`, and the notices of skwir and of each helper the
   build carries, one file (ADR-063).
6. **Checked:** `tools/release/test_nix.py` (release-tools-check) keeps
   the package's programs, flags and notices alike with
   `tools/package/programs` and `packages` (`optional` until 2026-11-29);
   `just package-nix-check` (tools/package/nix/check.sh) builds
   `minimal` and `default` from scratch, checks every helper answers,
   the closure holds no toolchain and no library of a helper left out,
   and prints each closure. A release step, not a routine check.

## Consequences

- Closures, measured on x86_64-linux: see the STATUS-LOG entry of
  2026-11-08 (default, minimal; full evaluated).
- Nix users choose: `.override { withMedia = false; }`, `minimal`,
  `full`; with `inputs.skwir.inputs.nixpkgs.follows = "nixpkgs"` the
  libraries are the ones their system already has (untested there: the
  lock is what is built here).
- PDFs open through PDFium on Nix; Poppler and MuPDF show as not
  installed until their flag is on, as on Debian without their packages.
- `minimal` reads no PDF (thumbnails from `pdftoppm` where Poppler's
  tools are on the PATH, ADR-041), opens no archive, plays nothing.
- A flag changed is another derivation, built from source: there is no
  binary cache for skwir.
- aarch64-linux and aarch64-darwin are evaluated, never built here.
- A nixpkgs whose `cargoSetupHook` asks crates for the system's libraries
  (from 2026-11) gets them where the system has them: on Linux nixpkgs'
  zstd (the tree-sitter and module helpers load `libzstd.so.1`, where the
  other packages carry zstd-sys's copy, which the notices name) and
  sqlite; on macOS, which has no zstd of its own, zstd-sys's copy still
  (`ZSTD_SYS_USE_PKG_CONFIG` undone), and the system's sqlite and zlib.
  Checked on x86_64-linux against nixpkgs 0bb8272 (2026-11-19);
  aarch64-darwin evaluated.

## Amendments

### 2026-11-28: the variants are the tiers (ADR-041, ADR-153)

ADR-041's amendment of the same day splits the Linux packages by group in
three tiers; Nix's variants are those tiers, its flags the packages:

- **Flags by package:** `withDocuments`, `withMedia`, `withHeif`,
  `withPrint`, `withTreeSitter`, `withMapsModels`, `withRemote`,
  `withTools`, `withWasm`, `withPoppler`, `withMupdf`, and `withArchive`
  (the core's, on in every variant). Today's engine flags stay, each
  defaulting to its package's (`withPdfium ? withDocuments`,
  `withDjvulibre ? withDocuments`, `withMermaid ? withDocuments`,
  `withMath ? withDocuments`), so an override written for them holds; the
  helpers that had no flag (djvu-rs, print, tree-sitter, model, module,
  kmtp, Git) have their package's.
- **`default`** keeps PDFium, DjVuLibre, HEIC, archives, Mermaid,
  formulas, the player, and the helpers that had no flag but the module
  one (`withWasm` off). `gstPlugins` defaults to base, good and libav:
  the bad and ugly sets are `full`'s. Measured against nixpkgs' cache on
  2026-11-29: GStreamer's base, good and libav sets are 361 MiB of closure
  beyond the window's libraries; the bad and ugly ones 258 MiB more, most
  of it libraries no playback uses (Flite's voices 60.5 MiB, FreePats
  31.8, PipeWire 16.9, librsvg 15.7), for MPEG-TS, ASF and AV1 through
  dav1d; DjVuLibre's library 2.1 MiB, kept. A `default` copy's player
  sees only the sets its build names: an override's `gstPlugins` adds
  them. The release notes say what `default` no longer carries.
- **`minimal`** becomes the core: the program and archives. It loses the
  helpers it had with no flag (about 62 MiB) and gains archives.
- **`full`** is unchanged: `default`, the module helper, every GStreamer
  set, Poppler and MuPDF.

Built 2026-11-29, as designed: the flags above, each helper's named in
`tools/package/packages` (its package's, or an engine's own), which
`tools/release/test_nix.py` holds the package to; `withRemote` builds the
phones' helper on Linux alone. A build is told it is Nix's
(`SKWIR_PACKAGES=nix`), so that a missing helper names the flag that
builds it ("turn on withMermaid in Skwir's Nix package"), and a format
GStreamer lacks names `full` and `gstPlugins`. Its notices are those of
each Linux package it builds a helper of.

### 2026-12-06: `minimal` is `base` (ADR-041, issue #35)

As the Linux packages' `skwir-minimal` is `skwir-base`, the package every
other builds on, the variant of the program and its archives alone is
`packages.base`. `packages.minimal` stays, the same derivation
(`self.packages.${system}.base`), so that a configuration naming it
still builds; `tools/release/test_nix.py` holds both.
