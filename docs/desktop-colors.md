# Desktop colors

Status: version 1, 2026-12-18, agreed with Mandara (issue #47), which
writes it from its 0.56.0. Skwir reads it from 0.10.0 (ADR-071, amended
that day).

A desktop shell that computes its own colors (from a theme, from the
wallpaper) can hand them to every application by writing one small file.
An application that reads it wears the desktop's colors, follows the file
as it is written again, and changes nothing else on the system: no
toolkit's settings, no other application's look.

The file is the desktop's, not any one application's. It names roles
every application has (a ground, the text on it, an accent, borders,
outcomes), never one application's parts, so a shell writes it once for
all its readers, and an application reads one file whatever the desktop.
Toolkits' own files (a GTK sheet, a Qt color scheme) stay as they are:
this file is for colors a shell computes itself, read by applications
that draw their own controls.

The words below are the format's. "Must", "should" and "may" are said
of the writer (the desktop) and the reader (an application).

## Where

```
$XDG_RUNTIME_DIR/desktop-colors.toml
```

- **In the session's runtime folder**, so the file lasts as long as the
  session. The desktop writes it when it starts and whenever its colors
  change. A file left by a desktop the user no longer runs is gone at
  the next login, and is never read under another desktop.
- Where `XDG_RUNTIME_DIR` is not set, the desktop writes nothing and
  readers read nothing.
- **Written whole:** the desktop writes a temporary file in the same
  folder, then renames it over this one, so a reader never sees half a
  file. Readers should read it again each time it is put in place.
- The desktop may remove it when it quits. Readers then go back to what
  they read before.

## The file

TOML, UTF-8, at most 64 KiB.

```toml
version = 1
name = "Mandara"

[dark]
background = "#16131a"
chrome = "#1d1a22"
text = "#e8e1ea"
text_muted = "#cbc3cf"
border = "#4a4450"
accent = "#d4bbff"
accent_text = "#3b2463"
error = "#ff8a80"
warning = "#ffc66d"
success = "#7bd88f"

[light]
background = "#fdf8fd"
chrome = "#f3edf5"
text = "#1d1a20"
accent = "#6b4fa0"
```

### Top level

| Key | | |
|---|---|---|
| `version` | required | `1`. A reader does not read a version it does not know. |
| `name` | required | The desktop's name, at most 40 characters, for a reader to say where its colors come from ("Automatic (Mandara)"). A name, not translated. |
| `light`, `dark` | one at least | The colors of each look. |

**The looks.** With both tables, a reader wears the one of the look it
is in: the desktop's light or dark preference (the portal's
`color-scheme`), or the look its user chose in it. With one table, that
look is the desktop's now; a desktop that computes one look at a time
writes that one, and writes the file again when the look changes. The
desktop should keep the portal's preference in step with the file. A
table's name is the look: a table whose `background` is lighter than its
`text` under `dark`, or darker under `light`, is not read.

### Colors

Each color is a string `"#rrggbb"`, hexadecimal, either case. A color
written `"#rrggbbaa"` is read too, its alpha ignored: the colors are
opaque, and a reader lets what is behind its window through only where
its user asks.

| Key | | Role |
|---|---|---|
| `background` | required | The ground of what is read and worked on: a document, a list of files, a terminal. |
| `text` | required | Text on `background`. |
| `accent` | required | The desktop's accent: what is chosen, focused or active, links. |
| `chrome` | | The window's chrome: its bars, the frame around its content. |
| `sidebar` | | A sidebar's ground, where it differs from `chrome`. |
| `text_muted` | | Text that matters less: captions, counts, hints. |
| `border` | | A line drawn to be seen: a field's or a control's edge, 3:1 on `background`. A reader draws the lines between its areas and its cards' edges fainter, from this color. |
| `accent_text` | | Text and marks drawn on `accent`. |
| `selection`, `selection_text` | both or neither | Selected items' ground and their text, where the desktop does not select with its accent. |
| `error`, `warning`, `success` | | What failed, what needs a look, what went well. |
| `terminal` | | An array of 16 colors: the ANSI palette (black, red, green, yellow, blue, magenta, cyan, white, then their bright forms). |

A reader derives what is missing, and what it needs beyond these (hover,
controls, alternating rows), from `background`, `text` and `accent`, or
takes its own.

**Contrast.** A desktop should give pairs that read well: 4.5:1 for
text on its ground (`text` on `background`, `accent_text` on `accent`),
3:1 for borders and marks. A reader may move a color that falls short,
as little as needed, rather than draw what cannot be read.

### Reading

- A key a reader does not know is ignored, so later additions are
  optional keys within version 1. A change of meaning makes version 2.
- A color that is neither `"#rrggbb"` nor `"#rrggbbaa"` is as if it
  were missing. A look that
  lacks a required color is not read; a file with no look left, no
  `name`, or that is not TOML is not read.

## In Skwir

Skwir reads the file under Colors from's Automatic (ADR-071, amended
2026-12-18; `crates/platform/src/desktop_colors.rs`):

- **First under Automatic,** ahead of the desktop's toolkit settings
  (Plasma's scheme, the GTK sheet, Qt's), and Settings says
  "Automatic (name)". Choosing GTK, Qt or one of Skwir's palettes still
  wears that instead.
- **Followed live:** written again, it is worn a moment later (Skwir
  lets a burst of writes settle for a fifth of a second, then reads it).
- **Its accent is kept** over the one the portal answers: the desktop
  wrote it for its applications.
- **Its lines made from `border`:** Skwir's lines between areas and
  its cards' edges are faint (near 1.4:1). It draws them in the file's
  `border` brought towards `background` until they stand as far from it
  as its own lines do, so the desktop's hue is worn at Skwir's weight;
  under more contrast they stand at 3:1. An edge that alone shows where
  a control is (a field's, the track of a slider or of a switch that is
  off) is drawn in `border` as written; the frame of a button, a
  dropdown or a group of segments is faint as the lines are.
- **Contrast guarded** as for every scheme: a `chrome` too close to
  `background` is moved apart from it (1.08:1 at least). Missing colors
  are derived (`chrome` stepped from `background`, `text_muted` and
  `border` between `text` and `background`) or Skwir's own (the
  outcomes, the terminal's).
- **The sidebar's ground** is the frame the panes lie on, a step under
  the files: `sidebar` is worn there where it is darker than
  `background`, else the frame is stepped down from the files' ground.
- **Only colors:** fonts and text sizes come from where they come from
  now (ADR-117); the look and more contrast from the portal.

## Example: Mandara

Mandara's palette (`MandaraPalette`) maps onto the file nearly key for
key:

| File | Mandara |
|---|---|
| `background` | `surface_base` |
| `chrome` | `surface_container` |
| `sidebar` | `surface_container_low` |
| `text` | `on_surface` |
| `text_muted` | `on_surface_variant` |
| `border` | `outline` |
| `accent` | `primary` |
| `accent_text` | `on_primary` |
| `terminal` | its terminal's sixteen (`ansi`) |
| `error` | `urgent_coral` |
| `warning` | `warning_amber` |
| `success` | `success_emerald` |

`selection` is left out, so readers derive it from the accent; Mandara
may give its own. Its glass tint and rim lights are drawing effects of
its own, outside the file.
