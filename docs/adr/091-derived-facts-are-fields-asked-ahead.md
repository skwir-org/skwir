# ADR-091: Derived facts are fields asked ahead of time: core's text field and the index plugin

Status: accepted, 2026-10-26, the user's choice
(`docs/indexing-and-ai.md`). Not built.
Builds on ADR-023 (fields read on demand) and ADR-009's bounds; ADR-023's
status line names it. Brought up to date 2026-12-01, the user's choice:
the text is a field of core's that each reader answers for its own
types (plugins never call each other, and the documents plugin's
readers are its own), read from what the harvest held once (ADR-101);
the plugin is `index` (was `extract`). Built on Linux the same day:
`keys::TEXT` and `keys::HASH`, a key's fallback, `read_held`,
`Fields::teach` and `set_room`; the index plugin's text of text files
and PDFs and its hash; the documents, books, email, tables and djvu
plugins' texts; `index.phash` 2026-12-08, from the smallest thumbnail
made on the field's worker. Not built: a preview teaching the text it
read (each holds one part at a time), the checksums plugin teaching the
hash, `index.ocr`, `index.transcript`, `index.facts`; a reader takes
files by type where its preview did (documents by extension).

## Context

- ADR-023 reads a costly fact only when something asks, keeps the answer
  by file identity and version in memory and in the cache, and never
  per row or per frame. The first field was a picture's position.
- An index of content needs the same facts for every file in scope, in
  bulk: text, a hash, a perceptual hash, OCR, a transcript. Phase 7's
  plan named an `extract` provider "cached by content hash, using
  installed tools where present", shared by search, previews and later
  embeddings.
- The previews already read every one of these: the reader helpers give
  a page's text, the documents plugin reads Word and OpenDocument or
  asks Pandoc, EPUB and email are read for their structure, the
  thumbnail service decodes every picture shown. Reading them a second
  way would be a second set of bugs and bounds.
- A copy, a move across volumes or a rename gives a file a new identity
  or version; its text is the same.
- Since 2026-10-29 a preview holds what it read of its file once
  (`preview::Held`, ADR-101: the head always, the whole up to
  `preview::WHOLE`, 16 MiB, the ends past it) and every provider reads
  that, never the path; what a reader parses whole is bounded
  (`skwir_platform::inspection::limits`: 2 MiB of Markdown, tables or
  structured code, 16 MiB of a binary input). PDFs are read by the
  platform (`skwir_platform::document`, the reader helpers); office
  files, books, email and DjVu by plugins of the Documents group.
- A field's providers are found by the key and the name
  (`FieldProvider::accepts`): a key may have several, the first that
  accepts answering. The checksums plugin computes a file's BLAKE3 for
  Properties (ADR-058).

## Decision

1. **The text is core's field, `keys::TEXT`** (bounded, with its parts'
   offsets: pages, chapters, sheets), answered by each reader for its
   own types: the `index` plugin for a text file (its bytes as
   `content:` reads them) and for what the platform reads (a PDF's text
   layer through `skwir_platform::document`); the documents plugin for
   office files and RTF; books for EPUB, FB2 and MOBI; email for a
   message; djvu for a DjVu's hidden text. A reader plugin turned off
   withdraws its answers, and its files are unread, counted, scanned.
   `Fields` picks a key's provider by the file's type once several
   answer it (`mime::of_request`, ADR-037), never by an extension list.
2. **The `index` plugin's own fields:** `keys::HASH` (BLAKE3, core's
   too: the checksums plugin teaches it when it computes one, so
   Properties' checksum and the index never read a file twice for it),
   `index.phash` (a 64-bit perceptual hash), `index.ocr`,
   `index.transcript` and `index.facts` (EXIF, media facts, page
   counts). The harvest (ADR-089) asks them through `Fields::get_all`
   for every file in scope, so an index is fields asked ahead of time;
   on demand, the same answers serve Properties, a search's last term
   and agents (`index.text {entries}`, bounded and redacted as any
   answer).
3. **One read per file per version.** The harvest holds what it reads
   of a file once (`preview::Held`) and hands it to every provider it
   asks (`FieldProvider::read_held`, which reads the path by default),
   so a document's text and its hash come from the same bytes. The
   readers are the previews', under their quick bounds
   (`preview::WHOLE`, `inspection::limits`); a picture is read through
   the thumbnail service, never the original; sound through the media
   helper decoded to PCM in a scratch file. What the index holds is what the preview shows. A
   special file, a link's own entry, a file past `index.max_mb` (16 by
   default, `preview::WHOLE`) or a private file is never read here.
4. **Two keys.** Answers are kept by identity and version as every field
   is; the `index` namespace also maps a content hash to the version
   whose facts are kept (`by-hash/`), so a file met again under another
   identity reuses them. The hash is computed in the same read, only
   when the file was held whole.
5. **Learned from looking.** A preview that read a document's text, or
   a thumbnail the service decoded, hands what it has to
   `Fields::teach(key, identity, value)`, a core seam that keeps the
   value as the registered provider's answer at its current version and
   drops it when no provider answers the key. The index grows from what
   the user looks at with background indexing off; plugins stay
   independent, talking through core-owned keys.
6. **A failed read is retryable, never an empty answer** (ADR-023's
   rule, skwird's rule): counted as unread under its root with the
   reason, tried again at the next reconcile.
7. **OCR and speech are off by default**, each a setting
   (`index.read_pictures`, `index.transcribe`), answered through
   `Models` (ADR-093) when on and a provider offers the task; the
   system's own OCR and speech first.

## Consequences

- `content:` can match documents (ADR-090); vectors have text to embed
  (ADR-094); cleaners have hashes (ADR-095); Properties gains "In the
  index: read 14:02, 1,230 words, 12 pages".
- The fields' on-disk room becomes a cap per provider; `index.mb` is
  the index plugin's, and over it the provider answers on demand but the
  harvest stops learning (ADR-092).
- A new derived fact is a new key on a provider, no core change; a
  reader fixed for the preview is fixed for the index. A new kind of
  document is read for the index by the plugin that previews it.
- New in core: `keys::TEXT` and `keys::HASH`, a key's providers chosen
  by type, `FieldProvider::read_held`, and `Fields::teach`, whose test
  is a preview's text found in the cache by the harvest without a read.
- Budget `extract_text_us` (a thousand text files through
  `Fields::get_all`), and PDFs made by the bench for the documents'
  path.
