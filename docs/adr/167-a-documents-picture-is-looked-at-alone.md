# ADR-167: A document's picture is looked at alone

Status: accepted 2026-12-16; built 2026-12-16 for Markdown, HTML and
notebooks, on Linux, checked on Xvfb; amended the same day (5 to 9: a
diagram's menu, why one is not drawn, colors changed while one is open,
Mermaid files, what a screen reader hears).

## Context

- **A page's picture is as wide as its column.** A diagram drawn in a
  preview a third of the window wide has words a few pixels high: a
  flowchart of ten boxes cannot be read there, and the page has no zoom
  of its own (its zoom is the text's size). GitHub opens a diagram in a
  pane that zooms and pans; a picture of a page opens in a tab.
- **Skwir has a viewer for pictures already**: the preview's, which
  zooms, pans, fits and draws an SVG sharp at any scale, and the
  members of a container (an archive's file, a message's attachment)
  shown in it with the container kept above, given back as it was
  (`members::Parked`, the trail, Escape in `keymap::MEMBER`).
- **A picture of a page is not always a file.** One beside a Markdown
  file is; a notebook's is bytes in its JSON; a diagram is a drawing
  of a few lines of text, made for the page's colors.

## Decision

1. **A picture of a document opens as a member of it.** Each picture
   a page shows says what it opens as (`Block::opens`); a click on it,
   or its label among the links (Ctrl+Shift+O), asks the provider that
   showed the page to write that member out (`PreviewProvider::extract`)
   and shows it in the picture viewer, the document's name above it in
   the trail.
2. **The page is set aside whole** (`Parked::aside`), not shown beside
   the picture as an archive's listing is: the picture takes the panel.
   Escape, the bar's × or the document's name in the trail give the
   page back where it was, nothing read again; the picture holds the
   keyboard while shown.
3. **What a member is, the provider says.** A picture beside the
   document is its own file (`Member::own_file`), found as the page
   found it (`rich_preview::local_file`: never above the document's
   folder); a notebook's is written out as the notebook holds it; a
   diagram is drawn again alone (`diagram::standalone`), as an SVG in
   the colors the view asks, on the ground the page showed it on where
   that is not the page (a dark window's page is the viewer's ground
   too). It is drawn sharp at every zoom, as any SVG.
4. **Diagrams are named by their place** among the page's diagrams
   (`diagram::target`, from 0; "Diagram 3" from 1), a picture by its
   key: what a page read again finds whatever the page's bounds
   (`Bounds::WHOLE`, as members are found).

5. **A diagram has a menu** (right-click): Open Alone; Copy Picture,
   a PNG at twice its size on its ground (gpui's 0109 offers an image on
   Linux's clipboards); Copy Source; Save as PNG or SVG, written into the
   cache, then copied beside the document by a plan of one step, under
   "Diagram N" or a free name, undone as any copy; Show Source and Show
   Diagram, the drawing and its code swapped in place for as long as
   the file is shown.
6. **A diagram not drawn says why**, under its code, on one line: the
   first line its helper wrote of it (`Block::not_drawn`).
7. **Colors changed while a picture is looked at alone** draw it again
   from the page kept (`sibling`, asked again); the page, kept in the
   colors it was read in (`Parked::diagrams`, its own request's), is
   read again as it is given back, where it holds a diagram.
8. **A diagram's menu has a key**, the right button's: the Menu key or
   Shift+F10 in the preview labels what has a menu in view, and a label
   typed opens it under its diagram, its first item ready; in a history,
   they open the chosen commit's menu under its row. Shift with a label
   means what it means on every link (in a tab), never the menu: one
   meaning a key (the user's choice, 2026-12-16). A diagram copied or
   saved where its theme gives it no ground is put on the paper it was
   shown on: it leaves the window for a page of any color.
9. **A file holding one diagram** (`.mmd`, `.mermaid`: the type database
   has no type for them, so the name is what it goes by) is previewed as
   a page of it alone, with all a page's diagram has, and given a
   thumbnail in Mermaid's colors on white where nothing installed makes
   one. `.mmd` is also MultiMarkdown's name: such a file is shown as
   code with why it is not a diagram, as GitHub's own type list gives
   `.mmd` to Mermaid. A screen reader hears a document's picture as an
   image named by its alt text, a diagram by its `accTitle`, else its
   `accDescr`, else its front matter's title, else "Diagram".
   A diagram's menu opened from the keyboard hangs from it as other
   keyboard menus hang from their row (`MenuHost::Preview`).

## Consequences

- One viewer for every picture: its zoom, its Fit, its keys, its
  grounds, its Properties.
- A file changed since the page was shown may not hold the member: the
  viewer says "This picture is no longer in the document".
- Pictures of other documents (an EPUB's, a Word file's, an email's
  inline pictures) do not open yet: each provider says its pictures'
  members when it is asked to (`Block::opens` stays `None` until then).
