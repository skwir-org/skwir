# ADR-186: The tags of pages inside archives

Status: accepted 2027-01-02. What it finds and the word `page:` are the
user's choices of that day, on issue 91 (from HibernalGlow). It builds
what ADR-178 left for later: a member of an archive as a part.

## Context

- **A comic's pages have tags of their own.** TagSpaces keeps a file's
  tags beside it, in `.ts/page12.jpg.json`. A folder of tagged pictures
  packed as a comic keeps them, inside: nothing in Skwir read them there.
- **A search by tags names the archive, not the page.** ADR-178 says
  where the words of `content:` are in a document, and opens it there. A
  tag had no such place.
- **Opening an archive costs.** A tag of a file is read beside it; a tag
  of a page is read by a helper that lists the archive and unpacks what
  keeps the tags. A search for `#beach` in a library of 10,000 comics
  cannot open each.

## Decision

1. **A tag finds the files it found before.** `tag:beach` and `#beach`
   ask a file's own tags, and open no archive to decide. What they find is
   then asked its pages: where an archive found has a page with the tags
   the search asks, its row says the first ("Page 12 · 2 more") and its
   preview opens there. `#beach #sunset` says a page that has both, and
   nothing where none has.
2. **`page:` finds archives by the tags of their pages**, whatever the
   archive's own: `page:#beach`. It goes in front of a tag or a group of
   them in parentheses, and a group is asked of one page:
   `page:(#beach #sunset)` is a page with both, `page:#beach page:#sunset`
   a page with each, maybe not the same. `-page:#draft` leaves out the
   archives with a page tagged so, and keeps one that could not be read,
   as `-content:` does. It reads files, as `content:` does: it is asked
   after the terms that read none, of what they left; among those that
   read files, in the order written.
3. **A page is what the archive's reader counts.** In a comic, its
   pictures, in the order they are read in. In any other archive, its
   files, said by their name, since nobody counts those: the list of the
   archive opens at that file. The reader says which
   (`FieldProvider::parts`, `Part::Page` or `Part::File`), never a type
   list in the search.
4. **The store of tags says where it keeps them inside an archive, and
   reads what is there** (`notes::MemberNotes`): the plugin of comics knows
   no store, and a store knows no archive. TagSpaces is the first. A tag
   written in a page's name can be the second.
5. **Read once, kept** as a field of the file (`keys::PART_TAGS`), in a
   room of its own on disk (32 MiB), as a document's text is: an archive
   is opened again once it changed, or what its answer depends on did: the
   stores that are read, the order names are sorted in, the pictures read
   here (a HEIC page counts once its helper is installed). An archive that
   could not be read far enough to know (too long to list whole, more than
   128 MiB of tags) is not kept as having none: it is unread. One file of
   tags damaged says nothing, the others are read; of two files with one
   name, the tags are the last one's. Kept sealed or not at all of an
   encrypted volume, as any field (ADR-172).
6. **The pages of what a tag found are read after it is shown.** What is
   kept is told first, together. The others are read two at once at most,
   each archive a job of its own at the lowest priority, so that what the
   window waits for goes in between, and told as each is read. The search
   ends without waiting for them. None is read on a server: nobody
   asked for it. `page:` reads there, as `content:` does.
7. **The Matched column shows once something has a place to say**: a
   search by tags that found no such archive shows no empty column
   (`Listing::says_matches`). A search with `page:` or `content:` has it
   from the start, as before.

## Consequences

- Archives on the disk are opened by a search for tags that finds them: in
  the background, and once.
- A preview opened before its archive's pages were read stays where it is:
  the page is not turned under the reader.
- Two words that look alike ask two things: `#beach` the file, `page:#beach`
  a page of it. The guide says so, and that in an archive that is no comic
  a page is a file.

## Left for later

- Tags written in the names of the files inside (`page12[beach].jpg`).
- A tag's place in the sidebar saying the page.
- The words of files inside archives (`content:`).
- The page's picture as the tile's thumbnail (ADR-178, 5).

## Rejected

- **A tag that finds an archive by its pages too**, with no word of its
  own: every search for a tag would open every archive below the folder,
  and a comic with one page tagged `draft` would be a draft.
- **`page-tag:`**: a word for one test only, where `page:` in front of a
  group says what no list of words could: the same page.
- **An index of pages' tags**: the files found are few, and what was read
  is kept.
