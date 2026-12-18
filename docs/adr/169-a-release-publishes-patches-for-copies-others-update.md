# ADR-169: A release publishes patches for copies others update

Status: accepted 2026-12-18 (the user's choices: patches of each file
that changed, applied to the installed folder; a tool of Skwir's own;
from the release then called 0.9.4, named 0.10.0 the same day). Amends ADR-142 (another way a copy is kept current, by a
program that is not Skwir) and ADR-053 (a step of `release-build`).

## Context

- **Mandara bundles skwir** (issue #47) and keeps its copy of the Linux
  tarball current itself, unpacked in the home folder
  (`mandara update skwir`): it downloads the whole tarball, 239 MB, at
  each release. Its own updates are binary patches listed in an
  `update.json`, about a tenth of a download, and its author asked for
  skwir's in that format: a `.tar.zst` beside the `.tar.gz`, and a patch
  from each of the last five releases.
- **Skwir never replaces its own files** (ADR-142): what updates a copy
  is a package manager, AppImage's updaters, winget, or here Mandara.
  Publishing patches changes nothing in Skwir: it is what a release
  carries.
- **Their suggested unit was the uncompressed tar.** A patch of it
  needs the earlier tar byte for byte, which their updater does not
  keep: it unpacks the download, removes it, and removes
  `usr/share/skwir/channel` from its copy. What both sides hold is the
  unpacked folder.
- Measured on 0.9.2 to 0.9.3 (36 of 2,010 entries changed): the
  `.tar.gz` 227.5 MiB; the `.tar.zst` 174 MiB; a zstd patch of the whole
  tar 36.4 MiB; zstd patches of each file 31.0 MiB; bidiff patches of
  each file, the set below, 27.2 MiB.

## Decision

1. **Each release carries the tarball by zstd too**
   (`skwir-<version>-linux-x86_64.tar.zst`, `-19 --long=27`), made by
   `package-appimage` of the `.tar.gz` it checked, read back and compared
   by their tar's SHA-256, with its `.sha256` beside it.
2. **And a set from each of the five newest releases published before
   it** that carry the tarball (`skwir-<from>-to-<version>-linux-x86_64.patch.tar`):
   every entry of the new folder, each file taken from the installed
   copy as it is, patched (bidiff, then zstd 19: Mandara's format, which
   its decoders read), or whole, each checked by its SHA-256 and size
   (`docs/update-patches.md`, the format). A copy is updated from the
   folder an installer holds, never from a tarball it no longer has. An
   applier refuses a path that is not plain names, an entry below a link,
   a link leading out of the folder (amended as reviewed, 2026-12-18).
3. **And `update.json`**, in the shape of Mandara's: the archives, the
   program (`usr/bin/skwir`), and each set with the SHA-256 of the
   earlier release's program (`from_sha256`) and `kind: "tree"`.
4. **Made by a tool of Skwir's own**, `skwir-delta` (`crates/delta`,
   release tooling, never shipped): it reads the tarballs, makes each
   set, applies it to the earlier release's files with the decoders
   Mandara's updater uses (bipatch, ruzstd), and writes it only once it
   makes the new release's folder exactly, every file, link and mode.
   `apply` does the same to a folder, the reference for an installer.
   Mandara's `mandara-delta` was not taken: it patches one file per
   release, and a release would depend on another project's branch.
5. **In `release-build`**, after the packages (`just update-patches`,
   timed as they are): the earlier releases' tarballs downloaded once
   into the cache, each checked against its release's `SHA256SUMS` and
   GitHub's digest, which must agree; the bundle (manifest schema 3)
   holds the `.tar.zst`, `update.json` and the sets, which `verify`
   checks against `update.json`. A file always whole: the channel
   (ADR-142), which an installer may remove.

## Consequences

- An update from the last release costs a Mandara user about an eighth
  of the tarball (27.2 MiB for 0.9.2 to 0.9.3); one that skipped four
  releases about a sixth (37.8 MiB from 0.7.2).
- A release takes about ten minutes more (five sets for 0.9.3, two at a
  time, 168 to 240 s each and 2.4 GB of memory each: 632 s), downloads
  the earlier tarballs once (1.2 GB), and carries about 340 MB more
  assets: the `.tar.zst` (174 MiB) and the sets (27 to 38 MiB each).
- `update.json` and the sets are a format two projects share, as
  `desktop-colors.toml` is: changes go through issue #47 or its
  successor, and a reader reads no schema it does not know.
- Linux's tarball alone: Windows and macOS have their own installers and
  updaters (ADR-074, ADR-075).
