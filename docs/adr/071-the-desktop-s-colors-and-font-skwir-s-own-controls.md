# ADR-071: The desktop's colors and font, Skwir's own controls

Status: accepted, 2026-10-19. Steps 1 and 2 built 2026-10-19: the
derivation and the guard, Skwir's palettes through them; Linux's portal
read and followed (the accent, more contrast, the font). Steps 3 and 4
built 2026-10-20: Plasma's scheme, followed, and GTK3 themes' colors.
Step 5 built 2026-11-05: macOS's colors (point 2 amended for them) and
Windows' accent and contrast themes. Amended 2026-10-19 (two switches,
the font at the window's opening), again by ADR-073 (the font a choice
among the system's, three of them, followed live), 2026-10-20 (steps
3 and 4) and 2026-10-27 (the accent as text, the chrome apart, the hover
laid over), and 2026-11-05 (Colors from: Automatic, Skwir's own, GTK's
or Qt's, in place of the Desktop colors switch; Qt's palettes read;
then Skwir's palettes, twelve, among its values; then step 5, and
macOS's own colors read), and by ADR-119 (2026-11-06: the window's
grounds may let the desktop through; the contrast guarded is on the
theme's own grounds, and the window stays whole while more contrast is
asked); 2026-11-07 (the user's own GTK sheet over the theme, the Qt
platform themes after qt6ct, Omarchy's theme: the desktop shells of
Hyprland and its kind); 2026-11-08 (a GTK sheet's own sidebar color the
frame the cards lie on, ADR-123; the files followed before they are
read); 2026-12-06 (the look the desktop prefers kept with the rest,
issue #35); 2026-12-07 (text keeps its side of a fill; by its review,
the accent and the selection one, a silent portal unread, the look kept
a guess the newest answer ends); 2026-12-18 (a file of the desktop's
colors for every application, `docs/desktop-colors.md`, designed with
Mandara, issue #47; built that night).

## Context

- **Skwir draws every control itself**, from gpui's primitives: the form
  controls in `crates/ui/src/controls.rs`, the elements whose layout
  depends on their size in `crates/ui/src/elements/`. Colors are tokens
  of `theme.rs` (two literal colors outside it, in `elements/halo.rs`);
  radii are gpui's fixed scale (about 110 call sites); heights are
  constants (`controls::HEIGHT`, rows of 26 px, bars of 42 px).
- **What follows the desktop today:** the look, light or dark (`ui.theme`
  Automatic, through gpui: the portal's `color-scheme` on Linux); file
  and place icons (`ui.icon_theme` Automatic, the theme found where each
  desktop keeps it: GSettings, `kdeglobals`, xfconf, GTK's
  `settings.ini`, `skwir_platform::icons`); the title bar (the system's
  decorations). **What does not:** the accent, a preference
  for more contrast, a color scheme, the interface font (Linux tries
  Inter first, `crates/ui/src/lib.rs`).
- **What the desktops let a user choose:**
  - GNOME: the look, an accent and higher contrast, answered by the
    settings portal (`org.freedesktop.appearance`); libadwaita ignores
    GTK themes. Its interface font is `org.gnome.desktop.interface`'s
    `font-name`, also through the portal.
  - Plasma: a whole color scheme, an accent and a font, in `kdeglobals`.
  - Xfce, Cinnamon, MATE: a GTK3 theme, CSS whose named colors
    (`@define-color theme_bg_color`…) most themes define.
  - macOS: the look, an accent, "Increase contrast".
  - Windows: the look, an accent, a contrast theme (a palette of its
    own, which Windows asks applications to draw with).
- **The portal answers outside GNOME too.** On the reference session
  (Hyprland, 2026-10-19) it answers `color-scheme`, `accent-color`,
  `contrast`, and `org.gnome.desktop.interface`'s `font-name` and
  `gtk-theme`. gpui already listens to it through ashpd
  (`gpui_linux`'s `xdg_desktop_portal.rs`) but passes on only the look.
- **Skwir's own palettes fail three contrast pairs** (WCAG 2 ratios,
  computed 2026-10-19): in the light look, `text_muted` on `surface`
  4.35:1 (the sidebar) and `warning` on `bg` 4.06:1 (a warning in
  Settings); in the dark look, `on_fill` on `accent` 2.42:1 (the count
  on a drag, `dnd.rs`). Text asks for 4.5:1.
- The user asked, 2026-10-19, how feasible it would be "supporting GTK
  and Qt themes on Linux, and mimicking the respective native themes of
  macOS and Windows". The answer: colors, accent, contrast and font from
  the desktop are cheap and fit ADR-000's "harness the environment";
  controls shaped after each system are design work per system that
  cannot be looked at here (macOS is compiled only, Wine draws no
  Windows 11); rendering GTK or Qt themes needs the toolkits themselves.
  The user: "let's go with your recommendation".

## Decision

1. **Skwir's controls, on every system.** Shapes, sizes, spacing, radii
   and shadows stay Skwir's scales (`theme.rs`'s header) everywhere. No
   look of controls per system, no window material (Mica, vibrancy:
   gpui offers them, but they are a system's style). GTK and Qt are
   never loaded to draw: a GTK theme is CSS over GTK's widgets, a Qt
   style is code (Kvantum's SVG), and reproducing either means that
   toolkit in the process, on Linux alone, past the memory budget.
2. **From the desktop, what the user chose there:** the look (as now),
   the accent, the contrast preference, a color scheme where the desktop
   lets the user pick one, the families of its fonts (the interface's,
   documents', monospace; ADR-073). Never a
   platform's fixed palette (Adwaita's grays, macOS's window
   backgrounds, Fluent's): those are their designers' choices for their
   own controls, and copying them is the imitation point 1 declines.
3. **Where each comes from:**

   | | Look | Accent | Contrast | Color scheme | Font |
   |---|---|---|---|---|---|
   | Linux | the portal's `color-scheme`, as Skwir reads it or gpui does (`App::window_appearance`), whichever answered last; kept for the first frame (point 8) | the portal's `accent-color` | the portal's `contrast` | Plasma (`XDG_CURRENT_DESKTOP` names KDE): `kdeglobals`. Elsewhere: the GTK3 theme the desktop names, where its files define its colors | on Plasma, `kdeglobals`' `[General] font` and `fixed`; elsewhere found as the GTK theme is |
   | macOS | the application's appearance, as gpui reads it (`App::window_appearance`) | `NSColor.controlAccentColor` | "Increase contrast" (`NSWorkspace`) | none | Skwir's |
   | Windows | the system's light or dark apps, as gpui reads them (`App::window_appearance`) | `UISettings`' accent | a contrast theme on (`SPI_GETHIGHCONTRAST`) | the contrast theme's system colors (`GetSysColor`) | Skwir's |

   The GTK3 theme is `GTK_THEME`, else the one the desktop keeps, read
   where the icon theme is read (`chosen_in`, in the platform's
   `icons.rs`): GSettings' `gtk-theme`, Xfce's `/Net/ThemeName`,
   `settings.ini`'s `gtk-theme-name`; on a desktop none of those names,
   the portal's `gtk-theme`. The fonts are read beside it: the
   interface's (`font-name`, `/Gtk/FontName`, `gtk-font-name`, the
   portal's `font-name`), documents' (`document-font-name`, the
   portal's), monospace (`monospace-font-name`, `/Gtk/MonospaceFontName`,
   the portal's); a fontconfig alias among them (`Monospace`) is what
   `fc-match` makes of it (ADR-073). The
   theme is found under the XDG data folders (`skwir_core::xdg`) and
   `~/.themes`, with `gtk-dark.css` for the dark look where it has one.
   Its colors are its `@define-color`s, after its `@import`s within the
   theme, with GTK's `shade`, `mix`, `alpha`, `lighter` and `darker`
   evaluated. A theme whose CSS lives only in a compiled
   `gtk.gresource`, or GTK's built-in Adwaita, gives none.
   macOS and Windows name no font a user chose: Skwir's own there.
4. **A scheme fills the base tokens; the rest are derived.**

   | Token | `kdeglobals` | GTK3 theme | Windows contrast theme |
   |---|---|---|---|
   | `bg`, `text` | `[Colors:View]` `BackgroundNormal`, `ForegroundNormal` | `theme_base_color`, `theme_text_color` | `COLOR_WINDOW`, `COLOR_WINDOWTEXT` |
   | `surface` | `[Colors:Window]` `BackgroundNormal` | `theme_bg_color` | `COLOR_BTNFACE` |
   | `text_muted` | `[Colors:View]` `ForegroundInactive` | derived | `COLOR_GRAYTEXT` |
   | `zebra` | `[Colors:View]` `BackgroundAlternate` | derived | derived |
   | `border` | derived | `borders` | `COLOR_WINDOWTEXT` |
   | `accent` | `[General]` `AccentColor`, else the selection's background | `theme_selected_bg_color` | `COLOR_HIGHLIGHT` |
   | `selection_bg`, `selection_text` | `[Colors:Selection]` `BackgroundNormal`, `ForegroundNormal` | `theme_selected_bg_color`, `theme_selected_fg_color` | `COLOR_HIGHLIGHT`, `COLOR_HIGHLIGHTTEXT` |
   | `error`, `warning`, `success` | `[Colors:View]` `ForegroundNegative`, `ForegroundNeutral`, `ForegroundPositive` | `error_color`, `warning_color`, `success_color` | derived |

   An accent the system names (the first column of point 3) replaces the
   scheme's, and then the selection is derived from it; a Windows
   contrast theme keeps its own, and so does an accent the user named in
   a GTK sheet of their own (amended 2026-12-10). Every other token is
   derived in `theme.rs` from these (`hover`, `code_bg`, `band`,
   `drop_target`, `chart`, a map's graticule and track…). Skwir's own
   palettes become the same derivation over Skwir's base colors, so the
   desktop's colors and Skwir's take one path; their derived tokens may
   move slightly, and are compared in screenshots before and after. Kept
   as Skwir's in every case (`Kept`): the tags' colors, the rating, a
   find's marks, a map's land, water, borders and route, `stage`,
   `picture_backdrop`, the Usage map's hues and what is drawn on them,
   the terminal's sixteen colors (a terminal's palette is its
   emulator's, not the desktop's) and the code themes
   (`reading.code_*`).
5. **Contrast is guarded.** Text on every surface it is drawn on (`bg`,
   `surface`, `code_bg`, `zebra`, `hover`; `accent_text` there and on
   `term`, amended 2026-10-27), `selection_text` on
   `selection_bg`, `on_accent` on `accent` and `error`, `warning`,
   `success` on `bg` and `surface` reach 4.5:1; `accent` on `bg` and
   `surface` reaches 3:1 (a focus ring, a switch that is on). A
   foreground that falls short is moved in lightness, its hue kept, to
   the nearest lightness that passes (`color::readable`); a ground is
   never moved. Text on a fill (the accent, the selection) keeps its
   side of it, moved in lightness on that side, and the fill gives way
   when even that side's end, white or black, falls short
   (`color::readable_on`); the ink on the accent is the desktop's where
   its selection is its accent (its selection's text, `Base::accent_ink`),
   and the selection is then drawn as the accent, fill and ink, wherever
   the accent keeps that ink's side; the ink Skwir chooses for a fill
   (another accent, a tag) is the one of white and the look's darkest
   that reads, else the one APCA's lightness contrast rates higher
   (`color::ink_on`); and the accent, a mark too, gives way no further
   than it stays one on the chrome, and stays where no fill is both, its
   ink then moved as any foreground
   (`theme::on_mark`; amended 2026-12-07).
   Text on grounds of middle gray, where neither black nor white reaches
   the ratio, takes the better of the two, and a debug log line names
   the token. Skwir's own palettes pass the same check, asserted by a
   test, so building it corrects the three pairs above. `on_fill`,
   which was both the text on the accent and the text on the Usage
   map's blocks, is two tokens: `on_accent`, guarded, and `block_text`,
   kept.
6. **More contrast is followed whatever the setting says** (point 7):
   it is a need, not a style. Asked for (the portal's `contrast`,
   macOS's "Increase contrast"), the guard asks 7:1 of text and 4.5:1
   of the accent, and `border` on `bg` reaches 3:1. A Windows contrast
   theme is a palette the user chose: its colors fill the scheme of
   point 4, under the same stricter guard.
7. **A switch, on by default, and the fonts' choices** (amended twice
   on 2026-10-19, see below; the switch a choice since 2026-11-05, at
   the end): `ui.desktop_colors`, "Desktop colors".
   Off, Skwir's own palette and accent. The fonts are three choices of
   their own (ADR-073): `ui.font`, "Font", for the interface, and the
   reading and code fonts, each Automatic or a family installed.
   Automatic is the desktop's font while Desktop colors is on, else
   Skwir's (since ADR-117, as `ui.fonts_from` says, Desktop colors being
   the colors alone); a family chosen is kept either way. `ui.theme` (Automatic,
   Light, Dark) chooses the look either way. A scheme is one look's:
   when `ui.theme` forces the other look, that look is Skwir's palette
   with the desktop's accent.
8. **Read off the UI thread; the first frame draws what was read last.**
   The desktop's answers are read on a thread of `skwir-platform`'s own
   (`desktop_style::follow`: the portal through zbus's blocking API, the
   zbus the media controls and gpui's portal already link) and kept in
   the cache (`skwir_core::cache`), from which the next start draws its
   first frame. An answer that differs from what is drawn replaces it
   and wakes the window. With the cache deleted, the first frames are
   Skwir's own until the answer arrives. The look the desktop prefers
   (the portal's `color-scheme`) is among the answers kept (amended
   2026-12-06): Automatic follows it, else the look gpui reads. A
   reading that finds the portal silent (it starts late at a login, and
   is waited for five seconds) leaves what the portal alone says, the
   look, the accent and the contrast, as it was said: unread, not unsaid
   (`DesktopStyle::portal_unread`, `over`; amended 2026-12-07). The look
   kept is a guess for the first frames: the newest live answer says it,
   gpui's once it changes from what it was, read from gpui's platform
   alone (`App::window_appearance`, never a window's copy), or a reading
   of Skwir's own that says a look anew (`desktop_style::appearance`;
   amended 2026-12-07). The fonts are tokens of the
   theme (ADR-073): what was read last, resolved against the text
   system with the rest of the look, Skwir's candidates taking over when
   it does not load (`AGENTS.md`: always an explicit family), and
   resolved again when the desktop names another. Only the family is
   the desktop's: sizes follow Skwir's scales and zoom.
9. **Followed while Skwir runs.** Linux: the portal's `SettingChanged`
   (the look's `color-scheme`, the accent, the contrast, the fonts), the
   portal's name taken on the bus (a portal started late, or again: all
   read again), and a watch
   on `kdeglobals`' folder for the file Plasma replaces
   (access events dropped, as `fs/watch.rs` does); a GTK theme is read
   again when another is named, not watched. macOS and Windows: read
   again on each appearance change gpui reports and when the window is
   activated, since gpui keeps the accent's and contrast's own notices
   to itself; a gpui patch may pass them on later.

## Consequences

- GNOME: Skwir's palette with the user's accent, more contrast when
  asked, GNOME's interface, document and monospace fonts. Plasma: the
  user's color scheme (Breeze's by default), its accent and fonts. Xfce, Cinnamon, MATE and
  compositors whose portal names a GTK3 theme (the reference session's
  does): that theme's colors. macOS: Skwir's palette and font, the
  accent, more contrast. Windows: Skwir's palette and font, the accent,
  a contrast theme's colors.
- Not covered: Qt palettes outside Plasma (qt5ct, qt6ct, Kvantum); a
  GTK4-only theme (libadwaita ignores them; GNOME's accent covers it);
  a session that names no GTK theme, whose portal has no settings and
  that is not Plasma, which keeps Skwir's colors. Xfce, Cinnamon and
  MATE are read as their icon themes are, untried on those desktops
  until built.
- Dependencies: `skwir-platform` takes zbus on Linux (already in
  `Cargo.lock`, through the media controls and gpui's ashpd; its tests
  take zbus's `p2p` for a portal of their own, whose `uuid` is in the
  lock too), objc2-app-kit's `NSColor` features on macOS, the `windows`
  crate's `UI_ViewManagement` on Windows; `just deny` and `just notices`
  are run again.
- Budgets: nothing is read on the UI thread; `just idle-pss` and the
  first frame are measured before and after.
- Tests: `kdeglobals` and GTK CSS read from synthetic fixtures (colors
  by reference, the five functions, `@import`s, a missing name); the
  guard over generated palettes; Skwir's palettes pass; the switch off
  restores Skwir's tokens; a change followed. Windows' readers tried
  under Wine for what it answers, the rest compiled only and said so;
  macOS compiled only.
- Once built, `theme.rs`'s header and `docs/invariants/shell.md` state
  the derivation and the guard, and the guide the switches.
- **Steps 1 to 4 are built.** Order (`docs/PLAN.md`, "Colors and font
  from the desktop"):
  1. the derivation and the guard in `theme.rs`, Skwir's palettes
     through them, the stricter contrast;
  2. the portal on Linux: accent, contrast, font, followed; the cache;
     the switch;
  3. Plasma's color scheme;
  4. GTK3 themes;
  5. macOS's and Windows' accent and contrast, Windows' contrast themes.

## Amendments

- 2026-10-19, step 2: the font is a choice of its own. The user, asked
  whether the desktop's font should come with its colors: "make the font
  a separate choice under the same switch". So two switches (point 7),
  the font's under the colors', and `SettingSpec::under` for a setting
  that applies only while a switch is on. The font is chosen when the
  window opens (point 8), the colors and contrast follow live. The
  portal is read through zbus, not ashpd: a blocking connection on a
  thread of its own, as the media controls do, with no async runtime to
  drive. The README's screenshots turn the desktop's colors off, so they
  never wear the accent of the machine that makes them.
- 2026-10-19, ADR-073: the font is chosen among the system's. The user,
  told that point 7 offered the desktop's font or Skwir's and nothing
  else: "don't leave it out, change the ADR relevant sections to add the
  font picker". So `ui.desktop_font` (a switch under Desktop colors,
  never released) became `ui.font`, a choice of Automatic or any family
  installed, no longer under the switch: a family chosen has nothing to
  do with the desktop's colors, and only Automatic asks whether they are
  worn. With it, the desktop's document and monospace fonts are read
  for the reading and code fonts (point 3), and the fonts are tokens of
  the theme, so a change, the desktop's or the user's, shows at once
  (points 8 and 9) rather than at the next start.
- 2026-10-20, steps 3 and 4: Plasma's scheme and GTK3 themes, read as
  points 3 and 4 say, with these decisions where they said less.
  - **Where Plasma's colors are.** `kdeglobals`, the user's before the
    system's (`XDG_CONFIG_DIRS`), key by key; what they leave out comes
    from the scheme they name (`[General] ColorScheme`, its
    `color-schemes/<name>.colors` in the data folders), `BreezeLight`
    then `Breeze` when they name none: "Breeze's by default" read from
    the installed file, never written in Skwir (`kde_scheme.rs`).
  - **A GTK3 theme** (`gtk_theme.rs`) is found as GTK 3 finds it: the
    user's data folder, `~/.themes`, the system's, in the newest
    `gtk-3.N` (even N, 24 down to 0) holding a `gtk.css`. Its imports
    are followed within the theme's folder by name (`..` resolved
    lexically, so a profile's links into other packages still read);
    `resource://` is not. A name defined by its own name takes its
    definition before (adw-gtk3 writes `@define-color warning_color
    @warning_color;` after defining it; GTK itself finds a loop there);
    other loops, `currentColor` (adw-gtk3's `borders`) and names never
    defined give none, and the token is derived. A color with
    transparency is laid over `bg`, as drawn; the grounds are taken
    opaque. `GTK_THEME=Name:dark` reads `gtk-dark.css` alone.
  - **Which look.** A scheme is put in the look its colors make (its
    text lighter than its ground: dark). Automatic takes the scheme's
    look when the desktop has one look's (Plasma's; a theme without
    `gtk-dark.css`), else the appearance (point 7 said only what a forced
    look does): Xfce's dark theme is dark though no portal says so.
  - **The accent.** The portal's replaces a scheme's, its selection then
    derived, only when it differs at eight bits a channel: Plasma's
    portal says the scheme's own, whose selection is kept. A look
    without a scheme wears the portal's accent, else the scheme's.
  - **Followed.** `kdeglobals` through `fs::Settled` on its folder (its
    name alone, access dropped, writes let settle 200 ms): a thread of
    its own on Plasma only. A GTK theme is read again when the portal
    says `gtk-theme` changed; GSettings', xfconf's and `settings.ini`'s
    own changes are not followed. A reading that says what was said
    wakes nothing, and what it freed (a theme's sheets) is given back
    before the thread waits again (`scheduler::release_now`).
  - **Checked:** synthetic fixtures (references, the five functions,
    `rgb()`, `hsl()`, imports within the theme and outside it, a cycle,
    a missing name, a compiled theme, a dark variant, `kdeglobals`
    replaced and rewritten the same); the guard on six real schemes as
    read (Breeze Light and Dark, adw-gtk3 and its dark, Materia and its
    dark), in both contrasts. Arc (nixpkgs' 20221218) names none: its
    sheet is compiled. In windows (debug build, Xvfb, no portal): a
    synthetic `kdeglobals` worn, replaced by a dark one while Skwir ran
    and followed at once (the look turned dark by itself), its
    `AccentColor` on a switch; `GTK_THEME=Materia` and `adw-gtk3-dark`
    worn. Release builds on headless sway (pixman, lavapipe, the
    session's portal naming adw-gtk3), HEAD and this alternated three
    times: own share 107.5 to 107.7 MiB against 107.3 to 107.6, first
    frame 77.8 to 89.0 ms against 76.9 to 80.3 (one run of this at load
    average 15 read 102 to 399 ms).
  - **Not checked:** a Plasma, Xfce, Cinnamon or MATE session; the
    session's own display. macOS and Windows compile the scheme's types
    and read none (step 5).
- 2026-10-27: the accent as text, the chrome apart, the hover laid over.
  The user, of the address field: "the place pill at the beginning of
  the bar, and the folder / subfolder selected highlight have colors
  with not enough contrast which makes the text tiring to read", and of
  the window: "a bit more contrast between sidebar … and file view
  background … a similar contrast as Obsidian does".
  - **The accent written as text is a token of its own**, `accent_text`:
    the accent guarded as text is (4.5:1, 7:1 for more contrast) on every
    ground text is drawn on and on `term` laid on `bg` and `surface`.
    `accent` stays a mark and a fill, at 3:1. The pill and the chosen
    depth were the accent on `term`: 3.06:1 in adw-gtk3's light look,
    3.5:1 in its dark one and in Skwir's light one. Every text in the
    accent takes it (a term's key, a link, a toast's action, Properties'
    actions, the status bar's proposals, the preview's trail pointed at);
    a label on a link keeps the accent as its fill (`label_fill`).
  - **The chrome stands apart from what is read.** Whatever a scheme
    says, `surface` reads apart from `bg` at 1.08:1 at least (`CHROME`);
    a scheme closer than that has its `surface` moved in lightness, its
    hue kept, as a foreground is. Obsidian's page and sidebar stand at
    1.08 (its documented base colors `--color-base-00` and `-20`,
    #ffffff and #f6f6f6, #1e1e1e and #262626; that the sidebar takes
    `-20` is remembered, not read in its documentation), Skwir's own
    looks at 1.09, so they keep their colors. A GTK theme after
    libadwaita's (adw-gtk3) names its window's color as light as its
    view's (#fafafb on #ffffff, 1.02:1): it becomes #f6f6f7, and
    #242428 on #1d1d20 dark. Its sidebar's own color
    (`sidebar_bg_color`, #ebebed; #2e2e32 dark, 1.19:1 and 1.24:1) was
    worn first; "it's too strong", the user said, so the chrome stays
    the window's, set apart. As cards (ADR-123, amended 2026-11-08),
    the frame is the sidebar's own color where it lies under `bg`, else
    in a light look this chrome's gray, and a card's bars lie between
    it and `bg`, 1.07:1 under `bg` (amended 2026-11-08, the
    sidebar's color).
  - **`hover` is laid over what it is on**, translucent: the way from
    `bg` to its step carried to the edge of sRGB, at the opacity that
    shows the step on `bg` (`color::overlay`), so on the darker chrome
    it darkens by as much; an opaque one, a step from `bg`, showed less
    there, and nothing on a chrome as dark as it. Text is guarded on it laid on `bg` and on
    `surface`; Skwir's dark `text_muted` moved from #9a9a9a to #9e9e9e
    for it. Where it must hide what is under it (Properties' actions
    over a row's words) it is laid on its ground first.
- 2026-10-30, ADR-007's soft tiles: the Usage map's fills are pale or deep
  tints of eight hues of Skwir's own, still kept, and what is written on
  them is the look's own dark or light text (`block_text`), no longer
  white. The ring around a chosen block is drawn on the ground around
  it, so it is the accent, which is guarded at 3:1 there.
- 2026-11-01: where the desktop asks for more contrast, the map's fills
  move further from that text, their hues kept, so it reads at 7:1 as
  all text then does (`Theme::blocks` by look and contrast).
- 2026-11-05, **Colors from** (the user's choice, for consistency with
  ADR-117's Fonts from): `ui.colors_from`, Automatic, Skwir's own, GTK
  or Qt, replaces `ui.desktop_colors`. Automatic reads the desktop's own
  settings (Plasma's scheme, LXQt's palette, the GTK3 theme GNOME's,
  MATE's, Cinnamon's or Xfce's settings name), else GTK's theme (in
  GTK's order: `GTK_THEME`, then on Wayland the portal's `gtk-theme`
  before `settings.ini`, after it on X11), else Qt's (qt6ct's or
  qt5ct's scheme, as `QT_QPA_PLATFORMTHEME` names it, while its custom
  palette is on: its own `[ColorScheme]` or a KDE `.colors` file); GTK
  or Qt wears that toolkit's alone (`DesktopStyle::gtk_colors`,
  `qt_colors`, `colors_from`). Qt's are Plasma's on Plasma and LXQt's
  palette on LXQt, as their applications are given. LXQt's palette
  (`[Palette]` of `lxqt.conf`, read as `lxqt-qtplugin` does) counts once
  it names the base, the window and a text color; Qt derives the rest
  from the window's color alone, which names no scheme. A GTK3 theme is
  read once a reading however many sources name it. Someone who had
  turned Desktop colors off keeps Skwir's own colors (and fonts,
  ADR-117); the switch's key is forgotten and named Colors from's for
  `Settings::check`. More contrast is followed whatever is chosen. The
  accent rule of point 4 is unchanged for the scheme chosen. Not
  followed: a qt5ct or qt6ct scheme file edited in place (its
  configuration is followed), a Kvantum theme's colors; macOS and
  Windows still say no colors, so the setting is Linux's.
- 2026-11-05, **Skwir's palettes.** The user asked whether, when Skwir's
  own colors are chosen, a set of color themes could be offered, "like
  Brave". A proposal page drew candidates through a port of
  `Theme::derive` and its guard; the user took its recommendations and
  asked for all twelve at once, with the code themes they need. Colors
  from now offers, after Automatic, GTK and Qt, Skwir's palettes
  (`palettes.rs`): **Skwir** (what Skwir's own was; its value `skwir`
  is kept, so no settings file changes meaning), **Paper** (warm),
  **Slate** (cool), **Black** (white and true black), then the
  community's: **Solarized**, **Nord**, **Gruvbox**, **Catppuccin**
  (Latte, Mocha), **Dracula** (Alucard, the classic), **Rosé Pine**
  (Dawn, main), **Tokyo Night** (Day, Night) and **Everforest**
  (medium).
  - **A palette is a `Base` a look.** Every other token is derived and
    guarded as a desktop's scheme is; a palette names no token of its
    own, only its secondary text or selection where its makers design one
    for that use. The colors and roles are their makers' (checked
    2026-11-05 against each project's own published palette: Rosé Pine
    Dawn's text is the darker one it took in 2025, Nord's warning nord13
    as `nord.css` says, Tokyo Night's errors its `error` role).
  - **Point 2 holds**: never a platform's palette (Adwaita's, macOS's,
    Fluent's) nor a company's colors. A community palette is one its
    makers publish for every application, under a permissive licence;
    the packages' notices credit them.
  - **A palette keeps its own accent**: the desktop's is not worn, as
    Skwir's own colors wore none. More contrast is followed.
  - **Both looks.** Each has a light and a dark look (Dracula's spec now
    has Alucard). One with a single look would be a scheme of one look's
    (amendment of 2026-10-20): Automatic would take it, the other look
    forced being Skwir's own with its accent; a test holds that.
  - **Beyond the `Base`** (amending point 4's `Kept` for these): a
    community palette brings its terminal's sixteen colors, from its
    makers' own ports (Solarized's one set for both looks; Catppuccin's
    from `palette.json`; Nord's light look has none, so it keeps
    `Kept`'s), and its code theme, which code is drawn in while the
    Reading page says Default. bat ships Solarized's, Nord's (dark),
    Gruvbox's, Catppuccin's and Dracula's; Skwir carries Rosé Pine's
    (MIT), Tokyo Night's (Apache-2.0: the Day file's colors its
    generator left from Night, unreadable at 1.04 to 1.9:1, replaced by
    their Day counterparts, as the file says) and Everforest's (MIT, the
    only medium-contrast TextMate port, archived), in
    `crates/platform/assets/code-themes` (`highlight::CARRIED`), offered
    on the Reading page beside bat's. Nord's light look and Alucard have
    no code theme: Default is Skwir's there. Tags, ratings, find marks,
    maps and the Usage map stay `Kept`.
  - **The guard binds.** Solarized's light text (4.13:1 on its ground,
    3.46:1 on the chrome under a hover) is drawn a little darker; light
    palettes' yellows and greens darken the most. A test bounds how far
    the guard moves a palette's chrome, text and accent at normal
    contrast (0.07 of Oklab's lightness; Solarized's text moves 0.063),
    so a palette that would stop looking like itself fails.
  - **Every system.** Colors from is declared on macOS and Windows too,
    where Automatic is the Skwir palette until their colors are read
    (step 5).
  - **The dialog draws what each looks like.** A choice whose owner
    gives each value a swatch (`SettingConstraints::swatches`, data an
    agent sees as a plain choice) draws, before each value's name in its
    list and before the chosen one's on its control, a window in
    miniature in the colors it would give now, its look as the theme and
    the system make it. A gallery of cards under the row was built first
    and taken back the same day: the user found it took too much room.
    Then, asked whether to, the window wears the palette highlighted in
    the list while it is open, as VS Code's and Zed's theme pickers do:
    never saved, gone when the list closes without taking it, kept when
    taken until its save ends (`settings::previewed`).
  - **Checked:** the palettes through the guard in both contrasts and
    both looks (`every_palette_reads_in_either_contrast`), the bound
    above, each code theme offered for its look, the carried themes
    read and highlight, a palette worn whatever the desktop says (or
    with nothing said), the pictures drawn as worn. In a window: see
    `docs/STATUS-LOG.md`, 2026-11-05.
- 2026-11-05, **step 5, and macOS's own colors.** Asked whether Skwir
  could read the system's colors on macOS and Windows, and told that
  step 5 (the accent, more contrast, Windows' contrast themes) was
  accepted but not built, that macOS names far more (the colors AppKit
  draws its own windows in), which point 2 declined as "macOS's window
  backgrounds", and that Windows names no such colors, the user: "go
  ahead with step 5 and amending ADR-071".
  - **Point 2, amended for macOS.** Copying a platform's palette into
    Skwir stays declined. Reading what the system says at run time is
    harnessing the environment (ADR-000, 4), as Plasma's scheme is read
    though its user may never have chosen it: on macOS, Automatic reads
    AppKit's semantic colors, each look's as its appearance resolves
    them (`NSAppearance.performAsCurrentDrawingAppearance`): a list's
    ground (`controlBackgroundColor`), the window's as the chrome
    (`windowBackgroundColor`), labels and secondary labels, separators,
    the second alternating row, the accent (`controlAccentColor`), the
    selection (`selectedContentBackgroundColor`, which follows the
    accent) and its text, and the system's red, orange and green. Their
    translucent labels and lines are laid over the ground, as drawn.
    With Increase contrast on, the accessibility high-contrast
    appearances are read, and the stricter guard applies (point 6).
    Nothing is written in Skwir: a later macOS that changes them changes
    Skwir with it. Fluent's colors stay out on Windows, where no system
    call names them (they are WinUI's resources, not the system's).
  - **Windows** (point 3's table): the accent from `UISettings`
    (`UIColorType::Accent`, as gpui reads the look; WinRT on the reading
    thread's multithreaded apartment), worn on Skwir's colors; a contrast
    theme (`SPI_GETHIGHCONTRAST`) read whole from `GetSysColor` as point
    4's table says, keeping its own accent, under the stricter guard.
  - **Followed.** Windows: the registry keys where the accent, the
    contrast theme and its colors are kept, watched beside the text
    settings' (`windows::style::follow`, no timer). macOS: AppKit tells
    only its own windows of a change, so what it says is read again on a
    worker when the window's look changes or it is activated
    (`desktop_style::FOLLOWED`, `read_again`), as point 9 planned.
  - Colors from's Automatic says "macOS" or "Windows" while it wears a
    scheme read there; each system's description says what it reads.
  - **Checked:** the mapping of AppKit's colors (Apple's documented values
    for both appearances) and of a contrast theme's (Windows 11's Aquatic
    and Desert) into schemes, on Linux; under Wine, the reading itself
    (its blue accent, `#0078d7`, no contrast theme, its system colors);
    Windows and macOS compiled and linted. Not checked: any real Mac or
    Windows machine (`docs/HELP-WANTED.md`, Colors).
- 2026-11-05, **reviewed beside 0.3.1.** The portal is asked, at each
  reading, on a connection of the reading's own with a call timeout (5 s;
  the shared one has none), and a portal that does not answer is not
  asked again in that reading; it is read again when the portal starts
  (`NameOwnerChanged`), as at a login where it comes late. A source that
  names nothing (qt6ct with its custom palette off, LXQt's window color
  alone) is never said to be where the colors come from. Plasma and
  LXQt are read once a reading, their scheme being Qt's too. macOS's
  readings, which overlap as activations ask them, are worn in the order
  asked, and the cache is written only when what is said changed.
  Windows' keys are watched before its first reading. Colors from's
  palette taken from its list is worn while the save that carries it
  waits or runs, and no longer once it ends (failed, refused, or
  another surface's since), the dialog open or not; taking the palette
  held sends nothing and waits for nothing; a list's highlight going
  leaves a taken palette worn; no list is hidden while its preview stays
  (`docs/invariants/settings.md`). Swatches are made again only when the
  desktop's colors, the system's look or `ui.theme` change.
- 2026-11-07, **the desktop shells.** The user asked how Omarchy and the
  shells drawn over Hyprland and its kind (Noctalia, Caelestia, Dux
  Shell, which was DankMaterialShell) say their colors, whether Skwir
  took them as it takes GTK's and Qt's, and whether it could; then, told
  what each writes, "go ahead with 1-3". What each writes, read in their
  sources that day:

  | | GTK | Qt | Its own |
  |---|---|---|---|
  | Noctalia | `gtk-{3,4}.0/noctalia.css`, imported at the end of `gtk.css`; adw-gtk3 named | qt5ct's and qt6ct's `colors/noctalia.conf`; a KDE scheme applied to `kdeglobals` | its own |
  | Caelestia | `gtk-{3,4}.0/gtk.css` written whole; adw-gtk3-dark named, whatever the look | qtengine (`qtengine/config.json` naming its `.colors`); qt5ct and qt6ct before | `scheme.json` |
  | Dux Shell | `gtk-{3,4}.0/dank-colors.css`, linked or imported from `gtk.css`; adw-gtk3 named | qt5ct's and qt6ct's `colors/matugen.conf`; a KDE scheme where Plasma's tool is there | `dms-colors.json` |
  | Omarchy | none: GTK's built-in Adwaita named | none | `colors.toml` |

  The look reached Skwir already (the portal's `color-scheme`, which each
  sets), and on the reference session Noctalia's accent (its portal is
  Plasma's, which reads the `kdeglobals` Noctalia writes). Their colors
  did not: Skwir read the theme GTK's settings name (adw-gtk3's own
  grays), never the sheet laid over it, and Qt's platform themes but
  qt5ct and qt6ct. So, reading where the shells write for every
  application rather than their own palettes, which three formats each
  moving (Dux Shell renamed itself that month; Caelestia moved its Qt
  colors to qtengine) would tie Skwir to:
  1. **The user's own GTK sheet** (`gtk_theme::UserSheet`): GTK 3's
     `gtk.css`, else GTK 4's (libadwaita's) where GTK 3's defines no
     color, laid over the theme's sheets as GTK lays a sheet of higher
     priority, or read alone where no theme read is named (GTK's
     built-in Adwaita). A name's last definition is the one looked up,
     so a theme naming its colors by reference (adw-gtk3's
     `theme_base_color` is `@view_bg_color`) takes the user's. Its
     imports are read within the home folder. The user's sheet is one
     look's: laid over a theme's light and dark sheets, both come out
     the same look, and that look keeps the first. Point 4's GTK column
     takes libadwaita's names where GTK 3's are not named
     (`view_bg_color`, `window_bg_color`, `view_fg_color`), its accent
     libadwaita's `accent_bg_color` before `theme_selected_bg_color`
     (adw-gtk3's are one color), and a selection only as a ground and
     its text named together (Caelestia names a tint of its accent with
     a text it never defines: the selection is derived from the
     accent). On the reference session Automatic went from adw-gtk3's
     `#ffffff`, `#fafafb` and `#3584e4` to Noctalia's `#faf9f9` and
     `#416165`.
  2. **The Qt platform themes after qt6ct** (`desktop_settings::
     qt_settings`): qtengine (`QTENGINE_CONFIG`, then `qtengine/
     config.json` in the configuration folders: `theme.colorScheme`, `~`
     the home folder, and its fonts, `theme.font` and `theme.fontFixed`)
     and hyprqt6engine (`hypr/hyprqt6engine.conf` there and in
     `/etc/xdg`: `theme:color_scheme`, `theme:font`, `theme:font_size`,
     `theme:font_fixed`, `theme:font_fixed_size`, read as hyprlang
     writes them, its variables and `source`d files not followed), each
     where the program looks, as `QT_QPA_PLATFORMTHEME` names it. Both
     name a KDE scheme, read as qt6ct's `.colors` is. A font they leave
     out is unnamed: the program's own default is no choice of the
     user's.
  3. **Omarchy's theme** (`omarchy`): where Omarchy's session runs
     (`OMARCHY_PATH`, which it exports to every program; a state folder
     left by an Omarchy no longer run says nothing then), the desktop's
     own scheme, as Plasma's and LXQt's: `colors.toml` of
     `~/.local/state/omarchy/current/theme`, else of `~/.config/
     omarchy/current/theme` (where it was until 2026), read as Omarchy
     reads it (a line a key, its value quoted or not; `bg`, `fg` and the
     terminal's `color0`… where the newer names are missing).
     `background` is `bg`, `dark_background` `surface` (else the
     ground, which the theme sets apart), `foreground` `text`,
     `dark_foreground` `text_muted`, `muted` the lines' color (made
     faint, `Scheme::outline`, since 2026-12-18), `accent`, `red`,
     `yellow`, `green` the outcomes. Its `selection` is not read: it is
     what a terminal or an editor marks text with (Omarchy's own VS Code
     theme marks a list's chosen rows with the accent), so the selection
     is derived from the accent. Colors from's Automatic says
     "Automatic (Omarchy)".
  - **Followed as written** (point 9): the files a reading names are
    asked again before each reading (`Own::followed`; after it until
    2026-11-08, when a write between the two was lost), so what a file
    names now is followed where it is: a shell rewrites the file it
    imports (`noctalia.css`, `dank-colors.css`) or the scheme its Qt
    settings name, not `gtk.css` or those settings. Followed: both
    `gtk.css` and what the one read imports, the platform theme's
    settings and the scheme they name, Omarchy's `current` folder (its
    `theme`, removed and the next renamed to it).
  - **Checked:** the readers on fixtures written as each shell writes
    (synthetic colors); the following on a scheme named anew and on
    Omarchy's swap; on Xvfb, with no portal, a test window wearing a
    sheet imported from `gtk.css` (`#f7f1e3`, its green accent) and
    another once only the imported file was written again (`#eef2fb`),
    then Omarchy's dark theme (`#1d1a17`) and its light one put in its
    place (`#eff1f5`); on the reference session, a reading through the
    platform (Noctalia's colors, above). Not checked: a real Caelestia,
    Dux Shell or Omarchy session, qtengine and hyprqt6engine installed.
- 2026-11-08, **a sheet's own sidebar color, the cards' frame.** With
  the cards made lighter (ADR-123, "Lighter"), the frame of a light look
  was the chrome's gray: a GTK sheet's window color, set apart from its
  view by `CHROME`. The user asked to close the gap the shells leave
  there and see the difference.
  - **The gap:** a sheet after libadwaita's names its sidebar apart from
    its window (`sidebar_bg_color`). Noctalia's names its window as
    light as its view (`#faf9f9`) and its sidebar `#eeeeed`, as Dolphin's
    window lies under its view; that color was never read, so the frame
    was the window's color set apart, `#f1f0f0`.
  - **Decided:** `sidebar_bg_color` is read from GTK sheets (the
    theme's, the user's laid over it, `gtk_theme::Sheet::scheme`) as a
    scheme's `sidebar`, carried into the look's `Base`. It is the frame
    the cards lie on where it lies under what is read, far enough
    under it for the bars between (ADR-123's `ROOM`, 1.097:1), giving
    way to the text drawn on it as the frame does; a card's bars lie
    between it and the files. The chrome stays
    the window's (2026-10-27): the bars of the look apart by lines, the
    sidebar there, menus and dialogs keep `surface`. "Too strong" was
    the sidebar's color worn as the whole chrome; here it is only the
    ground the cards lie on. A dark look's sidebar, lighter than its
    view (adw-gtk3-dark's `#2e2e32` on `#1d1d20`), is not the frame: a
    card stands above the ground it lies on, so the frame stays a step
    under the files.
  - **Consequences:** with Noctalia's sheet the frame is its sidebar's
    `#eeeeed` (1.105:1 under the files), Dolphin's window gray, the
    bars 1.07:1 under the files, about `#f2f1f1`, each card outlined in
    the border derived from it, `#d7d7d7` (ADR-123, "Lighter": a darker
    frame was tried for the header's edge and set aside for the
    outline). adw-gtk3's own sheet
    names `#ebebed` under `#ffffff`: its light frame is that, 1.19:1
    under the files, where it was `#f6f6f7`, as GNOME's own
    applications draw their sidebars; its bars about `#f7f7f7`. Plasma's
    scheme, Qt's palettes, Omarchy's theme, macOS and Windows name no
    sidebar: unchanged. Skwir's palettes name none either.
  - **Also:** the files a reading names are followed before it is
    read, no longer after. A test of a scheme named anew failed about
    one run in three under load: the next write to it came between the
    reading and the watch, and was lost. A shell naming a scheme and
    then writing it could lose the same write.
  - **Checked:** the sidebar read from a theme and taken from the user's
    sheet over it, a header bar's color not taken for it; the frame from
    a sidebar (Noctalia's, adw-gtk3's), moved to a step where nearer, a
    dark look's not taken, nothing else moved apart by lines; 400
    random schemes, a third with a sidebar, whose text and muted text
    read on every ground of the cards where any color could; the
    following test passed five combined runs of the UI's and the
    platform's tests (it had failed two of four). Not checked in a
    window: the user checks on their own desktop.
- 2026-11-23, **Plasma's Qt platform theme outside Plasma.** The user
  asked how the Mandara shell (drawn with gpui over Hyprland, Niri,
  Sway, KWin and others) says its colors and whether Skwir took them;
  then, told of the one gap left, "go ahead". Mandara writes for an
  application only once its user switches it on (Studio › Themes ›
  Other apps, every one off at first): GTK's `mandara-colors.css` beside
  each `gtk.css`, imported by its whole path after the imports there, in
  libadwaita's names and GTK 3's; qt5ct's and qt6ct's
  `colors/mandara.conf`, named with their custom palette on; a KDE
  scheme, `Mandara.colors`, its keys merged into `kdeglobals`. It reads
  the portal's look and says none. The first two were read already
  (2026-11-07's points 1 and 2), the third only on Plasma.
  - **Decided:** `QT_QPA_PLATFORMTHEME=kde` (plasma-integration, which
    gives Qt's applications Plasma's `kdeglobals` wherever they run) is
    a platform theme read as the others (`desktop_settings::QtTheme`):
    Qt's colors are Plasma's scheme, read as on Plasma (`kde_scheme`:
    the cascade, the scheme it names filling in, Breeze's where it names
    none), its fonts `kdeglobals`' `font` and `fixed`, both said to come
    from "Qt (KDE)", and the user's `kdeglobals` is followed. It keeps
    no settings of its own: named, it is read. Noctalia and Dux Shell
    write a KDE scheme into `kdeglobals` too, so their users who name
    Plasma's platform theme are read alike.
  - **Left as they are:** on Plasma itself Qt's colors stay the
    desktop's own whatever `QT_QPA_PLATFORMTHEME` names (`Own::
    qt_is_own`). `gtk3` and `xdgdesktopportal` name nothing here: the
    first gives Qt GTK's palette, read already, the second the look
    alone. Mandara's own palette is not read: with every switch off it
    writes none outside its folders, and GTK's and Qt's applications
    wear none of its colors either. Its GTK sheet writes `borders` as
    `#rrggbbaa`, which GTK 3 refuses (`_gtk_css_parser_try_hash_color`
    reads six digits, then "Missing semicolon at end of color
    definition", gtk 3.24.52) and GTK 4 reads: Skwir wears it, as
    Mandara means it, where GTK 3's applications keep their theme's.
  - **Consequences:** Automatic reaches Qt's colors only where GTK's
    name none (GTK's built-in Adwaita, no colors in the user's
    `gtk.css`); elsewhere the change shows in Colors from's Qt and in
    Qt's fonts, said apart (ADR-117).
  - **Checked:** a platform theme named `kde` found with nothing
    written, `gtk3` still none; through the platform
    (`desktop_style::read` and `follow`), outside Plasma
    (`XDG_CURRENT_DESKTOP=Hyprland`, no bus, folders of the check's
    own), a `kdeglobals` written as Mandara merges its scheme (synthetic
    colors): Automatic and Qt's colors "Qt (KDE)", its view's ground,
    the selection's ground as the accent, its two fonts; the file put in
    place again with a light scheme, its colors told again. With
    `qt5ct` named and nothing of qt5ct's written, nothing read and
    nothing told. Not checked: a real Mandara session, a Qt application
    beside Skwir with plasma-integration installed.
- 2026-12-06, **the look kept for the first frame** (issue #35). On a
  desktop whose dark look is the portal's `color-scheme` alone (no
  scheme of one look read: GNOME's Adwaita, a portal of its own), every
  start drew a light first frame, then dark about a third of a second
  later: gpui's Linux platform starts each window Light and reads the
  portal on a task of its own, whose answer comes after the first frame,
  and point 8's cache kept the colors and fonts but not the look. The
  portal's `color-scheme` is read now with the accent and the contrast
  (`DesktopStyle::dark`: 1 dark, 2 light, 0 none), followed by the same
  `SettingChanged`, and kept in the cache; the theme's Automatic takes
  it before the window's appearance (`desktop_style::appearance`),
  whatever Colors from says, as the look is not the desktop's colors.
  macOS and Windows say none: gpui reads theirs as the window opens. The
  first start after the cache is deleted, or after this change, still
  draws its first frame light; holding the first frame for the portal's
  answer was not chosen (principle 1, and point 8 as written). Checked:
  the portal's tests (read, followed, no preference saying none), and
  the kept look worn by the first frame
  (`the_look_the_desktop_said_last_is_the_first_frame_s`).
- 2026-12-07, **text keeps its side of a fill.** Linux Mint's
  Mint-Y-Aqua draws its selection white on `#1f9ede`, 3.0:1 by WCAG 2's
  ratio. Point 5 moved the white to the nearest lightness that reads at
  4.5:1, a dark gray (`#2f2f2f`, 4.47:1), which a user found hard to
  read: APCA's lightness contrast (the W3C Silver drafts' 0.0.98G),
  which knows which color is the text, rates white there Lc −61.5 and
  the gray 41.7, under what it asks of large text. WCAG 2's ratio rates
  dark text on a middle blue or orange above white, which the eye does
  not. KDE's Breeze was in the same case (white on `#3daee9`, 2.5:1),
  and Mint's accent drew its glyphs dark too (its text `#303030`, 4.4:1
  on the blue).
  - **Decided:** text on a fill keeps its side: moved in lightness on
    that side, its hue kept, and where white or black falls short the
    fill moves away from it, its hue kept (Mint's selection drawn white
    on `#007eb5`, 4.51:1, Lc −76.2). Where Skwir chooses the ink (on the
    accent, on a tag), WCAG 2 still says what reads and APCA only which
    side: the one of white and the look's darkest that reads, else, both
    reading or neither, the one with the greater lightness contrast
    (`color::ink_on`). No threshold of APCA's is adopted. The accent is
    also a mark: where deepening it for white would hide it on the
    chrome (a middle blue on a dark one: Solarized's dark look,
    adw-gtk3's dark at more contrast), it stays, and its ink is moved
    to whichever side reads, as before (`theme::on_mark`).
  - **Not chosen:** the side by APCA alone. It turned Gruvbox's,
    Dracula's, Tokyo Night's and Solarized's dark accents to white ink,
    where it rates both inks about alike and the dark one reads, and
    would have deepened their bright accents far. Nor the desktop's pair
    worn unguarded: some themes' pairs do not read at all.
  - **Consequences:** a desktop's selection white on a middle color is
    drawn a shade deeper than its other applications draw it (Mint's,
    Breeze's). How much deeper is unbounded, the trade taken for text
    that never turns: of desktops' selections, Breeze's blue moves most,
    0.150 of Oklab's lightness at 4.5:1 and 0.253 at 7:1; Mint's 0.101
    and 0.204; Yaru's orange 0.052 and 0.159; Yaru's yellow (`#a86800`,
    4.52:1 under white) only at 7:1, 0.105 (Yaru's colors, a compiled
    theme's, are not read: point 3); white on a pale fill, which none of
    these draws, moves it across most of the range (`#a8d8ff`, 0.297
    and 0.400), recorded by `color`'s test
    `how_far_a_desktop_s_selection_gives_way` (added by the review of
    the same day). Five light palettes whose accent no ink read on (dark
    gray drawn there) now draw white on it, deepened in Oklab's
    lightness by 0.049 (Solarized), 0.027 (Nord), 0.042 (Rosé Pine),
    0.029 (Tokyo Night) and 0.109 (Everforest, its olive `#8da101` drawn
    `#6e7e00`); the palettes' test allows an accent 0.11. The dark
    looks' accent inks stay dark. The check on a tag's swatch is white on the
    orange, green and teal where both inks read, and dark on the gold
    where a palette's text is a middle gray.
  - **Checked:** `color`'s tests (APCA's figures for black on white and
    white on black; the side kept, the fill deepened no further than it
    needs, its hue kept; the ink chosen), the real schemes' test with
    Mint-Y-Aqua's two looks as Mint 22.3 ships them (each reads, the
    selection's text on its side), Breeze's selection white, every
    palette in either contrast, and the random schemes; skwir-ui's 941
    tests. In a window on a display of its own, Mint-Y-Aqua named in
    `settings.ini`: the selected file's name white on `#007eb5`, the
    view's buttons white on it too.
  - **The accent and the selection, one where they can be** (the review
    of the same day). Where a desktop's selection is its accent (GTK's
    accent is its `theme_selected_bg_color`, Plasma's its selection's
    ground unless `AccentColor` names another), the two came apart in a
    dark look: Breeze Dark's chosen rows white on its blue deepened
    (`#007fb2`), its switches, buttons and focus ring dark (`#141618`) on
    the blue as it was, as `ink_on` found the dark ink reads there (7.3:1)
    and white does not.
    - **Decided:** the desktop has said which ink goes on its accent: its
      selection's text, carried with its scheme (`Base::accent_ink`, where
      the selection's ground is the accent at eight bits a channel) and
      kept on its side, the accent giving way no further than it stays a
      mark on the chrome; the selection is then drawn as the accent, fill
      and ink. Breeze Dark's are both white on `#007fb2`. `ink_on` stays
      for Skwir's palettes, for an accent the system names in place of the
      scheme's, and where the desktop's ink cannot keep its side. Two
      guards that each aim a little past their ratio (`readable`'s
      margin) may leave no fill between their aims where one lies between
      their ratios: the accent is then found between the two
      (`color::nearest`), as exact as `f32` tells.
    - **Where no fill is both** under the desktop's ink and a mark on the
      chrome, the accent stays a mark, takes Skwir's ink, and the
      selection keeps its side apart, as before: Mint-Y-Dark-Aqua, whose
      chrome is its view's `#2e2e33` set apart lighter (`CHROME`), so its
      blue deepened for white (luminance 0.183 at most) marks that chrome
      at 2.8:1; and every dark look whose selection is white on its
      accent at more contrast, where a fill white reads on at 7:1
      (luminance 0.1 at most) marks no dark chrome at 4.5:1. Not chosen:
      the selection following the accent there, which draws Mint-Y-Dark's
      chosen rows dark gray on its blue (Lc 41.9), the case the amendment
      above set out to end; nor the accent keeping white below 3:1 on the
      chrome, which loosens the guard.
- 2026-12-07, **a silent portal is unread** (the review of the same
  day). A reading that found the portal silent (`Answer::Silent`: no
  answer within five seconds, at a login where it starts late) left the
  look, the accent and the contrast as no preference, the same as a
  portal that answers 0: the kept look gave way to the window's
  appearance (light where gpui's own reading of the portal had not come
  either), the accent and the contrast to none, and the cache was
  written over, so the next start's first frame was light again, issue
  #35's flash, until the portal was heard.
  - **Decided:** what the portal alone says is unread at such a reading
    (`DesktopStyle::portal_unread`, kept with the rest), and the reading
    is laid over what was said before (`DesktopStyle::over`): in the
    follower's own memory (`Following::read_again`), so nothing is told,
    and in the window's (`desktop_style::said_now`), so the first reading
    of a start keeps the look of the last. A reading that hears the
    portal stands as it is, no preference included. Where nothing was
    said before (the cache deleted), an unread look is none, as before.
  - **Checked:** the portal's tests (a portal that hangs: unread; laid
    over what was said, the look, accent and contrast kept, the fonts
    this reading's; a reading that heard it stands), and the window's
    (`a_silent_portal_leaves_the_look_kept`: a kept dark look and more
    contrast stay, nothing told, until a reading hears light).
- 2026-12-07, **the look kept, a guess** (the review of the same day).
  As amended 2026-12-06, what the desktop said, kept or read, took the
  look before the window's appearance for the whole session: gpui's own
  reading of the portal, and every change gpui told after it, were worn
  only once Skwir's own reading said the same. A desktop turned dark
  while Skwir was closed stayed light until Skwir's reading (a new
  connection and a dozen calls, after gpui's answer), and where Skwir's
  follower stopped following (its match rules refused), the look was
  pinned to its first reading while gpui went on following.
  - **Decided:** the newest live answer says the look. gpui's is its
    platform's look (`App::window_appearance`) changing from what it was
    when last asked: gpui tells the look again unchanged (on Wayland at
    every configure of the decorations), so a call alone is no answer. Skwir's is a reading that
    heard the portal and says a look other than the one it said last
    (`desktop_style::keep`), not one that read the fonts alone. Before
    either, the look kept from the last run.
  - **Left:** a guess that gpui's first answer agrees with gpui's default
    (kept dark, the desktop light since, the window opening Light) lasts
    until Skwir's own reading, as before: an answer equal to what the
    window opened with cannot be told from no answer.
  - **Checked:** the window's tests: kept light, the window opening
    Light then told Dark, no reading: dark
    (`the_window_s_answer_ends_the_guess`); kept dark gone stale, ended by
    Skwir's reading; gpui's change worn, and told again unchanged, kept;
    a reading of the fonts alone leaving gpui's look; a reading saying a
    look anew taking it back; the window followed after the last reading;
    no preference leaving it to the window
    (`the_newest_answer_says_the_look`).
  - **One source** (the review's second reading). gpui's look was taken
    from two: a window's `appearance` where the theme is resolved, the
    platform's where Settings says what Automatic comes to. A window's is
    gpui's copy, taken again on a task each window spawned when the
    platform's changes (Linux and Windows read the platform's live; macOS
    the application's against the window's): for a moment two windows,
    or a window and the platform, say two looks, and the record of what
    gpui said last took each for a new answer, the look turned back and
    forth for a frame or more. It is the platform's alone now
    (`desktop_style::appearance` takes the application and reads it), and
    clippy refuses `gpui::Window::appearance` (`clippy.toml`).
- 2026-12-10, **an accent the user named is kept.** On niri with a
  Stylix (Nord) `gtk.css`, no desktop of its own, Skwir read the user's
  sheet over the theme (Automatic: GTK's) and then replaced its accent
  with the portal's. Nothing sets an accent there, and GNOME's portal
  answers its stock blue all the same, so the window wore a blue no GTK
  application on that desktop wore, its selection derived from it.
  GNOME's own setting cannot carry the sheet's color either: it takes
  nine named accents. GTK lays the user's sheet over everything, the
  accent the system names included, so an accent a definition of the
  user's GTK 3 sheet gives is now kept over the system's, its
  selection with it, whether Automatic or GTK chose the scheme
  (`Scheme::accent_is_users`, set by `Sheet::scheme`; `accent_kept`
  since 2026-12-18). GTK 4's sheet,
  read where GTK 3's names no color, gives no accent of the user's own:
  libadwaita draws with its CSS variables, which its `@define-color`
  leaves as they are, so its applications wear the system's accent. A
  theme's own accent is replaced as before, and so is every other
  scheme's. The definition that gives a color is the one read, or,
  where it names another alone (`@name`), that one's: a theme's accent
  naming a selection the user's sheet defines is theirs, their accent
  naming the theme's (or itself) is not, and one mixing a color of
  theirs is whose sheet holds the mix. On GNOME, libadwaita's
  applications keep the accent of its settings over that sheet, as GTK
  3's keep the sheet's: Skwir wears the sheet's, as the user wrote it.
  Built from PR #44, merged 2026-12-12. Not read: a sheet that names
  its colors as CSS variables (`:root { --accent-bg-color: … }`), the
  way libadwaita reads them since 1.6, whose applications wear such an
  accent over the system's; Skwir's sheets are read for their
  `@define-color`s alone.
  - **Checked:** `an_accent_the_user_named_is_kept_over_the_system_s`;
    `an_accent_is_the_user_s_through_a_reference_to_theirs`;
    `gtk_theme`'s tests of the user's sheet (their accent, the theme's,
    a sheet naming a selection only, one Skwir cannot read, GTK 4's).
- 2026-12-18, **a file of the desktop's colors** (issue #47, built
  that night). Mandara, a shell drawn with gpui over Hyprland,
  niri, Sway, KWin and others, asked to ship Skwir as its file manager
  and to match Skwir to its own components' colors. Its palette
  (`MandaraPalette`: surfaces, the text on them, an outline, a primary
  and its ink, the outcomes) is made in its own process, from a theme
  or from the wallpaper, and reaches others only through the templates
  its Studio turns on, each off by default. With the defaults Skwir
  reads its look alone, from the portal (the amendment of 2026-11-23).
  Its author offered to write the palette in a file, in the format
  Skwir chooses, and took the draft as it was (Mandara writes one look
  at a time, its terminal's sixteen, no selection).
  - **Weighed:**
    - *Reading Mandara's own palette, as Omarchy's `colors.toml`* (the
      amendment of 2026-11-07, point 3): there is no file to read, and
      a format each shell keeps for itself is what that amendment kept
      out (three formats, each moving).
    - *Asking Mandara to turn its GTK template on where it ships
      Skwir:* every GTK application would wear Mandara's colors, the
      user's choice that Mandara's Studio keeps apart, not a file
      manager's.
    - *A file named for Mandara, or for Skwir:* Mandara's would be
      written by Mandara alone, so Skwir would keep a reader for each
      shell; Skwir's would be read by Skwir alone, so a shell would
      write one for each application.
    - *A file of the desktop's, in a format neither names:* the roles
      every application has (a ground, its text, an accent, borders,
      outcomes), documented and versioned, written once by any shell
      for every application that draws its own controls; nothing else
      on the system changed. Taken, its draft kept in Skwir's tree
      until another project takes it up.
  - **Decided** (the format in `docs/desktop-colors.md`, version 1):
    1. **Where:** `$XDG_RUNTIME_DIR/desktop-colors.toml`, the
       session's, named for no application: the shell writes it as
       it starts and as its colors change, whole (written beside it,
       renamed in place), so a file of a shell no longer run is gone
       at the next login and never worn under another desktop.
       No runtime folder, no file.
    2. **What:** TOML, `version`, the desktop's `name`, a `light`
       table, a `dark` one or both, colors as `"#rrggbb"` (or
       `"#rrggbbaa"`, its alpha ignored: Mandara writes a color with
       an alpha so, and a look missing its ground is not read). Each
       look names `background`, `text` and `accent`, and may name
       `chrome`, `sidebar`, `text_muted`, `border`, `accent_text`,
       `selection` with `selection_text`, `error`, `warning`,
       `success` and the terminal's sixteen: `Base`'s fields, read
       as a scheme is (`Scheme`), what is missing derived
       (`Theme::derive`) or Skwir's own (`Kept`). Unknown keys
       ignored; a change of meaning is a new version, not read by an
       older Skwir.
    3. **First under Automatic:** where the file is there and read,
       Automatic wears it ahead of the desktop the session names
       (Plasma's scheme, LXQt's palette, a GTK theme, Omarchy's) and
       of the user's GTK sheet and Qt's platform theme, and Colors
       from says "Automatic (name)", the name as written. GTK, Qt and
       Skwir's palettes, chosen, are worn as before. Mandara runs over
       KWin too, where Plasma's scheme would otherwise be read.
    4. **Its accent kept** over the portal's, as an accent the user's
       GTK sheet names is (`Scheme::accent_kept`, the amendment of
       2026-12-10): the shell names it for its applications. The
       look and more contrast are the portal's still; with one look
       written, that look is the desktop's (`Schemes::one_look`).
    5. **Followed** as the shells' files are (`Own::followed`): the
       runtime folder is watched, and only this name read again, each
       time a file is put in place.
    6. **Guarded:** its pairs held to the contrast every scheme is;
       fonts and sizes not carried (ADR-117 reads them where they are).
  - **Consequences:** a shell that gives Skwir its colors needs no GTK
    or Qt template, and other applications may read the same file;
    Skwir keeps one more reader (`desktop_colors`, beside `omarchy`)
    and a draft format, whose changes are now another project's too.
    The runtime folder holds sockets that come and go: the watch
    there wakes the desktop style's thread for names it ignores, to
    be measured when built.
  - **Built** (2026-12-18): `desktop_colors` reads it (`Written`: the
    name, said "Automatic (Mandara)", and the looks), `Own::
    desktop_colors` puts it first in `read_colors`, the desktop's
    `followed` names it, and the UI takes the ink on the accent and the
    terminal's sixteen a scheme names (`Scheme::accent_ink`,
    `terminal`). The flag that keeps an accent over the system's is now
    `Scheme::accent_kept`, read under its old name in a style kept
    before. A sidebar color is the frame only where it lies under the
    files (ADR-123): a dark look's lighter one is stepped down from the
    files' ground, as a GTK sheet's is. A table's name is its look: one
    whose colors are the other look's is not read, and a name holding a
    character drawn as no character (a control, a format character that
    would turn "Automatic (name)" around) is refused.
  - **Checked:** `desktop_colors`' tests (each required key missing, a
    color either case or with an alpha, a wrong one, a terminal of
    fifteen, one look or both, a later version, a name too long or with
    a control character, a file too large);
    `the_colors_a_desktop_writes_come_first_and_are_followed` (first
    over the desktop's own settings, written again, removed, through
    `follow_on`); `a_desktop_s_colors_file_keeps_its_accent_ink_and_
    terminal`. In a window on Xvfb (debug build, no portal, a runtime
    folder of its own): the file written before the start worn (the
    files' ground `#16131a` and the borders `#4a4450` as written, the
    chrome `#1d1a22` moved to `#1e1b23` by `CHROME`), written again
    worn within seconds (`#0f2a1e`), removed, Skwir's own light look;
    Colors from said "Automatique (Mandara)". 2,000 names made and
    removed in the runtime folder cost the window 0.1 s of CPU (debug
    build) and no reading. Not checked: a real Mandara session writing
    it (its side, theHamdiz/mandara#397, not merged).
  - **Its `border`, a line drawn to be seen** (2026-12-18, the same
    day, seen under Mandara 0.56.0): the format asks 3:1 of a border,
    the contrast of a field's edge, and Mandara writes its `outline`
    there (`#7e8e92` on `#f3f8f8`, 3.17:1), a line its own cards never
    draw whole (its rims lay it at 12 to 45 %). Skwir drew it as its
    lines between areas and its cards' edges, which it draws near
    1.4:1: every card, dialog and field was outlined twice as dark as
    in Skwir's own look. The file's `border` is now `Scheme::outline`,
    and Skwir's lines are made from it (`theme::lines_from`): its color,
    as near the ground as Skwir's own lines (`Steps::border`); more
    contrast still guards them to 3:1. A `border` other sources name
    (GTK's `borders`, a Mac's separator) is as faint as their lines and
    is worn as before. The format's meaning is unchanged, its words
    clearer (`docs/desktop-colors.md`): still version 1, and Mandara
    changes nothing. Checked:
    `a_line_drawn_to_be_seen_makes_lines_as_faint_as_skwir_s` (the
    lines and a card's edge on the frame under 1.6:1, at Skwir's own
    ratio; 3:1 at more contrast; a faint `border` kept as named).
    Omarchy's `muted`, which Skwir wore as its lines, is the same kind
    of color: its terminals' bright black, btop's dividers, comments,
    and Obsidian's border, 1.48 to 5.22:1 on the ground in its 24 own
    themes (median near 2.3) where Skwir's lines stand 1.24 to 1.52:1.
    It is read as an outline too, and its lines made from it alike.
    By skwir-9d's review the same day, the outline also stays what it
    was given for: Skwir drew its controls' edges (fields, buttons'
    frames, segments, chips, dropdowns, a switch's track when off, a
    slider's track) in `border` too, and they had gone faint with the
    lines, a field's edge and an off switch from 3.2:1 to 1.4:1. They
    are drawn in a token of their own, `control_edge`: the desktop's
    outline (`Base::outline`) where it names one, else `border`, so
    Skwir's own look is unchanged. The lines are made from the outline
    in `Theme::derive`, and more contrast wears the outline itself,
    guarded to 3:1, for both.
    Amended 2026-12-19: that took in too much. Under Mandara, the view
    buttons and Settings' choices stood framed in 3:1 among the shell's
    own, which are filled and have no such frame. `control_edge` is now
    only the edge that alone shows where a control is: a field (a key
    being recorded too), a switch's track when off, a slider's track. A
    control known by its words, its icons or its fill (a button, a group
    of segments, a dropdown, a chip, a form's cards) is framed in
    `border`, as faint as the lines, for every desktop naming an outline;
    WCAG 1.4.11 asks 3:1 of what is needed to tell a control, which such
    a frame is not. More contrast still draws both at 3:1, and Skwir's
    own look, whose two tokens are one color, is unchanged.
