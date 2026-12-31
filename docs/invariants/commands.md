# Command invariants: commands, agents, plugins from outside

Read this before adding a command, or changing the `control` plugin, the
permission layer, `skwir-plugin-api` or `skwir-extend`. It is binding,
like `AGENTS.md`. ADR-043 (agents and scripts), ADR-044 (permissions),
ADR-045 to ADR-047 (plugins from outside) hold the reasoning.

## Commands are the one surface

- Every user action is a command (`skwir_core::command`), shared by the
  keymap, the palette, the CLI, the MCP server and agents.
- **Applied at once, or reviewed.** A user's single action applies at
  once, undoable. Batch results, and anything from a background task or
  an agent, go through `App::propose`. Two continue what the user did,
  and are never a new action:
  - a stopped action that goes on by itself once its server answers
    again (ADR-080, 9);
  - the end of a move that another application made by copying Skwir's
    cut, asking for the originals to go (Windows' delete-on-paste,
    ADR-062, 8). The user asked for that move by cutting and pasting.
    The program asks the clipboard's owner for the plan
    (`clipboard_cut_pasted`, Windows alone) and applies it at once,
    unreviewed and with no Undo (`op::EndMove`), with a window up or none.
    Only the system's clipboard asks it: no agent or script runs it
    (never from elsewhere, below).

  One is allowed by a switch, off until the user turns it on: notes
  synced from the user's other machines (`notes-sync.automatic`, ADR-181,
  6). Its plans are marked `Plan::by_itself`: applied at once, passed over
  by Undo, listed and taken back in the History, unsaid once done. What
  it could lose (a folder's first sync, notes gone that Skwir did not
  remove) waits for a review all the same. No other background work takes
  this way without an ADR.
- The shell's own commands (`ui.*`) are declared in the registry like
  the rest (`commands.rs`, owner `ui`: a title, what it does, the schema
  of its arguments) and carried out by the shell. A plugin may bind keys
  to them.
- **What is asked from a pane names it** (ADR-154, 2): the shell gives
  a core command that takes a `pane` and names none the pane it is asked
  from (`Shell::run`, `name_pane`), from a key or a menu as from a
  toolbar button (`toolbar::invoke`); a menu runs its items on the pane
  it was opened for (`MenuState::pane`). The active pane
  (`App::pane_or_active`) is what an agent or a script naming none gets,
  never the Folders pane, which is no tab's.
- Every command is checked before it runs (`CommandRegistry::check`): an
  unknown name or an argument the command does not take is refused, never
  guessed. A user's shortcut is checked against the declarations when a
  save adds or changes it; one stored unchanged whose command nothing
  registers waits for its plugin, bound to nothing (ADR-024).
- A path in a command's JSON arguments is an `os_path::PathArg`, made
  and read as one: serde refuses a `PathBuf` whose name is not UTF-8,
  and `json!` panics on it (a folder's menu once did, on the window's
  thread).
- A caller in this process holding typed arguments (the window's views:
  hydration, a rubber band) dispatches with `App::dispatch_args(name,
  args)`. A command registered with that type (`register::<A>`) is
  handed them as they are, with no JSON made; any other registration of
  the name gets them as JSON. The handler, the thread and the panic
  guard are the same as for `dispatch`, so the command surface is
  unchanged; an agent's or a script's call still arrives as JSON.
- **Forms (ADR-024).** Arguments that make a command one thing to do are
  declared with its title (`Declared::forms`: `sort {"key": "size"}` is
  Sort by size), and every list of actions calls it so
  (`keymap::title_words`). A key that runs a command with arguments has a form
  for them, where the command is declared;
  `crates/skwir/tests/keymap_titles.rs` holds it for every built-in key
  and that no place lists two actions under one title. Only a title
  naming what an argument names elsewhere (a folder, a view, a choice's
  own title) is worked out instead. Forms that follow what the user
  keeps are set again as it changes (`CommandRegistry::set_forms`: a
  toggle of each pinned tag, `tags.toggle {"tag": "draft"}`, Toggle tag
  “draft”), and every list reads them as they stand when it opens; no
  key is given them, the user binds one in Settings.
- **Topics (ADR-100).** Every command names what it is about where it
  is registered (`command::Topic`, an argument of `register`): F1 lists
  keys under it, agents read it. A plugin from outside says it in its
  manifest (`topic`), else its category's. A new topic takes a place in
  `Topic::ALL`, F1's order.
- **In a dialog's window (ADR-144).** A window answering another
  program's Open or Save dialog offers what finds and chooses a file.
  One answer says how it takes a command run with its arguments
  (`App::in_dialogs`, `command::InDialogs`: offered; run only where the
  window's parts ask it, data and `asked_only`; or not), and every way
  to run a command there asks it through `Shell::in_window` (its
  `runs_here` and `offers`): keys and F1's list, the palette, menus
  (`Shell::open_menu`, the one way a menu opens), toolbar buttons and
  popups' rows (`toolbar::menu_part_elements`), the address field's
  rows, pickers' choices, Properties' links, toasts' buttons, and what
  the window asks of itself. Never test for the dialog beside a feature,
  nor match a command's name for it in the shell: what a surface shows
  is told by the commands it runs. One command alone is the window's
  own there, and `Shell::in_window` offers it by name: `open`, the
  dialog's answer, carried out by the window whatever plugin registers
  it (`Shell::chooser_open`, ADR-144, 1); none other is added so.
  - A command is offered by its topic (`Topic::in_dialogs`), but what
    changes files (`Effect::Plans`) and what opens another program
    (`Declared::opens_elsewhere`) never by its topic alone
    (`CommandSpec::in_dialogs_by_default`). It says otherwise where it is
    registered (`Declared::in_dialogs`, `not_in_dialogs`; the shell's in
    `commands::IN_DIALOGS`, `NOT_IN_DIALOGS`, `OPENS_ELSEWHERE`, each held
    by a test to say the opposite of its topic and effect), or by its
    arguments (`Declared::in_dialogs_by`, the shell's in
    `commands::dialogs_by`: `ui.layout` of the split's panes, `ui.view` of
    a lens; the core's `tab.new` where it names a place, which a window of
    one tab opens in place, `WindowTabs::holds_tabs`), which may also say
    it runs where it is asked and is listed nowhere (`InDialogs::Asked`:
    the sidebar's Ctrl+Enter, the middle click's key, does what the click
    does there, Enter's, as `tab.new` naming a place does). A menu draws
    a row that runs where it is asked (a switch's save of a setting), so
    the place menu's Open in New Tab is left out by the window's shape
    (`holds_tabs`, as the tab strip), whatever command opens the place.
  - A command that runs another with its arguments says so
    (`Declared::leads_to`: `ui.choose`'s source and choices, `ui.ask`'s
    command, `ui.preview_invoke`'s), and is offered only where that one is.
  - What a dialog offers that changes files or opens a program is listed
    in `crates/skwir/tests/dialogs_offer.rs`: a new one says why there.
  - A plugin from outside's commands are never offered there, whatever
    its manifest says they are about (`skwir-extend`'s `commands.rs`,
    `not_in_dialogs`): a program or a module may change files or start
    programs, which the host cannot tell, and the manifest cannot yet say
    a command is fit for a dialog.
  - A key whose command the window does not run does there what it would
    with nothing bound (`Shell::on_run_command` lets it go on), and F1
    lists it nowhere.
- **In a viewer's window (ADR-151, 5).** A window viewing files (`skwir
  view`) offers what shows the file and acts on it without changing it,
  by the same kind of answer (`App::in_viewer`, `InDialogs`), which
  `Shell::in_window` asks there for every surface, as in a dialog's
  window: the window's menus and More's rows (`Shell::items_run_here`,
  in every window), buttons, keys, pickers, prompts, toasts' buttons.
  - A command is offered by its topic (`Topic::in_viewer`: the preview,
    the player, the window's own parts), but what changes files never by
    its topic alone (`CommandSpec::in_viewer_by_default`). It says
    otherwise where it is registered (`Declared::in_viewer`,
    `not_in_viewer`; the shell's in `commands::IN_VIEWER` and
    `NOT_IN_VIEWER`, each held by a test to say the opposite of its topic
    and effect): Open With's rows and picker and Print… say they are
    offered; the pinned player and the parts of a window a viewer does
    not draw (the sidebar, Activity, what F6 goes round) say they are
    not. What opens elsewhere is offered by its topic there.
  - What leads to another (`Declared::leads_to`) is offered only where
    that one is, as in a dialog's window: an item of the preview's menu
    runs what it names (Print… yes, Reduce Size… no).
  - Never a list of commands' names in core or the shell beside it: a
    plugin says it of its own commands. What a viewer offers beyond its
    topics, and what it offers that changes files, is listed in
    `crates/skwir/tests/viewer_offers.rs`: a new one says why there.
  - A plugin from outside's commands are never offered there
    (`skwir-extend`'s `not_in_viewer`), as in a dialog's window.
- **Families (ADR-100).** Forms of one command that only go elsewhere
  share a family (`Form::in_family`: Extend the selection up, down, to
  the first item): F1 lists its keys on one row, in the forms' order.
  The shell's are in `commands::FAMILIES` and `cursor_forms`.
- **Repeats (ADR-066).** A command runs once for each press of its key
  unless it declares when a key held down runs it again, by its
  arguments (`Declared::repeats`; `command::always` for one that only
  steps): a step along something, never an act or a switch. The rule is
  not said to agents: only keys repeat. A plugin from outside cannot
  declare one yet.
- A new `ui.*` command is declared in `commands.rs`; the test of the
  declarations covers its keys, forms and palette entries. The palette
  offers the shell's commands as `UI_COMMANDS` lists them, each with the
  arguments that make it one thing to do; those and the keys' own
  (`KEY_FORMS`) are the commands' forms.
- **One thing, one command, one title.** The palette (`palette::offered`)
  offers each core and plugin command as it is and each of its forms
  (a sort only by what a column shows there, as the View menu offers
  it), never what is data, and a setting by its page, section and title.
  `keymap_titles.rs` holds that no two of its entries read alike. A
  shell command that only ran a core one for the pane is that core
  command instead (`toggle_hidden`, `sort`, `tab.open`): a pane's button
  names its pane, a key acts on the active one.
- A `ui.*` command dispatched from elsewhere (an agent, a script) waits
  for the window (`App::request_front`), and from the window it is
  carried out by the shell itself (`Shell::run_ui`): a command the core
  answers (a list, a choice written on a worker, what a notice's Undo
  runs) is never named `ui.*`, which the window would refuse as not
  carried out (the dialogs row's `dialogs.choose`, ADR-141).
- Mutating commands return a `Plan` ([operations.md](operations.md)). No
  command applies a plan it makes or is given (`apply_plan` hands it
  back): the caller decides. A plugin that must know when a plan it
  returned applied hears it by the plan's id (`Executor::observe_plans`),
  never by what its steps describe.
- **Effects (ADR-044).** A command says what it does when registered
  (`command::Effect`: `register(..).reads()`, `.shows()`, `.keeps()`,
  `.plans()`, `.user_only()`); this decides what an agent may run. A
  command that says nothing acts, and an agent's call of it asks the user
  first. One that changes how the window shows things and keeps that as
  the user's preference, for every window and every later start (a text
  size, a column shown, a switch of the preview's), keeps: an agent's call
  of it asks the user first too, while the window runs it at once behind
  a plan being made, as what shows (`planning::turn`). One whose
  arguments make it do more says so by them (`Declared::effect_by`:
  `sort` given `folders_first` keeps the user's setting), and an agent's
  call is let do what it does with the arguments given, never less than
  it declares (`CommandSpec::effect_with`, `permissions::for_agent_call`):
  a preference changes only behind the ask of the command that keeps it,
  never under another's gate. A window command (`ui.*`) is the user's
  alone unless `commands.rs` lists it among those that show, keep or act:
  one that answers a dialog or presses for the user must never be an
  agent's. One asked from elsewhere that an agent runs unasked keeps no
  preference, whatever it runs (`settings::keeps_here`, asked before the
  window keeps one: `settings::remember_all`, the view buttons): a
  command its list forgot fails safe. Another
  program's Open or Save dialog is answered by the user alone
  (`ui.chooser_*`, ADR-141, 8), and what answers those dialogs is chosen
  by the user alone (`dialogs.choose`, `.user_only()`): an agent can
  neither choose for another program nor see what it asks. The window
  answering a dialog is out of reach of every call from elsewhere, an
  agent's or a script's (`permissions::from_elsewhere`, set by the control
  plugin): listed nowhere (`window.list`, `tab.list`), refused when its
  window, a tab or a pane of it is named (`App::names_a_dialog`, in
  control's `run`), and never the active window such a call acts in for
  want of naming one (the workspace's active window for it is the one used
  last of the user's own). The player's `player.request` (play, pause,
  seek, the volume) shows: sound from the window is the window's, so an
  agent plays and sets the volume unasked, as the media keys do (decided
  2026-10-24).
- **An agent's only where the user's switch says so** (ADR-044, amended
  2026-12-21). A command declared `.for_agents_where(setting)` is refused
  to agents, and listed to none, while that setting is off or not
  declared; on, its effect decides as for any. The setting is declared
  `SettingSpec::for_the_user_alone`, so nothing from elsewhere turns it.
  A plan it answers an agent with says what allowing it means
  (`Plan::with_note`) and is always reviewed (`Plan::asking_review`):
  `encryption.decrypt`, `encryption.edit`.
  A step such a command plans says the same of its kind
  (`OpRegistry::for_agents_where`, with that note): an agent's plan
  written as data (`apply_plan`, `plan_diff`) is held to it, whatever
  that plan's own title, note and `asks_review` say.
- **What a yes would not change is not asked.** Arguments a command
  refuses an agent whatever the user answers (`settings.apply` given a
  setting only the user changes) are declared `.refuses_first(rule)`:
  refused before the question, and again as it runs.
- **An agent is asked in the user's words where a command says them**
  (`.asks_agents(question)`): the question that lets its call run is the
  command's own title and words for these arguments, in place of its id
  and arguments. They name only what Skwir knows (a drive's place, an
  image Skwir noted), never a name the agent gave. A command asked so asks
  nothing more of the agent's call.
- **Forgetting a password asks first** (ADR-172, 16): Skwir cannot bring
  it back. Each owner's forget (`places.forget_passphrase`,
  `encryption.forget_password`, `remote.forget_password`) asks the user in
  the window where their hand asked for it (`remembered::asks_first`,
  `ask_to_forget`, `Asker::Forget`), an agent in the question that lets
  its call run (`remembered::agent_question`), a script never. The words
  are core's (`remembered`), which every owner shares. What forgets with
  nothing asked (`Remembered::forget`) is called only where the user
  confirmed already: the list in Settings › Privacy, its Forget clicked
  twice (`ui.forget_remembered`, the user's alone), as is Unlock Keyring
  (`ui.unlock_keyring`). One Skwir does not keep is refused before the
  user is asked (`.refuses_first`), by the rule the command itself runs.
  That list (`ui.remembered`) tells an agent ids and groups, never the
  names the keyring gives (a server's id is its address, which
  `remote.forget_password` takes).
- **Data.** A command that only answers whoever asks (an agent's
  question, a menu's items, Properties' rows, the timeline's bars) is
  registered `.data()`: it reads, and run by a person it would show
  nothing, so the palette and the Keyboard page leave it out. One that
  changes nothing yet shows its answer from the window (Copy paths, a
  plugin from outside's command, whose answer the window says) is
  `.reads()` and offered. `keymap_titles.rs` names those, so a new
  command that reads says which it is.
- **Asked only.** A command run only where it is asked for, with the
  arguments that place makes (a question's buttons, `updates.answer`;
  the Settings window's save, `settings.apply`; its Plugins page's
  switches, `plugins.set_enabled` and `plugins.set_group`; the question
  of how much of Skwir to use, `plugins.answer`), is
  declared `.asked_only()`: the
  palette and the Keyboard page leave it out, as they would run it
  without them. No list of actions names a command to leave out.
- **Never from elsewhere.** A command only the system asks of Skwir,
  through Skwir's own code, is declared `.never_from_elsewhere()`
  (`command::Askers::TheSystem`; the end of a move another application
  made by copying Skwir's cut, which Windows' clipboard asks,
  `clipboard_cut_pasted`, ADR-062, 8): asked only, listed as no tool on
  either endpoint (`permissions::for_agent` refuses it), and refused where
  it is dispatched to any call from elsewhere, an agent's or a script's,
  whether it prints or applies (`permissions::from_elsewhere`,
  `CommandError::FromElsewhere`). No narrower gate fits: `.user_only()`
  keeps a command from agents alone, and a script, the user's own, runs
  it. Use it where only the system knows that what the command acts on
  happened: nothing but the clipboard knows another application pasted
  the cut. And where a command takes what only the user's own window may
  read: `clipboard_paste_content` (ADR-062, 10), whose picture or text is
  a typed value beside its arguments (`ClipboardContentArg`, skipped by
  serde), never in what is logged.

## Agents and scripts drive the window (ADR-043)

- The `control` plugin, off by default, listens on a channel only the
  user reaches (`channel::address`). `skwir mcp` carries an agent's MCP
  there, `skwir cmd` one command (`crates/skwir/src/cli.rs`).
- Every command is a tool, its dots written `__`: a new command is a new
  tool with nothing more.
- An agent's plan is proposed, and its tool answers with the verdict
  (`App::propose_awaiting`). `skwir cmd` prints a plan, or applies it with
  `--apply` as the user's own action; one that asks for review
  (`Plan::asks_review`: what a cleaner found) is proposed and answered
  with its verdict, as an agent's, and refused with no window to show
  it. A plan printed (`PlanDiff`), and a plan as data (`PlanData`), says
  what its review shows of how sure its maker was: each step's mark
  (confidence and reason), the threshold under which one is unsure, and
  whether its review starts those left out, so a script sees which steps
  the user is likely to keep (operations.md, the marks). A verdict
  carries what the steps said beside what they did (`said`: how to fold
  a booklet, why a copy was not made), as the window's toast says it,
  and the steps left out before it ran (`left_out`: each by its file,
  why, and whether the user left it out in the review, ADR-095).
  `running` answers what
  runs as the cards show it: each action's title, steps, bytes done and
  in all, speed and time left (ADR-113); `arriving` what they bring into
  a folder as its views show it (ADR-135): each item's name, plan, state
  and share.
- Without a window (`skwir cmd` with none open) a skwir of its own runs
  the command and ends once it answers, so a command answers once its
  work is done (saved, applied). What it hands a worker on the window's
  thread (`scheduler::on_window_thread`; `has_window` where the work may
  stop the connection asking, as `settings.apply` and
  `plugins.set_enabled` do) it does where it is asked elsewhere; anything
  left queued is cancelled with the app.
- What an agent needs to see is a command answering a value (`entries`,
  `tab.list`), never a protocol of its own. `entries` with a `location`
  lists a folder without showing it, so reading never moves the user's
  view; asked off the window's thread, it waits a moment for a listing
  still arriving.
- A command that acts on entries takes them in `entries` (`op::EntryArg`:
  an absolute path, or identity and path as the window names what it
  shows) and reads them through `App::targets`, which falls back to the
  pane's selection when none is named. Scripts and agents name files,
  never select them: the selection is the user's and changes between two
  calls. Explicit `open` and `open_with` targets remain names on the
  window thread: workers resolve and type them in their filesystem lanes.
  Capture the pane and its location lifetime before queueing; navigation
  cancels pending opening, and worker failures become notifications. No
  targets open until all named targets have resolved successfully.
- A command that makes something somewhere takes the folder too (`mkdir`'s
  `in`).
- **A plan the window asks for is made off its thread, as asked at the
  key.** The window makes a command that answers a plan
  (`Effect::Plans`) on a worker (`shell/planning.rs`), under what the key
  found (`App::asked`, run with `app::as_asked`: the pane, its selection
  and cursor, the location it showed). So a command reads the pane, the
  selection and the folder only through the seam that answers it:
  `App::pane_or_active`, `targets`, `selected_refs`, `selected_typed`,
  `pane_location`, `pane_dir`, `works_in` (where a paste or a new folder
  goes: the Folders pane's folder under its cursor), `work_dir`, and,
  under the workspace's
  guard, `app::chosen(pane)` for a pane's selection and
  `app::asked_or_active(&ws)` for the active pane; never
  `Pane::selection` or `Workspace::active_id` directly, which are what
  the user did since (`crates/skwir/tests/plans_as_asked.rs`).
- A command whose plan copies, moves or links takes what becomes of a
  name taken there (`on_conflict`, ADR-054), carried by the plan: a script
  never answers a dialog, and without it a plan applied with no window
  up applies nothing and says what is taken.
- A path given from outside the window is absolute
  (`os_path::absolute`), never read against the window's working folder.
- What a script's or an agent's command changes shows at once: it runs off
  the window's thread, where nothing wakes the window, so the channel
  wakes it (`App::wake`) after any command that does more than read
  (`control::dispatched`). A `ui.*` command reaches the window through
  `App::request_front`, which wakes it too. With a window open,
  `settings.apply` answers once its save has begun, which runs on a
  worker: a `ui.*` command the window takes while a save runs waits for
  the sync its end wakes, so one asked after a setting changed acts with
  it (`Shell::sync_pumped`).

## The permission layer (ADR-044)

An agent's call goes through `permissions::for_agent`, enforced in the
control plugin's `run`:

- Nothing it names may be private.
- A command that acts runs once the user allows it in the review queue
  (`App::ask`, a `Review::Question`). A user-only command is refused and
  not listed.
- Its plans say "An agent proposes" (`Plan::by`).
- What it opens is checked as it resolves, never only as its arguments
  are written: a relative path read in the pane's folder, a folder's
  location (`path:`), a search's `in:`. `App::open_location` refuses an
  agent's call a location whose folders (`App::folders_read`: a folder
  itself, else `LocationProvider::folders_read`, which a provider that
  reads folders a location's text names answers) are private or would
  reach another machine (`Checker::admits`); code that reads a folder
  typed for it otherwise (the address field's names for `ui.suggest`)
  asks `permissions::agent_call` itself.
- Every private path is removed from what it is answered
  (`Checker::redact`): a string that is one, or that writes one within
  it (an error, a plan's title), a marked folder's as a listed one's.
- Redaction removes what an answer names, not what it counted. So the
  call runs as an agent's (`permissions::as_agent`), where the selection a
  command is handed (`App::targets`, `selected_refs`) has no private file,
  and a command that answers what it counted or gathered of a pane's
  entries (how many, their tags, dates, places) leaves out
  `App::withheld(pane)`, asked before taking the workspace's lock.
- A window command that shows does nothing beyond the window for an
  agent, whatever its arguments: what one would (`ui.inspect`'s copy, a
  link to an address, a label typed) is refused where the call reaches
  the window (`commands::reaches_out`), naming the command that does it
  and asks (`ui.preview_copy`, `ui.open_url`). The window runs what it is
  handed as the user's.
- A location an agent's call puts in a dormant pane (a tab opened
  behind) is opened as that call when its tab is shown
  (`Pane::asked_by`): what asks before an agent's open (a remote's
  connection) asks then too.
- A script (`skwir cmd`) is the user's own.
- **The endpoint determines trust (ADR-085).** The agent endpoint always
  proposes and enforces the permission layer, regardless of MCP metadata.
  `skwir cmd` connects to the separate script endpoint; only there may
  `skwir/plan` choose print or apply. Never infer caller authority from
  payload fields, including `_meta`.

## What leaves this machine

- Every plugin declares what it may do (`Plugin::capabilities`: read what
  files hold, write, network, run programs), truthfully for a built-in
  one; the Plugins page shows it. A new plugin declares its own.
- Private folders (`permissions::Privacy`: the exclusions kept from
  agents, ADR-125, edited on the Exclusions page: `~/.ssh` and its like, the
  user's own, names, globs and regexes on every folder of a path and of
  files on the path itself, each saying which it names (`*.kdbx`; a
  Python environment named `.env` is no file of keys, told by the disk
  only where just one kind is named, what cannot be looked at staying
  private), and any folder holding a marker: `.private`, or what a
  keyring or a profile always holds, wherever it was moved or copied;
  and every encrypted volume open whose key Skwir's cache is not behind,
  ADR-172, 15, unless its previews are left unprotected)
  never reach an agent or a plugin from
  outside. Only the user lowers privacy: a settings change that would
  take the agents role from a folder is refused to an agent's call
  (`exclusions::refuse_exposure` in `settings.apply`), and asked about
  in the dialog. Check with `App::privacy()` wherever such code
  is handed a file; it resolves links and reads markers, so call it off
  the window's thread. Check both the given name and its resolved target,
  including aliases of configured private folders and marked ancestors.
  For a new name resolve its existing parent; a dangling link or another
  resolution failure is withheld, never treated as evidence of a public
  path. Taking a `Privacy` snapshot itself does no filesystem work. What
  it reads of a path on a remote (by its name, or through a link on the
  way into one) it reads in the remote's lane, waiting
  `reach::NOT_ANSWERING` at most: past that the path is private and that
  server is not asked again by the same checker (`App::privacy` gives it
  the app's workers; a `Privacy` without them reads where it is asked).
  A path that looking up would reach another machine for
  (`Checker::reaches_elsewhere`, `fs::volume::Here`: below an automount
  point nothing is mounted on, a Windows share by its server's name) is
  never read: private, and an agent's call naming one is refused before
  anything else (ADR-044, amended 2026-10-25).
- Only `map-tiles`, `updates` and `semantic` make requests of their own
  (`AGENTS.md`, "Engineering rules"): `updates.check` asks the site at
  once and `semantic.fetch` downloads the model of searches by meaning,
  so an agent's call of either asks the user first (`Effect::Acts`);
  `updates.latest` answers from memory; the `remote` plugin reaches servers through the
  tools it starts (ADR-077), and connects an address an agent opens only
  once the user allowed it (`Asker::Connection`): the server is told who
  the user is.

## Plugins from outside (ADR-045, ADR-046, ADR-047)

- On protocol 2 a plugin's words are data like Skwir's (ADR-139, 14): its
  catalogs (`l10n/` beside its manifest) are read with it, bounded
  (`catalogs::CATALOG_LIMIT`, `LANGUAGES`, `DEPTH`), and registered under
  `outside:<id>` while it is on. What it says is `protocol::Words`, said
  by the host (`Catalogs::said`, `Words::of_catalog`), never said into a
  string by the host before it is drawn or sent. A new kind of words a
  plugin says is a field of type `Words`, never a `String`. A version-1
  plugin is shown as it writes.
- A plugin from outside never takes one of skwir's own namespaces as its
  id (`manifest::RESERVED`, kept whole by `crates/skwir/tests/outside_ids.rs`),
  nor a command another owner registered (`register_dynamic`).
- A bundled helper's sandbox can read the package's private runtime,
  read-only (ADR-052). Find that runtime from Skwir's own executable and
  its package marker, never from a plugin's enclosing folders. Bind only
  the package's `usr` tree, after creating the private `/tmp`; an
  AppImage mounted there must remain visible. This grants no additional
  folders to programs outside that runtime.
- `skwir-plugin-api` is the contract: the manifest, the protocol, the WIT
  world, the guest's `Plugin` trait. It depends on nothing of Skwir's and
  builds for WebAssembly.
- `skwir-extend` is the host. It finds plugin folders (`folders()`,
  `SKWIR_PLUGIN_PATH`) and makes each an `External` plugin, off until
  turned on. It runs one as a program (isolated, `sandbox::plugin`) or as
  a module, which the helper `skwir-module-worker` runs and serves as such
  a program (Wasmtime, no WASI, only Skwir's two imports). Wasmtime never
  enters Skwir's own process.
- The module helper works in the plugin's cache folder and keeps the
  compiled module there (`--keep`), the only folder it writes.
- A plugin reads only the files of the call it answers, by handle
  (`call::Call`), and only with `read`. A plan needs `write` and is
  reviewed when run from the window.
- What a plugin from outside can provide is the protocol's: fields,
  thumbnails, previews, commands. A new kind is a new method and a new
  protocol version, on both transports at once, documented in
  `docs/plugins/protocol.md`. Its commands are not offered in a window
  answering another program's dialog (ADR-144, 1; above).
- The protocol is experimental (ADR-047): a version may change what an
  older one said until it is declared stable, `OLDEST` following it, and
  the release notes say so. Once stable, Skwir keeps speaking older
  versions.
- A preview from outside is one of:
  - an inspection (text, code, hex, a table);
  - a file Skwir shows, made of the file (`convert`,
    `PreviewProvider::converted`, swapped in once in the panel's worker);
  - pages with their text, links and outline, drawn as read (`page`, a
    `DocumentSession` in `pages.rs` that Skwir's reader reads).

  Never Skwir's own preview model on the wire. Links in what a plugin made
  are closed unless the plugin may use the network.
- `just plugins` builds the workspace's modules
  (`crates/plugins-outside/*`) into `target/plugins`.
- A command that may wait (a plugin from outside answering): see
  `AGENTS.md`, "Background work and streamed state".
