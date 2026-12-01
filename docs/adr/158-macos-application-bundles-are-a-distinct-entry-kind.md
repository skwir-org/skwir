# ADR-158: macOS application bundles are a distinct EntryKind

Status: accepted, 2026-11-20. Built on Linux (macOS compiled only; launch
not exercised — needs a Mac). Amends nothing; adds one variant.

## Context

- On macOS an application (`.app`) and other bundles (`.framework`,
  `.plugin`, `.prefPane`, `.workflow`, `.bundle`) are directories on
  disk. Skwir classified entries solely from `std::fs::FileType`, so a
  bundle became `EntryKind::Directory`, and the open-with plugin navigated
  into its `Contents/` tree instead of launching the application.
- The classification seam `EntryKind::from(FileType)` cannot see a name,
  so a distinct kind needs a name-aware step in the listing/stat path.
- Operations, sorting, sizes, references and `inode_type()` must keep
  treating a bundle as a directory tree; only the open decision differs.
- Launching must be gated on a plain path location: Trash, search and the
  shelf keep today's folder behaviour.
- Cross-system behaviour stays unchanged (ADR-035): detection and the
  Show Package Contents menu item are macOS-only; other systems never
  produce the variant.

## Decision

1. **One distinct variant**, `EntryKind::Bundle`, produced only on macOS.
   Detection is one predicate over the ratified suffix list (`.app`,
   `.framework`, `.plugin`, `.prefPane`, `.workflow`, `.bundle`,
   case-insensitive) plus an on-disk bundle-structure check (e.g.
   `Contents/Info.plist`, `Versions/`). No UTI / Launch Services lookup.
2. **Name-aware classification.** `EntryKind::from(FileType)` stays as the
   base kind; the listing/stat path post-classifies a directory as
   `Bundle` when the detector says so (`crates/core/src/fs/bundle.rs`,
   applied in `Dir::read` and `stat_entry_as`; symlinks use
   `content_path` + `is_bundle_path`). Extra filesystem checks run on the
   worker/lane (ADR-077), never on the UI thread.
3. **Folder-like for everything except the open decision.** `EntryKind::
   is_folder()` covers `Directory` and `Bundle`; `Entry::is_dir()`,
   `Entry::is_only_name()`, `Entry::content()`'s `only_name` and
   `fs/stat.rs`'s `named` use it. `is_special()` stays false and
   `inode_type()` stays `inode/directory`.
4. **Bundle arm before the Directory arm** in `open_targets`, gated by
   `Location::is_path()` on the pane's location. Launch only from plain
   path locations; Trash/search/shelf fall through to folder navigation.
   Use the resolved path (`Entry::content()`) for symlinks. Launch goes
   through `skwir_platform::open::open_bundle` (`/usr/bin/open` on macOS,
   `not_yet` elsewhere, ADR-074), on the target's lane with the pane's
   `CancelToken`.
5. **Show Package Contents** as a menu option for bundles: a command that
   navigates into the bundle, registered macOS-only with a `when` condition
   on the bundle kind, an ADR-099 menu order, an ADR-100 topic, and
   ADR-139 words.
6. **`bundle` `when` token** added to `SelectionCtx` (bundles still match
   `folder`, since `is_dir()` includes them).

## Consequences

- A new additive variant in `EntryKind` (serialized/JSON schema); agents
  and scripts keep working. No command or setting renamed; no new
  dependency, MIME type or cache migration.
- Every exhaustive `match EntryKind` / `is_*` site reviewed; bundles
  remain folder-like, so copy/move/trash/sort/sizes/references are
  preserved.
- Real launch cannot be exercised in this repo's CI (macOS compiled only);
  manual testing on a Mac is required and must be reported as untested
  otherwise.

## Related ADRs

ADR-000 (principles), ADR-035 (all systems), ADR-049 (file vs entry
identity), ADR-074 (programs started without a console), ADR-077 (remote
paths and lanes), ADR-099 (menu order), ADR-100 (command topics),
ADR-139 (words are data), ADR-044 (permission layer).
