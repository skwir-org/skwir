# ADR-178: A hit says where a search matched

Status: accepted 2026-12-29, its author's (the user's word of 2026-12-28:
new ADRs accepted by their author, reviewed by the user after; the
choices are the user's of 2026-12-27, from PR 69 by HibernalGlow, which
was closed for this).

## Context

- **A search for words in documents names the file, not the place.** A
  hit for `content:"gravel road"` in a 400-page PDF says nothing of
  where in it the words are: its preview opens at the first page.
- **PR 69** drew the matched page of a comic in the grid: an image
  extracted into the plugin's cache, a hook per row, the shell naming
  the plugin. The idea is the user's to keep; the way is not.
- **The text is read already.** A document's words reach a search as the
  text field (`keys::TEXT`, ADR-091), read by the plugin that previews
  its kind, its parts parted by a form feed: a PDF's pages
  (`index.pdf`), a presentation's slides, a Word or `OpenDocument`
  document's sections as the reading mode shows them, a book's chapters,
  a message's head and its body. A `content:` term is decided on that text, whether
  the search walked to the file or the index of contents named it
  (candidates are decided as the walk decides them).
- **What shows, sorts** (the user's rule of 2026-11-12): a fact a row
  says is a list column, a grid caption and an order alike.

## Decision

1. **Where it matched is noted as it matched**, at no read of its own:
   the search's `content:` term, decided on a text of several parts,
   notes the first part that holds a match and how many do, and the hit
   carries it (`keys::MATCHED`: the part, counted from one, the parts
   that match, and what a part is). A match across two parts, a text of
   one part (a plain file), a regex that matches only the whole text:
   nothing is noted. Nor by words left out (`-content:`), nor by the
   part of an OR that does not hold: only by what the hit holds by. A hit decided without its text (no `content:`
   term) carries nothing.
2. **What a part is** is said by the reader of the text, which alone
   knows (`FieldProvider::parts`, core's `fields::Part`: a page, a
   slide, a section, a chapter, a sheet), never told by a type list in
   the window. Parts that are no place a reader counts (a message's head
   and its body) are said to be none, and nothing is noted. A form feed
   of a part's own is written as a space (`fields::text_of`): PDFium
   gives one for a font's unmapped character 12 (the "fi" of old TeX
   documents), and each would count as a page.
3. **Shown as a detail**, "Matched": a list column, a grid caption and
   an order (`SortKey::Matched`, by the part), as every detail is.
   "Page 87", "Page 87 · 2 more": the words say the kind of part. It
   applies where the location says its hits note it (`Trail::matches`,
   the search's, for a query with a `content:` term not left out): the
   shell names no plugin and asks no query.
4. **Opened there**: a hit's preview of a document shown as pages (a
   page or a slide noted) opens at that page, the panel's and the
   reader's alike, once for each location it is come to in
   (`preview::match_to_open`): a preview kept from its folder or from
   another search goes to the hit's page before it is shown; come back to
   in the same search, it stays where the reader left it. A section, a
   chapter or a sheet is said, and the preview opens as ever.
5. **Left for later** (`docs/PLAN.md`): the page's own picture as the
   tile's thumbnail (a thumbnail of a part, the file and the page in its
   key, made by the providers that draw pages). A member of an archive as
   a part is built since (ADR-186).

## Consequences

- A search holds a little more of each hit that matched in a document's
  parts (three values); none of any other hit.
- Opening a PDF hit shows its first page that matched, not its first.
- A provider of the text field answers one more question, cheap and
  without reading: what its parts are.

## Rejected

- **PR 69's extracted images and its hook for rows on screen**: a file
  written for each hit, a plugin hook per row, the shell naming it.
- **Finding the page again for the rows on screen**: a second read of
  each hit's text, which the match already read.
- **Saying "part 3" of every document**: a section or a chapter counted
  from the reader's parts is not what a reader of the document counts;
  the reader says what its parts are, and the window says each its way.
