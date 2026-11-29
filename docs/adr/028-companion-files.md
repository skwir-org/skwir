# ADR-028: Files beside a file go where it goes

Status: accepted, 2026-09-30. Amends ADR-006. Built the same day (notes
step C, `docs/PLAN.md`). Not built: offering an orphan back to its file
by fingerprint.

## Context

Some notes live in files beside their file (ADR-027): `._x`,
`x.ext.xmp` or `x.xmp`, `.ts/x.json` (and its thumbnail
`.ts/x.ext.jpg`). Only the name ties them. Skwir knew them in three
ad-hoc places (a second folder read in the tags plugin,
`attrs::AsideNames`; a `._` re-read rule in `path_provider.rs`), and
operations ignored them: renaming `x` orphaned `._x` and the Mac lost
its tags. Copying to a volume without attributes lost the notes, or
failed when keeping them (ADR-006). A Mac writes attributes to `._x`
there, and `dot_clean` turns them back into attributes; USB drives need
Skwir to do the same.

## Decision

### Companions, declared once, in the core

A **companion** belongs to another file. The store using it (ADR-027)
declares it in a core registry, since the listing and operations must
agree. Declarations are pure functions of names (no I/O):

- a file's companions' names (`._x`, `x.ext.xmp`, `.ts/x.json`, …);
- a name's file (`._x` → `x`);
- a companion's name for the file renamed `y`, and whether it may
  follow: Adobe's `x.xmp` follows only when no other file shares the
  stem (`IMG_1.CR3` and `IMG_1.JPG` both claim `IMG_1.xmp`;
  `photoshop:SidecarForExtension` decides when present).

### The listing knows them

- Providers get the folder's names with each batch, so stores find
  companions without reading the folder again.
- A companion whose file is listed is hidden unless hidden files
  **and** `core.show_companions` (Tags and notes, off by default; also
  in the View menu under Hidden Files) are on: someone showing hidden files
  looks for configuration, not a `._` twin of every photo. The core
  hides them (`SortSpec`, `Pane::order`); with no store enabled nothing
  is hidden.
- An orphan (its file gone) is always listed, as a hidden file, and
  Details says what it belonged to. Details lists a file's companions.
- A change to a companion re-reads its file.

### Operations carry them

Rename, move, copy, swap, trash, restore and delete act on a file and
its companions in one step, staged together (ADR-006), undone together.
A companion already at the target is a conflict, like the file. Trash
trashes each companion as an item of its own (the freedesktop trash has
no groups), hidden beside its file there; restore brings them back.

### A copy converts notes to what the destination keeps

A copy or cross-device move reads notes through the stores and writes
them by the destination's policy (ADR-027):

- onto a volume without attributes: into the store created there
  (AppleDouble by default, which holds every `user.*` attribute);
- from `._x` onto a volume with attributes: as attributes, without
  copying `._x` (as `dot_clean`);
- XMP and TagSpaces sidecars: copied as companions, updated only if
  the user writes those stores.

**ADR-006 amended:** a destination refusing attributes no longer fails
a copy that keeps them while some store can hold them there; it fails
only when none can and the preference is on.

### Files another program renamed

Skwir cannot follow an outside rename; the companion becomes an orphan.
Where a store records a fingerprint (XMP's `xmpMM:DocumentID`, size and
digest), a matching orphan is offered back to its file as a plan. `._`
files record none. (Not built.)

## Consequences

- `MetadataProvider::fill_listed` gets the folder's names; the listing
  keeps a companion map. `AsideNames` and the `._` special case are
  gone.
- Operation property tests cover trees with companions (undo, redo,
  partial failures).
- A copy to a USB stick keeps notes a Mac sees; a Mac-written stick
  copied to Linux arrives with notes as attributes.
- Not covered: other tools (`cp`, `mv`, other file managers, sync
  services) move files without companions; a companion deleted
  elsewhere takes its notes.

## Amendments

### 2026-11-08: hidden as a dot hides them

Windows' Explorer shows `._x` files beside every file a Mac or Skwir
tagged on a stick, and a person tidying them away deletes the notes
(ADR-027's limits). Windows hides what wears the hidden attribute, which
FAT and exFAT keep in a file's entry, and which Linux's vfat and exFAT
drivers set (`FAT_IOCTL_SET_ATTRIBUTES`; exFAT's since Linux 6.7).

Decided:

- **What Skwir makes for a companion that a dot hides on Unix takes the
  mark** where its volume keeps one: a `._x` started (an edit, a copy
  keeping attributes beside the copy), placed whole by a copy or written
  again by an undo or a redo, and a `.ts` folder made for a companion
  (`fs::hidden::made`, `fs::hidden::create_dir_all`). On Windows on
  every volume; from Linux on FAT and exFAT; macOS makes its own `._`
  files.
- **Not a sidecar a person handles.** An XMP sidecar keeps no dot and no
  mark: photographers move `x.jpg.xmp` with their pictures by hand,
  which they could not see to do. A file another program made is never
  marked: that would be editing it.
- **A file replaced whole keeps its mark** (`file::take_place`): a
  rename puts the staged file's attributes in place, so a `._x` hidden,
  or a sidecar a person hid, would otherwise show again at the next
  edit.
- Best effort: a volume without the mark (ext4, NTFS from Linux, exFAT
  through FUSE or before Linux 6.7) leaves files as they were, and no
  edit or copy fails for it. Linux's copies carry no DOS attributes
  otherwise: only what Skwir makes is marked.

### 2026-11-15: a folder of companions says so

A folder holding only TagSpaces' `.ts` said "Only hidden files here",
and Show hidden files then showed nothing, the pane saying "This folder
is empty": the empty state knew hidden files, not companions.

Decided:

- **The listing says why nothing shows** (`Listing::unshown`): hidden
  files among what it leaves out, or only companions beside their file.
  The pane asks it as its order is made, not as it is drawn.
- **Only companions:** "Only companion files here", what they are, and
  "Show hidden and companion files" (`show_companions`): hidden files in
  the pane and `core.show_companions` on, every folder's, which the note
  says. Either alone would still show nothing.
- Companions stay hidden files too: `._x` and `.ts` are dot files, and
  someone showing hidden files still looks for configuration.

### 2026-11-29: a Mac's own `._` files are the system's

On macOS, copying onto a FAT stick failed for every file with
attributes, a download's mark among them (issue #19): a copy sets them
on the staged file, where macOS, the volume having none of its own,
writes them in a `._` file beside it; the copy placed, the kernel had
moved that file with it, and Skwir, moving it as the file's companion,
met it gone. macOS keeps `._x` in step itself on such a volume: renamed
and removed with its file, read and written as its attributes. Skwir
doing it too was the fault, for renames and moves there as well, and a
copy from there read the attributes twice.

Decided:

- **Where macOS keeps attributes in `._` files, a `._x` is the
  system's** (`companions::system_keeps_attributes`): wherever they are
  kept (`xattr::kept_in`) but on a local APFS or HFS+ disk
  (`xattr::native_in`: `MNT_LOCAL` and the format's name). FAT, exFAT, a
  share without streams, and a FUSE program or a server refusing them,
  which the kernel falls back from call by call whatever the volume says
  it can, keep them in `._` files. There no companion holding
  attributes is found: rename, move, copy, swap, trash, restore and
  delete leave it to the system, and a copy takes the file's attributes
  from the system alone. The volume is asked once per folder a moment,
  only where a `._x` is there.
- **It is still its file's attributes:** a copy of their folder copies
  it not as a file of its own (`Companions::holds_attributes_of`), and
  the listing hides it.
- **Where macOS refuses attributes, Skwir keeps them** in `._x`, writing
  and carrying it as on Linux: nothing else does there. Linux and Windows
  are unchanged.
- **On a local APFS or HFS+ disk**, a `._x` is a file another system
  left, holding attributes: Skwir's, as on Linux, carried with its file
  and taken in by a copy. (Amended the same day: first decided as the
  system's there too, it was left behind by a rename and, a copy of its
  folder skipping it, lost by a move to another volume. A volume's word
  that it keeps attributes, `VOL_CAP_INT_EXTENDED_ATTR`, was not taken
  for it: the kernel falls back to `._` files where a FUSE program or a
  server refuses them, whatever the volume says.)
- **An SMB share keeping attributes as streams is the system's too**,
  as every volume but a local APFS or HFS+ disk: a `._x` another system
  left there is skipped by a folder copy and left behind by a rename,
  where on the Mac's disk it is carried. Chosen by the user (2026-11-29)
  over counting such a share native: macOS's SMB client may fall back to
  `._` files as a FUSE program does, which only a Mac can tell, and
  issue #19's failure there would cost every copy. Counting it native,
  a FUSE program never, waits for that check on a Mac.
- Tested on macOS on a FAT disk image `hdiutil` mounts and on the Mac's
  own disk (`crates/core/tests/macos_apple_double.rs`): compiled only
  here, run by the full workflow's macOS job.
