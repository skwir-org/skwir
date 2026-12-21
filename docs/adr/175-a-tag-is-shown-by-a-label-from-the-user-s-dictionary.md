# ADR-175: A tag is shown by a label from the user's dictionary

Status: accepted 2026-12-21, on the user's answer (asked about issue 52:
yes to the plan, with several ways of showing a label, "we'll scrap it
if unpractical"). Not built yet. Follows ADR-139, 16 (a folder shown by
the name its system gives it, its name on disk kept as data).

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
2. **The dictionary is a file the user chooses**, in a setting of the
   `tags` plugin (`tags.labels`), empty by default: with none, nothing is
   read and everything is as before. Two formats:
   - CSV, `tag,translation` on each line, in UTF-8;
   - JSON, one object of `"tag": "translation"`.

   No dictionary comes with Skwir, and none is fetched.
3. **Core holds one table** (`skwir_core::tag_labels`), as it holds the
   folders' names (`folder_names`), because the UI and the `query` plugin
   both ask it. The `tags` plugin fills it and empties it when it is
   switched off. The file is read whole on a worker, in its remote's lane
   where it is on one, and swapped in at once. It is followed, and read
   again when it changes, with no restart.
4. **It is bounded.** A file past the bound on its size is refused, never
   cut short. A label is one line, its controls shown as a name's are;
   an empty one is no label.
5. **What cannot be read is said**, once, with the reason and the line
   where there is one: a file missing, too large, in no format above. A
   file that fails after one was read leaves the labels as they were.
6. **How a tag is looked up:**
   - its case ignored, as `same_tag` compares tags;
   - an underscore and a space alike, where the exact name has no label:
     programs write one tag both ways;
   - the whole tag first (`fate/grand_order` may be one entry, its slash
     no category to the dictionary), then its own name, and each of its
     categories alike;
   - a tag with no label is shown by its name.
7. **Data and drawing are two functions.** `tag_leaf` stays data's. What
   is drawn goes through the table, and a sentence names a tag with an
   argument of its own (`words::Tag`), said by its label in the window
   and by its raw name in English for agents, in data and in logs. So a
   message cannot give a label to a script by mistake.
8. **Three ways to show it** (`tags.shown`): the label (the default once
   there is a dictionary), the label with the tag after it, dimmed
   (`蓝发 · blue_hair`), or the tag. The tooltip always has the tag, and
   Properties and the tag editor show both. The second is a trial: it is
   taken out if it leaves a list's or a tile's tags too little room.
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
- **Other formats** (a CSV with named columns, an old one of three
  columns, a JSON of records): each needs a guess at which column is the
  translation. They convert to the two above in a line of script.
- **A `label` lookup in the query language**: a query saved or sent to
  someone would depend on the reader's dictionary.

## Consequences

- Every place that draws a tag is changed once; one that is missed shows
  the raw tag, never a wrong one.
- A dictionary of 100,000 tags costs memory while it is chosen, to be
  measured; with none, idle memory does not move.
- A screen reader hears the label, as the window shows it.
- The font of a label's script is made ready with the names of a folder
  (`skwir_core::glyphs`), or the first chips would be drawn late.
