# ADR-182: Tags ready in the menu, one press each

Status: accepted 2026-12-31, amended in review. Proposed the same day by a
contributor (a Mac's ready tags in the files' menu, with colors by
default), with what builds it. Follows ADR-027 (where notes are kept),
ADR-099 (a setting on one row of a menu) and ADR-175 (a tag shown by a
label); amends ADR-099's decision 8 and ADR-175's decision 2 ("no
dictionary comes with Skwir").

## Context

- **Giving a tag took four gestures**: the menu, its Tags submenu, Edit
  Tags…, a word typed. A check in the submenu was a gesture less, for a
  tag the files had already or the user had pinned. Someone who never made
  a tag had nothing to press.
- **A Mac has seven tags from the start**, named after their colors, as a
  row of dots in the Finder's menu.
- **A Finder tag is a name and a digit for its color.** The name is
  written in the language the Mac was in as it was set up (`Red`,
  `Rouge`), so a file tagged Red on one Mac has another tag than one
  tagged Rouge on another. Dolphin and `user.xdg.tags` keep the name
  alone.
- **Skwir's palette had no gray**: a Finder's gray tag drew in the color
  of its name's letters.

## Decision

1. **One row of dots in the files' menu itself**, over the Tags submenu
   (5xx): a dot a tag, a press gives it to every file selected, a second
   takes it, the menu open for the next. Each is one of `tags.toggle`'s
   checks, the submenu's own command: undone, exclusive categories and all
   as any edit of tags. The submenu stays the place for every other tag.
   There is no row in the Trash, whose files are put back or deleted.
2. **The tags ready are the pinned ones, then the seven colors**
   (`tags.ready`: both, the pinned ones, the colors, or none, which takes
   the row away), ten at most. The pins are the user's list already, with
   their order and their colors; a second list of favorites would be
   another place to keep in step. A color pinned stands where it is
   pinned.
   - **A tag the user already has is written as they spell it**, whichever
     of the seven it is: as the files selected do (the first of them where
     they differ), else as it is pinned, else as Skwir knows it; by the
     name below only where there is none of these. Tags ignore case, other
     programs may not: `blue` on one file and `Blue` given to the next
     would be two tags there. Each file keeps its own spelling. The
     spelling may be learned while the menu is open: the dot and the check
     are one check by what they are (`MenuItem::same`), not by what they
     run.
   - `F1` offers Toggle Tag for each tag pinned, and for a color ready only
     once a file has it: seven actions nobody asked for would crowd it.
3. **On Linux and Windows, the seven are stored by their English names**
   (`Red`, `Orange`, `Yellow`, `Green`, `Blue`, `Purple`, `Gray`), in every
   language: one tag whatever language wrote it, the very tags of a Mac in
   English, and a word Dolphin shows and finds. They are shown in the window's language
   by the table that shows any tag by a label (ADR-175), after the user's
   dictionaries, so the chips, the sidebar, Properties, the editor and the
   menu agree. Only the whole tag has that label: `Wine/Red` is the user's
   own. In English there is none.
   - The tag editor offers the tags ready before any file has one, so
     `Rouge` typed there gives `Red`, and makes no second tag. A search and
     the address field are told only of the tags files have or the user
     pinned: a tag no file has finds nothing, and "red" typed there is a
     word like another.
   - A Mac in French has a tag `Rouge` of its own. It is another tag, as
     on the Mac beside it in English; nothing merges the two unasked, and
     renaming one to the other does (`tags.rename`). Where a menu shows
     both, `Red` says its own name beside its label.

   **On a Mac, the seven are the Finder's own, by the names it shows them
   by**: `Rouge` where it speaks French, or what the user renamed it to
   there (`skwir_platform::finder_tags`, AppKit's file labels, in the order
   of their digits, asked once as Skwir starts). A press gives the tag the
   Finder's own menu gives, and no label is needed over it, nor put: what
   is typed in the editor is the tag typed. Where the system does not name
   all seven, English, as elsewhere.
   - A file there may have an English `Red` (from a Mac in English, from
     Linux, from Skwir). It is the user's own tag and stays so: shown as
     `Red`, in the submenu, in the sidebar where it is pinned, never
     counted by the dot of `Rouge` nor renamed.
   - The names are those AppKit says to Skwir, in the languages Skwir's
     bundle declares: where the Mac speaks another, they may be English,
     and so the tags. To be seen on a real Mac.
4. **A tag named after a Finder color is written in it** where a Finder's
   list is written (macOS, a `._` file): `Red` with the digit 6, and on a
   Mac the Finder's own name with its own digit (`Rouge`, 6). One the file
   has already keeps the digit it has.
5. **Gray is the palette's ninth color**, the Finder's seventh. A tag
   without a color never gets it from the letters of its name, which still
   pick among the first eight. What changes color is what is gray by
   itself, where the user chose no color for it: a tag named `gray`, in any
   case, which had the color of its letters; a tag a Finder made gray (the
   digit 1, `Gris`), which was drawn so too; and one TagSpaces colors with
   that very gray (`#757575`). No other tag of anyone's did. A
   history's lanes and a diagram's parts keep the eight with a hue.
6. **A dot is told by more than its color**: the first letter of its tag,
   as it is drawn, and where others in the row begin with it, a second that
   tells it from them: `Ge` and `Ga` for Green and Gray, `Ve` and `Vi` for
   Vert and Violet. Two of the seven begin alike in every language Skwir
   speaks but Chinese, red and green among them in Portuguese. In place of
   the letters, a check where all the files have it, a dash where some do, an outline
   where it is not known. Pointing at one, or reaching it with the keys,
   says what a press does ("Add Tag “Red”") in the room of the row under
   it, as the Finder does, so the menu never changes size. To a screen
   reader it is a check box named by its tag.
7. **What is not known is said so** (`registry::Check::Unknown`). A menu
   answers from memory: what the listing knows of every file selected,
   however many (past five thousand they are counted on a worker, a slice
   at a time, and the menu fills in). Of the others the first thousand are read on a worker, a
   folder's together, and the open menu fills in; the rest are known once
   the listing reads them. Until then a tag no file read has is not known,
   never off; nor is it off where a file could not be read. What is read
   for a menu is held, and goes on being read, while it is open, no longer.
8. **A press shows at once and stands until the files were read again.**
   What was read before it never turns the dot back. Once its plan ends,
   done, stopped or refused, and what follows plans was told what it
   changed, the source is asked, and says that it still reads
   (`menu_answer_so_far`) or what is so (a tag that took another's place in
   a category holding one, a file that could not be written). So the press
   stands whichever of the two is seen first, and none stands for good. The
   files a plan was asked of are all read then, past the thousand too: the
   next press takes back what the first gave, whatever the selection.

## Alternatives

- **The names in the reader's language everywhere**, as macOS does: a
  file tagged `Rouge` on one computer and `Red` on another would be two
  tags, and changing Skwir's language would leave the old ones behind. On a
  Mac that is so already, by the Finder's doing: there Skwir gives its
  tags.
- **English names on a Mac too** (as first built): on one in French, a dot
  shown as `Rouge` wrote `Red` beside the Finder's own `Rouge`, and
  `Rouge` typed in the editor gave `Red`.
- **The listing asked to read the files** (`hydrate`) in place of a read
  of the menu's own: it cannot be taken back when the menu closes, and does
  not say when it has read what a plan just wrote, which a press waits for.
- **Pins made for the user** (the seven pinned at the first start): the
  sidebar would fill with tags no file has, and removing them from it
  would take them from the menu.
- **A color with no tag**, a property of the file: no other program would
  read it.
- **Keys of their own** (the Finder's Ctrl+1 to 7): Skwir's Ctrl+1 to 3
  choose the view. Each tag pinned, and each color a file has, is offered
  as an action to bind instead.

## Consequences

- A plugin may offer a row like it (`MenuItem::in_row`); the shell names
  no plugin for it.
- A user with a tag `Red` of their own sees it as `Rouge` in French, but
  on a Mac. Translated tags › Tag shows every tag as written.
- A home shared by a Mac in French and a Linux machine has `Rouge` from the
  one and `Red` from the other: renaming one to the other makes them one.
