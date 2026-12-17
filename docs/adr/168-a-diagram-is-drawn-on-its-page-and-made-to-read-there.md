# ADR-168: A diagram is drawn on its page and made to read there

Status: accepted 2026-12-17 (the user's ask: diagrams nice whatever the
theme or conditions); built 2026-12-17 on every system (the helper is
pure Rust), checked on Linux, on Xvfb.

## Context

- **A light diagram stood on a white box.** Mermaid's light theme was
  laid on pure white, as GitHub lays it, on a page that is not white
  (an off-white, a desktop's own color): the box showed, and looked like
  a mistake beside a dark window's diagram, which stood on the page.
- **A diagram opened alone lost its page.** Drawn without a ground of
  its own (a dark window's Mermaid theme), it was shown on the picture
  viewer's light backdrop for what lets the page through: light words
  on light gray.
- **Mermaid's themes do not reach every kind of diagram.** C4 keeps a
  gray of its own for its relations' words and lines (1.5:1 on a dark
  page), a pie's white percentages sit on mid-tone slices, a Gantt's
  done task names its words `!important`. An author's `style` and
  `classDef` break the same way in any theme, and so can the window's
  colors. A list of theme variables mended kind by kind never ends.

## Decision

1. **A diagram is drawn on the page it is shown on**
   (`DiagramLook::page`), light or dark, Mermaid's themes or the
   window's colors. Only a diagram naming a theme of the other kind
   than the window (a light one in a dark window) is drawn on that
   theme's own ground, a card on the page. The helper chooses, as it
   alone reads the theme a diagram names, and says what it chose
   (`Drawn::ground`). Where it is shown, only a card is painted
   (`Vector::ground`): on the page the page shows through, a see-through
   one too (ADR-119). Once it leaves the window, opened alone, copied or
   saved, it is put on what it was shown on (`Vector::paper`), whatever
   the viewer's backdrop or the page it lands on. A thumbnail of a
   `.mmd` file is Mermaid's light theme on white
   (`DiagramLook::default`), the same in every window.
2. **What reads too faintly is made to read** (`skwir-mermaid-worker`,
   `legible`), once the diagram is laid out, in the fonts its words are
   drawn in: each word is read against what is painted behind it (the
   shapes beneath, the page), each line and arrow against what it runs
   over most, and each outline where its shape's fill does not tell the
   shape from what is around it (2:1). What falls under its floor,
   APCA's Lc 60 for words and WCAG's 3:1 for lines (1.4.11), has its
   lightness moved the least toward black or white that reaches the
   floor (aimed 5 % above it, for a drop shadow or a blended edge), as
   the eye sees it (OKLCH), its hue and chroma kept as far as the
   screen's colors reach: a near black lightens to a gray, never to the
   vivid color its hue would name in HSL. It is read as it is drawn: its
   paint made opaque, the groups above it still fading it. A line split
   between two grounds reads on each that a third of it runs over; one
   it only crosses is left out. An arrow's head reads as its line,
   judged by what draws it: its fill where seen, its edge then in the
   fill's color; its edge alone where it is hollow. A part is a marker's
   where it is drawn among the markers resvg draws just after a line
   that names a `marker` itself (an attribute or its style), never
   because it has no id: a label's box, a `use`'s copy, is none. Markers
   a line takes from a group or a style sheet, drawn before it
   (`paint-order`), or splitting it, are not found, and their heads left
   as drawn. What reads already is left as its theme or its author drew
   it.
3. **The colors are set where nothing outranks them**: in the SVG as
   resvg writes it out, each part holding its colors as attributes, the
   change in its own `style`. Mermaid's `!important` would outrank a
   change made in its own SVG. A part is found there by the id given it,
   and a copy resvg makes, which it names none of (a marker's, a
   `use`'s: Mermaid draws its labels so), by its place among the paths
   painted, and only while the paths written are as many as those
   painted. What would not read as XML is not handed on.
4. **A grid stays faint** (a part under a class naming a grid): lines
   to read values by, meant to stay behind what is read. Nothing else
   is told apart by kind of diagram.
5. **Drawn as Mermaid draws it by default** (amended 2026-12-17, after
   comparing the README of Mermaid's repository drawn by mermaid.js in
   its light and dark themes): in Mermaid's classic look, which a site
   names (`diagram::config`) and a diagram's own configuration may
   change. merman draws a dark theme's classes in its newer look, whose
   borders fade along a gradient and whose dividers, a gradient on a
   line of no height, are not drawn at all. And at the user's time, in
   the user's zone (ADR-017): merman's fixed clock, at the start of
   1970 in UTC, put a Gantt chart's today marker at its left edge, or
   across a chart counted in seconds. Skwir names the time now and its
   zone's offset then (`locale::now`), the helper reading no clock of
   its own, the rest still drawn alike each time. A fixed offset
   differs from Mermaid's zone only on a chart spanning a clock change,
   by an hour; a `.mmd` file's thumbnail, kept by the file's time,
   keeps the today of the day it was made. What then differs from
   mermaid.js is layout and what the pass changes: a light theme's
   yellow branch darker, and words where no color reaches the floor.
6. **Words are weighed as the eye reads them** (amended 2026-12-17):
   by APCA's lightness contrast (its draft 0.0.98G-4g), at Lc 60, the
   level it gives text read, not by WCAG 2's ratio, which takes dark
   words on a mid-tone for more legible than white ones: Mermaid's
   white on its Gantt bars (WCAG 2.95, Lc 61) read better than the dark
   the ratio asked for (WCAG 4.28, Lc 41). Lines stay at WCAG's 3:1,
   which no polarity misleads. Where neither black nor white reaches Lc
   60 on a ground, the word takes the better. A color is judged as it
   is drawn through the filters around it that change colors alone
   (`feComponentTransfer`, linear: Mermaid's timeline lightens its
   boxes and their words by a fifth); a blur or a shadow is not
   modelled. The window's own colors keep WCAG 2's ratios (`theme.rs`):
   there Skwir picks both colors, away from the mid-tones where the
   ratio misleads; a diagram's colors are its theme's or its author's.
7. **A diagram is centred in its column** (2026-12-17), a figure as
   GitHub, GitLab and Obsidian place one; a picture stays where the
   document puts it, and a diagram shown as its source reads from the
   start of its lines.
8. **More contrast, higher floors** (2026-12-17). Where the desktop
   asks for more contrast (GNOME's high contrast, macOS's "Increase
   contrast"), as the window's own colors rise from 4.5:1 to 7:1, a
   diagram's words are made to read at Lc 75, APCA's level for body
   text, and its lines at 4.5:1 (`DiagramLook::more_contrast`). A
   shape's fill keeps 2:1: it tells a shape apart and is read by no
   one.

## Consequences

- An author's colors are not always kept: a pale word on a pale fill,
  asked for, is drawn darker. The hue stays, so a red stays red.
- Mermaid's look moves a little where it read poorly: a light theme's
  yellow branch is drawn olive on a light page, a dark pie gets an edge.
- A diagram is checked whole as it is drawn: twelve kinds, in Mermaid's
  light and dark themes and in a site's faint colors, every word read
  against the pixels resvg draws behind it
  (`every_word_reads_on_the_page_whatever_colors_it`).
- Without fonts (none found), words are not laid out and the pass does
  nothing: a diagram is drawn as its theme draws it.
