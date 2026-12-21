# ADR-044: The permission layer: what a plugin may do, what an agent may run, what never leaves

Status: accepted, 2026-10-07 (Phase 6, second step); point 5 added the
same day. Amends ADR-043: agent calls go through it. Built. Amended
2026-10-25 (no host reached unasked), 2026-11-08 (ADR-125: the private
folders are exclusions) and 2026-11-21, after review (decisions 3 and
4: what a command's arguments make it do, ADR-145, 3; what keeps the
user's preference asks an agent first) and 2026-12-21 (settings only the
user changes, and commands an agent asks for only where one is on): see
Amendments.

## Context

Phase 6 opens Skwir to code it does not ship: agents (ADR-043), plugin
programs (ADR-045) and modules (ADR-046). The plan asks for a permission
layer before any model provider: capabilities per plugin (read
contents, write, network, spawn processes) and per-folder policies
("never leaves this machine" for `~/.ssh` or a `.private` marker).
Each kind of code can be held to a different degree:

| Code | Reaches | So the layer can |
|---|---|---|
| Built-in plugin | everything (native, in-process) | only state what it does |
| Plugin from outside | only what its host hands it | enforce its declaration |
| Agent | the window's channel, one command at a time | check each call and each answer |

## Decision

1. **Capabilities** (`Plugin::capabilities`): `read` file contents,
   `write` (through a plan), `network`, `programs`, shown on the Plugins
   page with an outside plugin's origin (`Plugin::origin`). A built-in
   plugin declares truthfully. An outside plugin, off until turned on,
   gets what its manifest declares, enforced: a read without `read` or
   a plan without `write` is refused; a program without `network` has
   none; a module never has it.
2. **Private folders** (`permissions::Privacy`, Privacy page,
   `privacy.*`) never leave this machine: the listed folders (default
   `permissions::DEFAULT_FOLDERS`: `~/.ssh`, `~/.gnupg`,
   `~/.password-store`, the keyrings, `~/.pki`, `~/.aws`, `~/.kube`,
   `~/.docker`, `~/.netrc`) and any folder holding a `.private` file,
   with everything under them.
   - An agent's call naming one is refused; its answers lose every
     object whose `path` is private and every string naming one
     (`Checker::redact`).
   - An outside plugin is never handed one (provider answers nothing,
     command refused).
   - Built-in plugins are Skwir: they show these folders to the user.
3. **Each command declares its effect** at registration
   (`command::Effect`, `register(..).reads()`…): `reads`; `shows`
   (changes only what the window shows); `keeps` (changes how it shows
   things and keeps that as the user's preference; added 2026-11-21, see
   Amendments); `plans` (changes files only by plan); `acts` (anything
   else: a setting, the sidebar, the clipboard, a program, an undo);
   `user_only` (answers what the window asked the user, or presses for
   them: a review's Apply, a menu item, the focused button). Undeclared
   means `acts`. `ui.*` commands are user only unless `commands.rs`
   lists them as showing, keeping or acting. A command whose arguments
   make it do more says so by them (`Declared::effect_by`: `sort` given
   `folders_first` keeps), which only raises what it declares
   (`CommandSpec::effect_with`, the stricter of the two; amended
   2026-11-21).
4. **An agent's call** is let do what the command does with the
   arguments given (`permissions::for_agent_call`, enforced by the
   control plugin; its tool is listed by what it declares, `for_agent`,
   and never as read-only where its arguments may make it do more):
   reads, shows and plans run (plans go to review); keeps and acts run
   once the user allows it in the review queue ("An agent asks to run
   …", Allow or Refuse: `App::ask`); user only is refused and not
   listed. A script (`skwir cmd`) is the user's own and exempt.
5. **What an agent counts** (2026-10-07, after the first MCP trial).
   Redaction removed names, not counts: a content search answered
   `total: 1` with the private match removed, so an agent could probe a
   private file word by word. Now an agent's call runs as an agent's
   (`permissions::as_agent`, a scope on its thread): its selection
   (`App::targets`, `selected_refs`) holds no private file, and commands
   that count or gather a pane's entries (`entries`, `tags.list`, the
   timeline's histogram, the map's points, bulk rename's preview) leave
   out `App::withheld(pane)`, as if the window had no private files.

## Consequences

- An agent cannot apply its own proposal, answer a question it caused
  or press a button. Without the user's Allow it cannot undo, change a
  setting, turn a plugin off or start a program. Its tool list marks
  which tools ask first and which are read-only.
- Redaction happens in one place (the channel), by what an answer
  names, so new commands need nothing to hide private names. Gaps:
  - a title naming a folder private only by marker is not caught
    (markers are checked on paths, not in text);
  - a new command that counts a pane's entries must ask
    `App::withheld`; forgetting leaks how many private files exist, not
    their names.
- Background totals over a folder (the timeline's subtree histogram,
  Usage's sizes) include private folders for whoever asks: an agent can
  learn how much they hold and when it changed, never names or
  contents.
- A command that forgets to declare its effect makes agents ask first
  (a bother, not a leak); a window command that forgets is refused to
  agents.
- Model providers (Phase 7) are code from outside: same rules, no
  private file.
- A built-in plugin's capabilities are its word, tested by review, not
  the host.
- Control (ADR-043) stays off by default: an agent driving the window
  is the user's choice, now made with this layer in between.

## Amendments

- 2026-10-25: a path an agent names that looking up would make the
  system reach another machine the user is not on yet (below an
  automount point nothing is mounted on: Linux's `-hosts` maps and
  systemd's automount units, macOS's `/net`; on Windows a share by its
  server's name, `\\host\share`, not connected) is refused before
  anything reads it, saying the user opens it in skwir first; the
  privacy check never reads one (it is private, unchecked), nor an
  automount point's own `.private`, a machine's name there. A server
  mounted already is not another machine (its mount stands where the
  automount point was): its paths are checked in its lane
  (`docs/invariants/remote.md`). On Windows a share by its server's
  name is refused connected or not, which the system does not say
  unasked; a drive letter mapped to one is this machine's. Before, the check
  itself mounted what an agent named, from whichever host it named. The
  same rule the terminal follows for the paths it finds (ADR-029's
  amendment of 2026-10-14, `fs::volume::Here`).
- 2026-11-08 (ADR-125): the private folders are the exclusions kept
  from agents, on the Exclusions page: skwir's own (Secrets: `~/.ssh` and
  its like, the `.private` marker) and the user's, names, globs and
  regexes on every folder of a path, a name beside its tool's file, as
  well as paths. `privacy.folders` and `privacy.marker` are read among
  them while a 0.3.1 file holds them. Only the user lowers privacy: a
  settings change that would take the agents role from a folder is
  refused to an agent's call and asked about in the dialog.
- 2026-11-21 (after review): the window's commands that change how it
  shows things and keep that as the user's preference, for every window
  and every later start (a text size, a column or a caption shown, the
  view buttons, a switch of the preview's or the player's), were declared
  `shows` and ran for an agent unasked, though decision 3 counts a
  preference as acting; so did `sort` given `folders_first` before
  `Declared::effect_by`. They are `keeps` now (`Effect::Keeps`,
  `.keeps()`; the window's are `commands.rs`'s `KEEPS`): an agent's call
  asks the user first, as for what acts, and the window runs them at
  once behind a plan being made, as what shows, since they change no
  file. What a command's arguments make it do only raises what it
  declares (`CommandSpec::effect_with`, the stricter of the two). And a
  window command asked from elsewhere that an agent runs unasked keeps
  no preference, whatever it runs (`settings::keeps_here`, asked before
  the window keeps one: `settings::remember_all`, the view buttons), so
  a command its list forgot fails safe. `show_companions` (hidden files
  shown in the pane, and Show companion files turned on for every
  folder) would fit `keeps`, yet stays `acts`: it changes the user's
  setting through `settings.apply`, as acting does, and it waits behind
  a plan being made, as it did in 0.5.1, where a `keeps` command would
  run at once; an agent's call of it asks first either way.
  `remote.keep_as_server`, declared `shows`, keeps a server in the
  Network section and takes a bookmark out: it acts, as making a
  bookmark does. The rule by the arguments came with ADR-145, 3 (the
  same day): an agent's call is gated by what it does with the
  arguments given (`permissions::for_agent_call`), where it was gated by
  the declaration alone (`for_agent`, which now only lists the tool), and
  a tool whose arguments may make it do more is not listed read-only.
- 2026-12-21 (ADR-172, 15): what lets agents do more is the user's alone
  to turn. A setting declared `SettingSpec::for_the_user_alone` is changed
  in Settings only: a call from elsewhere that would change it, an agent's
  or a script's (which an agent may run), is refused, never asked about.
  A command declared `Declared::for_agents_where` names such a setting:
  while it is off, no agent runs it and none is listed it; on, its effect
  decides as for any (a plan proposed, an act asked about each time). A
  setting that is not declared (its plugin off) counts as off.
