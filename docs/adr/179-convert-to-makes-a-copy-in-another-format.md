# ADR-179: Convert To makes a copy in another format

Status: accepted 2026-12-29, its author's (the user's word of 2026-12-28:
new ADRs accepted by their author, reviewed by the user after; the
choices are the user's of 2026-12-28, from issue 57 by snowballons:
pictures, documents and every route listed there, all in 0.12.0; what
the target holds kept, the location left out on request). Built in
stages, as `docs/PLAN.md` records.

## Context

- **Issue 57** asks for a way to turn a file into another format from
  its menu: a photograph into a JPEG, a WebP into a PNG, pictures into
  a PDF, a document into a PDF, a book into an EPUB.
- **Reduce Size** (ADR-112) is its sibling: a copy beside each file (or
  in `dest`), a step of a plan undone to the trash, made by Skwir's own
  engine in the print helper (`--shrink`), isolated as it is, the same
  on every system.
- **What Skwir reads already decodes most pictures** (the platform's
  `image` with its formats), draws SVG (resvg), writes PDFs (lopdf in
  the engine, krilla in the print helper), and runs the converters a
  desktop has where they are installed, isolated: ImageMagick for
  thumbnails (ADR-031), LibreOffice for office previews, Pandoc for
  documents' reading mode, the readers' workers for pages.

## Decision

1. **Convert To** is a submenu of a selection's menu (`registry::
   submenus::convert_to`, order 330, ADR-099's "make from it"), one item
   a format every selected file reaches, its own format left out: a
   selection of a PNG and a JPEG offers no PNG. Each file gets a copy
   beside it, or in `dest`, named as it is with the format's ending
   (`photo.webp` → `photo.png`); a name taken is a question as a copy's
   is (`op::Made`). Each copy is a step of a plan, undone to the trash.
   `convert.to` makes the plan for scripts and agents, with the format,
   the JPEG quality and whether the location stays; `convert.to_ask` is
   the menu's, the user's alone.
2. **A dialog only where something is chosen**: JPEG asks its quality
   (Best 95, High 90, Medium 80). Every other format converts at once,
   the user's single action, undoable. What a format cannot hold is said
   before, in JPEG's dialog, and after, in the plan's toast, for each
   file it applies to (`convert::Loss`): transparency put on white, only
   the first frame of an animation, 16 bits a sample made 8, a colour
   profile or metadata the format does not keep.
3. **What the copy keeps** is all the target holds: the pixels upright
   as shown (EXIF's orientation applied, the copy's set to 1), their
   depth, their transparency, the colour profile, EXIF and XMP. The
   location is kept unless Settings › Privacy › Converted copies says to
   leave it out (`convert.leave_location_out`, `location` for agents):
   then the EXIF's GPS fields are emptied in place, their values
   overwritten, and an XMP packet that holds a location is left out,
   which is said.
4. **Pictures by Skwir's own engine** (stage 1): `skwir-shrink`'s
   `convert`, run by the print helper's `--convert` mode, isolated as
   the helper is (`skwir_platform::convert_job`). It reads what the
   platform's `image` reads (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, TGA,
   the Netpbm formats, QOI) and SVG (drawn by resvg at its own size, at
   least 1024 pixels on its longer side), and writes PNG, JPEG
   (jpeg-encoder, as Reduce Size writes it), lossless WebP, TIFF, BMP
   and PDF: one page a picture, at its own resolution where it says one,
   96 dpi otherwise, a JPEG stored as it is (no generation lost), any
   other picture compressed without loss, its transparency a soft mask,
   its profile its colour space. Combining several pictures into one
   PDF is Print's (Save as PDF), not a conversion.
5. **Then the converters a desktop has**, each where it is installed,
   probed and run isolated, named in the menu where two reach a format:
   ImageMagick (stage 2: what Skwir's engine does not read, PSD
   flattened, camera raw, HEIC and AVIF where its build has them, JPEG
   XL), LibreOffice and Pandoc (stage 3: office documents and markup to
   PDF, DOCX, ODT, HTML, Markdown), the readers' workers (stage 3: a
   PDF's or a DjVu's pages as pictures, a folder of them), calibre's
   `ebook-convert` (stage 4: books), ffmpeg (stage 4: sound and films),
   and the system's own (stage 4: macOS's ImageIO, Windows' WIC, for
   what only they write). A format no route installed reaches is not
   offered; a gap of a system says so (`not_yet`).

## Consequences

- The print helper gains a mode; the engine's crate (named for Reduce
  Size) is Skwir's picture engine for both.
- A conversion never touches its file; a copy that fails says why for
  that file, the others made.
- The engine reads the formats the window shows (the platform's) and
  nothing else: a format only ImageMagick reads waits for stage 2.

## Rejected

- **ImageMagick for everything**: not installed on Windows or macOS by
  default, and a program reading files nobody vouched for; Skwir's
  engine covers the common pictures on every system.
- **A dialog for every conversion**: a lossless format has nothing to
  choose; what it cannot hold is said, not asked.
- **Converting in place**: a conversion is a copy; the file stays.
