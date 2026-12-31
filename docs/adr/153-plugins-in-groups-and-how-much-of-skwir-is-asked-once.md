# ADR-153: Plugins in groups, and how much of Skwir is asked once

Status: accepted, 2026-11-28, on the user's answers (issue #15 asked for a
lite file manager; the user chose groups with a switch each over presets
by kind of user, the question at the first look of a window, asked of
current users too where they never chose a plugin, Everything said to be
what they had, what later versions add turned on or left off as the
answer said, a switch of its own, a group saying what it lacks rather
than what is installed answering for the user, and the question asked in
a toast that stays, as the updates question is). Built on Linux
2026-11-29, seen in a window on an X display of its own; compiled for
Windows and, but the window, macOS (`just check-cross`), run on
neither. Amended as built the same day (below): the state's keys,
questions that wait their turn, what a group lacks; and after its
review, where the settings file cannot be written; designed
2026-12-01, a group for models (AI, ADR-093). Amends ADR-010
(the Plugins page's headings) and ADR-045 (where a plugin from outside is
listed). The helpers in packages of their own, which this asks for, are
ADR-040's and ADR-041's amendment of the same day.

## Context

- **What a lite Skwir would save** (measured 2026-11-27, STATUS-LOG):
  the crates only plugins bring are 12.7 MiB of the binary's ~108 MiB of
  symbols; the window, core and platform alone are 73.4 MiB. With every
  plugin off but ops-basic, open-with, places and trash (39 of the 43 on
  by default), the idle own share fell by 5.9 MiB (128.9 to 123.1, Xvfb,
  lavapipe) and the first frame did not move. A plugin turned off never
  registers and its code is never read in (ADR-128). What a choice of
  plugins changes is the window: its menus, previews, places, settings.
  The disk is the helpers' (ADR-040, ADR-041).
- **Every plugin was on, and 46 is a long list.** The Plugins page heads
  them by `Plugin::category` (browsing, files, previews, desktop), which
  says what kind of contribution a plugin makes, not what a person wants:
  Previews holds 21, from PDFs to circuit boards. Someone who wants less
  turns plugins off one by one, if they find the page.
- **What lists of switches do elsewhere** (ADR-125's Exclusions): a
  category's own state, so that what a release adds to it follows the
  user's choice; its switch the master switch, rows ticked and dimmed
  while it is off. A preset written once as each item's value goes stale:
  an item added later comes on for someone who asked for less.
- **A group's switch is not the whole answer to later versions.** A group
  a release adds has no state of the user's yet, and a plugin added to a
  group the user kept on comes on with it: someone who asked for less
  would see the window grow by itself.
- **Installers ask** Typical, Minimal or Custom: a choice made without
  knowing the parts, and the parts for whoever wants them.

## Decision

1. **Every plugin built in belongs to one group** (`Plugin::group`, a
   `plugin::Group` of core's, in place of `Category`; no default, so a new
   plugin names its own). A group has a title and a line saying what it
   brings, both messages (ADR-139):

   | Group (`id`) | What it brings | Plugins |
   |---|---|---|
   | Essentials (`essentials`) | Browse, search, copy, move, rename, trash and open files; archives; thumbnails of pictures | ops-basic, places, trash, open-with, thumbnails, query, archives, updates |
   | Documents and reading (`documents`) | Read PDFs, office files, books, comics, Markdown, tables, data files, emails and fonts in the preview panel, and print them | documents, books, comics, djvu, markdown, structured-data, tables, email, fonts, print |
   | Audio and video (`media`) | Play music and films in the preview panel, with the desktop's media keys | media, playlists, mpris |
   | Maps, 3D and circuits (`maps-models`) | GPS tracks on maps, 3D models and prints, circuit boards | geo, map-tiles, models, circuits |
   | Tags and notes (`tags-notes`) | Tag, rate and comment files, as photo applications and TagSpaces do | tags, name-tags, tagspaces, xmp, folder-icons (ADR-156) |
   | Remote folders (`remote`) | Servers, cloud remotes, phones and cameras as folders | remote |
   | Finding and overview (`finding`) | Jump to the folders you use, a timeline, disk usage, searches answered from an index | jump, timeline, usage, skwird |
   | Power tools (`tools`) | A terminal under the panes, commands and custom actions, bulk renaming, the shelf, Git, checksums, hexadecimal, smaller copies, Vim keys, agents and scripts | terminal, shell, custom-actions, rename-bulk, shelf, edit-as-buffer, git, checksums, hex, shrink, vim, control, games (ADR-184) |

2. **A plugin is on when its group's switch and its own tick are both
   on.** The switch is a setting of its own,
   `plugin_groups.<group>.enabled`, on by default; the tick is today's
   `plugins.<id>.enabled`, by default `Plugin::enabled_by_default`.
   - Essentials has no switch: "Essentials only" cannot take away the
     window's keys, menus or sidebar. Its ticks stay.
   - A switch never turns on a plugin off by default (Vim keys, Agents
     and scripts): its tick is off until the user ticks it.
   - A group switched off withdraws its plugins as turning each off does
     (`plugins.set_enabled`'s lifecycle, on a worker); switched on, it
     brings back those ticked. A tick changed while its group is off is
     kept and counts once the group is on; the row says so.
   - Nothing is deleted by either: tags and notes stay in the files and
     beside them, a plugin's settings stay in the file.
3. **What a later version adds is turned on or left off as one switch
   says**, Turn on what later versions add (`core.later_plugins`, on by
   default, at the top of the Plugins page: "With this off, an update
   turns on nothing by itself; what it adds is marked New here.
   Essentials always come."). An addition is decided once, the first time
   a start finds it, and written as the setting it is:

   | Added | Switch on | Switch off |
   |---|---|---|
   | A plugin in Essentials | on | on |
   | A plugin in a group that is on | on | its tick written off |
   | A plugin in a group that is off | off with its group, on once the group is | the same |
   | A group | on | its switch written off |
   | A plugin off by default | off | off |

   - A plugin added to a group that is off is not written off: switching
     the group on is asking for what it holds, its newest included.
   - The switch changed later acts on what comes after; what came while
     it was off stays as it was written, a tick away.
   - **What is known** is kept in the state file (`plugins.known`, as
     `skwird.volumes` keeps the drives asked, ADR-150): each plugin and
     group a start found, with the version that first found it. The start
     that first keeps it, a new user's first or the first after the update
     that brings this, records everything there as known with no version,
     so nothing is an addition then. A former id (`Plugin::former_ids`)
     is known as its plugin.
   - A row or a group whose first version is the one running says New on
     the Plugins page.
4. **Plugins from outside Skwir belong to no group.** They are listed
   under a heading of their own, From outside Skwir, with no switch: their
   tick alone, off until the user turns each on (ADR-044, ADR-045), so
   rule 3 never turns one on. The manifest's `category` is still read
   (the protocol does not change) and no longer shown.
5. **Skwir asks once how much of it to use**, at the first look of a
   window of the user's own (`App::looked_at_own`, never in a window
   answering another program's dialog, ADR-141), where the settings hold
   no choice of plugins (no `plugins.<id>.enabled`, no
   `plugin_groups.<group>.enabled`, no `core.later_plugins`) and the state
   file says it was never asked (`plugins.asked`). This holds for a new
   user and for one who never changed a plugin; one who did knows the
   Plugins page.
   - Never asked by `skwir view`, `skwir cmd` or `skwir mcp`, nor where the
     settings file cannot be written (the answer could not be kept), nor
     by `AppConfig::ephemeral`, nor by a build that holds no group but
     Essentials (nothing to choose).
   - What is installed never answers for the user (rule 8): every group's
     plugins are in the one binary, whatever packages are installed.
   - Counted asked as it is shown; closed unanswered is Everything, as it
     was. One window asks; answered there, it goes from the others.
   - **A toast that stays**, as the updates question and a drive's index
     are asked (`App::ask_quietly`, ADR-142, ADR-150): it waits for a look
     of the user's own, one question at a time, and stays until answered
     or closed. The window has opened on its folder with every group on,
     so nothing waits for the answer.
6. **One message, the same for a new user and a current one** (all is
   on for both): "Skwir has many features, all on now. Keep them all, or
   start from the essentials? You can change this at any time in
   Settings › Plugins." Its buttons:
   - **Keep everything**: every group's switch and `core.later_plugins`
     written on.
   - **Essentials only**: both written off, then an info toast with Undo,
     which writes them back on: "Everything but the essentials is off.
     Tags stay on your files, and a group turned on again comes back as it
     was."
   - **Choose…**: Settings › Plugins (rule 7), every switch as it is, on;
     what the user switches there is the answer.

   None sets a tick. Asked once (rule 5), the question is not asked again,
   whatever Choose… leads to.
7. **The Plugins page:** rule 3's switch first; then the plugins by group,
   Essentials first, the groups by name, From outside Skwir last. Each
   heading has its switch (none for Essentials and From outside Skwir),
   its line, a count ("7 of 10 on"), and is folded when the page opens, a
   click unfolding it, as the Exclusions page's categories are. The
   page's filter finds a group by its title and line too, and unfolds it.
   No preset buttons there: the switches are the presets.
8. **A group says what it lacks**, on the Plugins page: under its line,
   one line for each program or library a plugin of it needs that is not
   installed, saying what stops and what to install ("Playback needs
   skwir-media, not installed"; "Smaller copies need skwir-print"). A
   helper of Skwir's is named by its package (ADR-041's amendment of
   2026-11-28: a group's own are `skwir-<group id>`; on Nix, its flag,
   ADR-124), anything else by the name its requirement gives. Gathered
   from the plugins' requirements (`Plugin::requirements`), probed on a
   worker when the page opens, never at registration or while drawing; a
   plugin's row says its own, as today.
   - What is missing never switches a group off, hides it, or changes what
     the question offers or answers. Every plugin is in the binary and most of
     each group works without what it lacks (Everything with no optional
     package installed still reads PDFs, Markdown, tables, books and
     comics, keeps tags, shows maps, runs Git and the terminal). And an
     optional package not installed says nothing of what the user wants:
     pacman installs none.
9. **Commands, as every user action is one:** `plugins.set_group
   { group, enabled }`, allowed as `plugins.set_enabled` is (ADR-044);
   `plugins.list` gives each plugin's group, whether its group is on and
   whether it is New; `plugins.groups` lists the groups, each with its
   switch, its count, whether it is New and what it lacks (rule 8).
   `core.later_plugins` is a declared setting, set as any is.
10. **Checked by `crates/skwir/tests/plugins_toggle.rs`:** every plugin
    built in names a group; a group switched off withdraws each of its
    plugins without a trace and switched on brings back those ticked;
    no switch turns on a plugin off by default. Core's tests hold rule 3
    (each row of its table, a start that first keeps what is known adding
    nothing, a former id known), rule 5 (asked only with no choice of
    plugins and never asked before, never where the settings cannot be
    written, counted asked once shown) and rule 8 (a group's lacks
    gathered from its plugins' requirements, none switching it).
11. **A plugin off by default is offered where this system has a use for
    it** (amended 2026-12-31, on the user's choice for a place of games,
    #82: off with the essentials, otherwise suggested where games are
    found). The plugin says what to look for (`Plugin::suggested`), and
    Skwir looks once a start, on a worker, at the first look of a window
    of the user's own. Found, it is offered in a toast that stays, with
    one button that ticks it.
    - Each plugin once ever, counted as it is shown; closed is no. One
      plugin a start, and none in a start that asks rule 5's question.
    - Never to who chose less or chose already: its group off, "Turn on
      what later versions add" off, or its own tick ever set.
    - What is found answers nothing by itself (rule 8 stands): only the
      user turns it on.

Rejected:
- **Presets by kind of user** (photographer, developer, writer): they
  guess who the user is, overlap, and are each a list to keep as plugins
  come.
- **A preset written as every plugin's tick**: a plugin a release adds
  would come on for someone who chose less.
- **The groups' switches alone for later versions**: a group a release
  adds would come on, and so would a plugin added to a group kept on.
- **One setting naming the answer** (an edition, Everything or
  Essentials, the groups departing from it): Choose… names neither; a
  switch about what comes says what it does.
- **Additions decided at each start rather than once**: changing the
  switch would then turn on or off what the user already had.
- **Asking only a new user** (no settings, no state file): current users
  who never found the Plugins page would never hear of it.
- **Answering for the user from what is installed** (Essentials only, or
  no Everything, where optional packages are missing): nearly every
  user of the AUR's packages would look minimal, and most of every group
  works without them.
- **A binary of the essentials alone** (the other plugins compiled out by
  Cargo features): about 13 MiB of the binary's 122, for a second build
  or a second package base on the AUR. The disk is the helpers'.
- **Essentials as the default**: a new user would not find what Skwir
  does beyond other file managers.
- **A dialog before the window**: it stands between the user and their
  files.
- **A card above the files, with a Choose… view of its own** (the first
  draft): a way of asking beside the toasts every other question of
  Skwir's is asked in, and a second list of the groups to keep beside the
  Plugins page. Its words for each answer are the toast's one message and
  the page's lines.
- **Installing modules from the window**: a store, signatures and a new
  use of the network; the AUR has no repository that PackageKit reaches.
- **Plugins as WebAssembly modules or shared libraries to make Skwir
  smaller**: the plugins are about a tenth of the binary, and what they
  call stays in the host. The module world gives a plugin three host
  functions (ADR-046) where the plugins built in call some 120 of
  `App`'s, and views stay native; Rust has no stable ABI for libraries
  loaded at run time.
- **`plugins.groups.<group>` as the switch's key**: `plugins.<id>` is a
  plugin's, and a plugin from outside may take any id not reserved.

## Consequences

- Current users who never changed a plugin are asked once, at the first
  look after the update that brings this; the release notes say so.
- Someone who chose Essentials only sees the window grow only by what
  Essentials gains; what else a version adds waits on the Plugins page,
  marked New.
- `Category` goes; ADR-010's headings are the groups. A new plugin names
  its group where it is written.
- `docs/invariants/settings.md` says rules 2, 3, 5 and 8 once built.
- New words: eight groups' titles and lines, From outside Skwir, New, rule
  3's switch and its line, the question and its answers, what a group
  lacks.
- How much is installed is the packages' (ADR-041's amendment of
  2026-11-28: `skwir-minimal`, `skwir-base` since 2026-12-06, `skwir`,
  `skwir-full`, and a package by group); how much of the window is the
  user's, here.

## Amendments

### 2026-11-29: as built

- **Keys.** What the starts found is `core.plugins_known` and whether
  the question was asked `core.plugins_asked`, both in the state file,
  in place of `plugins.known` and `plugins.asked`: `plugins.<id>` is a
  plugin's, as this ADR rejects for the switch. The switch is
  `plugin_groups.<group>.enabled` as decided, undeclared like a tick,
  followed when changed by hand (`plugin::is_choice_key`,
  `PluginHost::settle`) and held by `settings.check`.
- **Questions wait their turn** (rule 5). The window held one question
  that stays, which another owner's replaced: asked once, this one would
  have been lost to the updates question or a drive's. The toasts now
  keep a queue (`ToastState::standing`): an owner asking again replaces
  its own where it waits, another's stands behind the one drawn. Seen in
  a window: the question stood once the draft translation's notice was
  closed. Counted asked as it is shown, as rule 5 says, not as it is
  queued: the window tells the core the first time it draws it
  (`App::question_drawn`, for what `App::ask_quietly_counted` was given),
  so one that waited and went unseen with its window is asked at the next
  start.
- **What a group lacks** (rule 8) is its plugins' helpers of skwir's own
  not found (`Requirement::helper`, which `process::Worker::requirement`
  sets), each once with what stops; an engine another of its plugin's
  stands in for (`Requirement::alternative`: the PDF and DjVu engines,
  MuPDF beside the built-in books' engine) only where its plugin names
  others and none is found, and then in one line naming them all, any
  one of them doing ("… not found — Documents: install one of them"). A
  heading says what it lacks as a plugin's row does ("skwir-print-worker
  not found — Smaller copies"), muted while its group is off. A program
  of the system's that skwir uses
  where installed (LibreOffice, ImageMagick, ffmpeg, GStreamer's bad and
  ugly sets) is said on its plugin's row alone: on every group's line it
  would stand for nearly everyone. Until the packages are split
  (ADR-041), a lack names the helper's program, not its package.
- **Only the window's start** keeps the record and asks: `take_stock`
  before its plugins are added, `found_all` after; `skwir view`,
  `skwir cmd` and `skwir index` decide alike in memory and keep nothing
  (`take_stock_apart`, amended 2026-12-01 below). A tool that starts a window over empty
  settings to measure or picture it (`idle-pss.py`, `startup_order.py`,
  `readme.py`) seeds `core.plugins_asked`.
- **Not built:** Changed by you listing the groups switched off with a
  way back. The New mark is tested, not seen in a window (it needs a
  later version's start).

### 2026-11-29: a settings file that cannot be written

On the user's answer after the review (PG-1). As built, rule 3 decided
nothing where the settings file cannot be written (Home Manager's link,
ADR-124; with `programs.skwir.mutableSettings`, ADR-055 and ADR-056, the
file is writable and the record is kept as anywhere else: what follows
is for the read-only default): a later version's plugins came on there whatever
`core.later_plugins` said, and the record, which the state file keeps,
then counted them known, so they stayed on. The switch's own words say
"an update turns on nothing by itself", wherever it is declared.

- **Decided all the same, in memory, at each start.** With a record to
  decide against and `core.later_plugins` off, an addition rule 3's
  table writes off (a plugin in a group that is on, a group added) is
  held off for that start alone (`PluginHost::unkept`), while the
  settings say nothing of its tick or switch. Nothing is written in the
  settings, and the addition is left out of the record, so the next
  start decides it again; the first start that can write it writes it
  as rule 3 says and records it.
- New until then: it is an addition at each of those starts.
- What the user sets (in the file, as Home Manager declares it, or in
  the window for that start) wins over the start's decision.
- Unchanged: the first record adds nothing, the settings writable or
  not; the question of rule 5 is still never asked where its answer
  could not be kept.

### 2026-12-01: a start without the window decides too

On the user's answer after the review (CO-7). Only the window's start
took stock: a start without it (`skwir cmd` with no window running,
`skwir view`, `skwir index`) added a later version's plugins as their
own defaults say. Where the settings file can be written, the window's
first start after the update writes its decision, which the others then
read; before it, and wherever the file cannot be written (Home
Manager's read-only default), a script or a viewer ran with plugins on
that the window holds off.

- **Every start decides, the window's alone keeps.** A start without
  the window takes stock too (`PluginHost::take_stock_apart`) and
  decides as rule 3 says, in memory alone (`unkept`), the settings
  writable or not: nothing is written in them, no record is kept, and
  nothing is asked. The window's start writes and records as before.
- So a script, a viewer, the index's reader and the window agree on
  which plugins are on.


### 2026-12-01: a group for models, AI (designed)

On the user's choice while the indexing and AI design was brought up to
date (ADR-089 to ADR-095). Phase 7 adds each plugin to its group as it
builds it: the same night, `index` and `fulltext` in Finding and
overview, `cleaners` in Power tools; the AI group waits for its first
plugin (`ai`, step E).

- **A ninth group, AI** (`ai`): "Ask models to suggest tags and
  descriptions, sort files into folders and read searches in your own
  words". Its plugins are `ai` (the model providers, ADR-093), `suggest`,
  `organize` and `agent`, each off by default: rule 3's table brings
  the group with its switch on and none of them until ticked, so no
  version turns a model on by itself. Its package is `skwir-ai` (rule
  8), carrying `skwir-infer-worker`.
- **What finds files is not AI:** `index` and `fulltext` join Finding
  and overview, on by default and reading nothing of their own until
  indexing is turned on (ADR-092, 4); `semantic` joins it off by default, its first
  tier needing no provider (ADR-094); `cleaners` joins Power tools.
  Switching AI off never turns a search off.
