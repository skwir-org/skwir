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
   (`Drawn::ground`): a diagram opened alone, copied or saved is on it,
   whatever the viewer's backdrop. A thumbnail of a `.mmd` file is
   Mermaid's light theme on white (`DiagramLook::default`), the same in
   every window.
2. **What reads too faintly is made to read** (`skwir-mermaid-worker`,
   `legible`), once the diagram is laid out, in the fonts its words are
   drawn in: each word is read against what is painted behind it (the
   shapes beneath, the page), each line and arrow against what it runs
   over most, and each outline where its shape's fill does not tell the
   shape from what is around it (2:1). What falls under WCAG's floor,
   4.5:1 for words (1.4.3) and 3:1 for lines (1.4.11), has its
   lightness moved the least toward black or white that reaches the
   floor (aimed 5 % above it, for a drop shadow or a blended edge), its
   hue and saturation kept. What reads already is left as its theme or
   its author drew it.
3. **The colors are set where nothing outranks them**: in the SVG as
   resvg writes it out, each part holding its colors as attributes, the
   change in its own `style`. Mermaid's `!important` would outrank a
   change made in its own SVG.
4. **A grid stays faint** (a part under a class naming a grid): lines
   to read values by, meant to stay behind what is read. Nothing else
   is told apart by kind of diagram.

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
