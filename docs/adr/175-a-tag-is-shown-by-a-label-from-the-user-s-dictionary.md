# ADR-175: A tag is shown by a label from the user's dictionaries

Status: accepted 2026-12-21, on the user's answer (asked about issue 52:
yes to the plan, with several ways of showing a label, "we'll scrap it
if unpractical"). Built the same day. Follows ADR-139, 16 (a folder shown by
the name its system gives it, its name on disk kept as data). Amended by
ADR-182 (2026-12-31): after the user's dictionaries, Skwir itself says the
seven tags named after colors in the window's language, but on a Mac, whose
Finder names them.

## Context

- **Tags are often in a language their reader does not speak.** Programs
  that tag pictures by themselves write English words (`blue_hair`,
  `school_uniform`). The interface is translated (ADR-139); a tag is the
  user's data and is said as written.
- **Renaming the tags is no answer.** It rewrites every file, breaks what
  other programs know them by, and serves one language only.
- **Dictionaries exist**: files of `tag,translation` lines, some of
  100,000 tags and more, made by communities, of uneven quality.
- **A plugin from outside cannot do it**: it has no hook where a tag is
  drawn, and none is wanted there (no plugin hook per row).
- **A tag's short name is one function for two uses.** `tag_leaf` gives
  `Paris` for `Places/France/Paris` to what draws it and to what writes
  it (a folder exported, a tag moved into another category, a sidecar's
  keywords). A label put there would be written to files.

## Decision

1. **The tag stays the data; the label is only drawn.** Files, plans, a
   query's text, the index, exports, settings, the clipboard, agents,
   scripts and logs have the raw tag. Skwir never writes a label and
   never changes the dictionary.
2. **The dictionaries are files the user chooses**, an ordered list in a
   setting of the `tags` plugin (`tags.labels`), empty by default: with
   none, nothing is read and everything is as before. Of a tag several
   have, the first in the list names it (the user, 2026-12-21): a small
   file of one's own corrections stands above a large one of a
   community's, which is replaced without losing them. It is edited as
   every list in the settings is, and reordered by dragging or by keys.
   Two formats, in UTF-8:
   - CSV: `tag,translation` on each line, or, under a first line that
     names its columns, any others beside them;
   - JSON: one object of `"tag": "translation"`, or a list of records.

   A column or a record's field names the tag `tag` or `name`, and its
   translation `translation`, `label` or `description` (what the
   programs that tag pictures and their sites export). A column is never
   guessed: a file of more than two with no such line is refused, its
   line said. Danbooru's own list is `tag,category,count,aliases`, and
   read as pairs would call every tag by a number.

   No dictionary comes with Skwir, and none is fetched.
3. **Core holds one table** (`skwir_core::tag_labels`), as it holds the
   folders' names (`folder_names`), because the UI and the `query` plugin
   both ask it. The `tags` plugin fills it and empties it when it is
   switched off. Each file is read whole on a worker, in its remote's
   lane where it is on one, followed, and read again when it changes,
   with no restart. Those on this machine read together are swapped in
   together, once the last is read; one on a server is as it is read, so
   that a server that stopped answering holds back no other's labels.
4. **They are bounded.** A file past 32 MiB is refused, never cut short;
   of files past 64 MiB together, the first ones of the list are used and
   the others said, each read again once those before it leave it room. A label is one line, its controls shown as a name's are;
   an empty one is no label.
5. **What cannot be read is said**, once, with the reason and the line
   where there is one: a file missing, too large, in no format above. A
   file that fails keeps the labels it had, and the others theirs; one
   taken off the list takes its labels with it.
6. **How a tag is looked up:**
   - its case ignored, as `same_tag` compares tags;
   - an underscore and a space alike: programs write one tag both ways.
     Of a tag there twice so, the first line of the first file counts,
     however each spells it: a correction written `blue hair` stands
     above a community's `blue_hair`;
   - the whole tag first (`fate/grand_order` may be one entry, its slash
     no category to the dictionary), whichever file has it, then its own
     name, and each of its categories alike: an entry of the whole tag in
     the last file comes before one of its own name in the first;
   - a tag with no label is shown by its name.
7. **Data and drawing are two functions.** `tag_leaf` stays data's. What
   is drawn goes through the table, and a sentence names a tag with an
   argument of its own (`words::Tag`), said by its label where the window
   draws it (`Words::say`) and by its raw name everywhere else: English
   for agents, data, logs, and words said plainly, which leave the window
   as text. So a message cannot give a label to a script by mistake. A
   tag's place carries its label beside its name (`keys::PLACE_LABEL`),
   drawn and filtered by (`Entry::drawn_name`), never its name.
8. **Three ways to show it** (`tags.shown`): the label (the default once
   there is a dictionary), the label with the tag after it, dimmed
   (`蓝发 · blue_hair`), or the tag. The tooltip always has the tag, and
   Properties and the tag editor show both. The second was a trial, kept
   on the user's answer once seen in the window. Where an entry's tags do
   not all fit with both, the labels stand alone before any tag becomes a
   dot (`ChipStrip::or_shorter`).
9. **What names the tag itself shows the tag**: the field that renames
   it, the plans and questions that rename, merge or remove it
   everywhere. They act on the word written in files.
10. **Finding a tag takes both.** Typing `蓝发` in the tag editor or
    after `tag:` or `#` offers `blue_hair`, matched as names already are
    there; choosing it writes the tag. The editor offers to make a new
    tag of the word typed only below the tags so labelled. The query
    language is not translated: `tag:蓝发` written in a query is the tag
    of that name.
11. **Two tags may have one label**, and a label may be another tag's
    name. Wherever tags are chosen from a list, one whose label is not
    its alone there shows its raw name too, in every mode. A tag's own
    name comes before a label when a word typed is both.
12. **A tag's color is its own**, from its raw name or the user's choice:
    a dictionary changes no color.
13. **Tags are ordered by their raw names**, among a file's tags, in the
    sidebar and in a sort or a group by tag. Unlike a folder's name, a
    label can change while Skwir runs, and every order kept would have to
    be made again. A list of tags therefore stands in the same order in
    all three modes.

## Alternatives

- **A label for each tag, typed in Skwir.** It suits a few tags, not a
  vocabulary; a dictionary file does both.
- **Labels in the files** (another keyword, a language alternative): the
  formats Skwir writes hold keywords as plain lists, and it would write
  to every file for a display choice.
- **Other formats** (a CSV of three or four columns with no names):
  each needs a guess at which column is the translation. A first line
  naming them is one line to add.
- **A `label` lookup in the query language**: a query saved or sent to
  someone would depend on the reader's dictionary.

## Consequences

- Every place that draws a tag is changed once; one that is missed shows
  the raw tag, never a wrong one.
- A dictionary of 100,000 tags costs memory while it is chosen, to be
  measured; with none, idle memory does not move.
- A dictionary whose folder is not there when the list is read is said
  missing, and is not followed once the folder appears: it is read as the
  list changes, or as Skwir starts again.
- A screen reader hears the label, as the window shows it.
- The font of a label's script is made ready with the names of a folder
  (`skwir_core::glyphs`), or the first chips would be drawn late.
