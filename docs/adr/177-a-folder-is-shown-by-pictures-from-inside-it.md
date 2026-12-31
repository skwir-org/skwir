# ADR-177: A folder is shown by pictures from inside it

Status: accepted 2026-12-28, its author's (the user's word of the same day:
new ADRs accepted by their author, reviewed by the user after; the
choices are the user's of 2026-12-27, from PR 67 by HibernalGlow, which
was closed for this). Amended 2026-12-31 (the user's choice among
looks drawn for them): a cover framed, the folder's icon small in its
corner, was taken for a picture file at a glance; the folder's icon is
now drawn whole, its pictures on its front (decisions 2.3, 3, 4).

## Context

- **A folder of pictures looks like every other folder.** Its icon says
  nothing of what it holds; Dolphin and Windows' Explorer draw pictures
  from inside, Finder, Files, Nemo and Thunar do not by themselves.
- **PR 67** drew covers in the grid: a hook asked for the rows on
  screen, the grid kept the covers, folders were read with
  `std::fs::read_dir`, pictures told by a list of extensions. Each of
  those breaks a rule (no plugin hook per row, the shell names no
  plugin, the filesystem through core's seams, types from the
  database).
- **A file's picture has its pipeline already** (`thumbs.rs`): asked by
  the window for what is on screen, made on workers in a remote's lane,
  kept in memory and in Skwir's cache by the file's identity and time,
  cancelled when scrolled away, sealed on an encrypted volume
  (ADR-172). `Thumbnails::made_now` makes a picture through every
  provider from a worker.
- **A folder already has a file that stands for it** in the preview
  (`ui.folder_preview_names`: a README, `cover.*`, `folder.*`).
- **Dolphin's lesson** (its bug 399966): four pictures in a small tile
  are noise.

## Decision

1. **A folder's cover is its thumbnail**, asked as a file's is: a
   request for the folder, keyed by its identity, its modification time
   and the size asked, and typed `inode/directory;covers=N`
   (`Thumbnails::folder_type`, core's): `N` is the version of what
   covers are made of, which a change of the setting or of the names
   below moves (`Thumbnails::covers_changed`), so a cover made before is
   never drawn again. A provider of the thumbnails plugin makes it
   (`covers`, Generate), on a worker, listing the folder once and having
   the pictures it chose made by every provider (`made_now`), which keep
   them as any file's; the window asks a folder's as a file's
   (`Shell::thumb_or_cover`) and draws its icon where no provider takes
   it, and while it is on its way. A package is not a folder here
   (ADR-158): it is shown as the file it is.
2. **What it shows**, the first that gives one:
   1. an icon the folder has of its own (`keys::ICON`, ADR-156: a
      `.directory`'s, a theme's icon or a picture the user chose) is
      kept: no cover is asked for it (macOS's and Windows' own icons
      are ADR-156's to read, not yet);
   2. its **cover**: the first picture it holds of a name
      `ui.folder_preview_names` lists (one list, the preview's, its
      matcher moved to core as two owners read it, `stand_ins`), a link
      to one included, whose picture a provider makes: `cover.jpg`,
      `folder.png`; a README is no picture, and passed over;
   3. **pictures from inside**: the first files by the collation whose
      type the database calls a picture (`mime::Kind::Image`), hidden
      ones and links left out: three, behind its cover where it has
      one; fewer than three are shown as one (amended 2026-12-31, where
      it was one at 128 px and four as quarters above);
   4. where it holds folders alone, the same from its first folder by
      the collation, one level down;
   5. else nothing: the folder's icon.
3. **One setting**, the thumbnails plugin's, `thumbnails.folder_covers`
   ("Folders"), a choice: Pictures from inside (the default), Its cover
   only, Its icon. On its icon, the provider takes no folder. Under
   Pictures from inside, a second, `thumbnails.folder_cover_layout`
   ("Pictures on folders"): Pile (the default), Fan, One (amended
   2026-12-31); its cover only is always one.
4. **The look** (amended 2026-12-31). A folder with a cover is drawn as
   one without, its icon whole at its size and place, and its pictures
   lie on its front as prints: each cut to 3:2 from its middle, in a
   thin white border, a soft shadow under it. Pile lays the first on two
   more, each a step up and right; Fan holds it in front of two more
   leaning 6° out to either side; One shows it alone. The provider makes
   the prints alone, laid out on a clear ground of 3:2 (`laid_out`,
   turned there, as gpui turns no picture); the grid draws the icon, then
   the cover over its front: 64 % of the icon's side wide, its bottom
   12 % above the icon's (`covered`), where icon themes draw a folder's
   front (checked with Papirus, Adwaita and Breeze). Never on a backdrop
   (`backdrop::behind`): it lies on the icon, not on the window's
   ground. `ui.grid_fill` no longer touches a cover. The silhouette is a
   folder's, so a folder is never taken for a picture file, which a
   picture framed with the folder's icon small in its corner was, as
   first built.
5. **Freshness:** the folder's modification time moves when a name in
   it comes, goes or is renamed, and makes its cover again once the
   folder above reads its row again. No watch of the folder above tells
   that (inotify, `FSEvents`): a plan of Skwir's that works in a folder
   has its row read again in each listed folder holding it (amended
   2026-12-30, from the review); a change by another program, or a
   picture changed in place, is seen when the folder above is refreshed
   (F5) or listed again.
6. **On a remote** a cover is made only where the remote's thumbnails
   are Always (`docs/invariants/remote.md`): it lists a folder and reads
   up to four files, more than one small file.
7. **Kept in memory alone:** the desktop's shared cache keeps the
   pictures of files by their URI, which another program reads; a
   folder's is neither written there nor looked for, and on a Mac and
   Windows not in Skwir's own either, alike: a cover is made again in
   each run from its pictures' thumbnails, which are kept.

## Consequences

- The grid draws covers; the list, the columns and the board keep
  their icons (a row's 16 px, a card's 36, tell nothing).
- Each folder on screen costs a listing and up to three thumbnails
  once, laid out on a worker, then a lookup by key, as a file does.
- Settings: two new choices, their words in the seven catalogs.
- A folder's own icon, where ADR-156 reads one, wins over its cover;
  where it reads none yet (macOS, Windows) a cover may stand for a
  folder whose icon the system shows otherwise.

## Rejected

- **A cover framed, the folder's icon small in its corner** (as first
  built, 2026-12-28): at a glance a picture file. Drawn for the user
  beside it on 2026-12-31: pictures rising from behind the folder (the
  top of each hidden), laid at its bottom edge (the folder's outline lost
  where they are large), a picture cut to a folder's outline (Skwir's
  own folder beside the theme's), the drag's fan with a large badge
  (still a picture with a mark).

- **PR 67's hook for rows on screen** and covers kept in the grid: a
  plugin hook per row, and the window holding what the pipeline keeps.
- **Four requests drawn together in the grid** (the tag places' mosaic):
  four keys and four images kept for each folder, and the folder's own
  freshness lost.
- **Writing covers to the desktop's cache**, or the folder's own
  `.directory` or `desktop.ini`: Skwir writes nothing it was not asked
  to.
