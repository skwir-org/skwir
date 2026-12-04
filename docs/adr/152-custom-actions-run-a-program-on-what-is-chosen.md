# ADR-152: Custom actions run a program on what is chosen

Status: accepted, 2026-11-28, on the user's answers (issue #16 asked for
actions of the user's own in the right-click menu; the user chose the name
Custom actions, "operations" for the work Activity shows, a section of
their own on the General page, and a first version holding the output
copied, the preview's menu and the actions other file managers hold).
Built on Linux the same day, checked in a window on Xvfb; Windows and
macOS compiled (`just check-cross`). What is left is in `docs/PLAN.md`.

## Context

- **Every file manager has them.** Thunar's custom actions (`uca.xml`),
  Dolphin's service menus (desktop files in `kio/servicemenus`), Nemo's
  actions (`.nemo_action`), Nautilus's scripts (a folder of programs): a
  label, a command, what it shows for (files, folders, several, by type),
  and the chosen paths handed to it.
- **Skwir had the parts, not the feature.** Open With lists the
  applications that open a type; Run Command… (the shell plugin) runs a
  line typed each time in a terminal; a menu item's `when` already says
  what it shows for (`kind:`, `has:`, `single`, `dir`, `file`); a command
  with forms gives the palette and keys an entry per item (the tags
  plugin's pinned tags); the desktop's `Exec` grammar was read for
  applications (`apps.rs`).
- **"Action" meant two things.** What one chooses to run (the Keyboard
  page's "Every action and its keys", the address field's Actions) and
  the work Activity shows running (Cancel all actions, An action needs an
  answer). The second is now an **operation**; General's section of
  Activity's settings is headed Activity.

## Decision

1. **A plugin of its own, `custom-actions`** (title Custom actions),
   asking for programs, on by default. It depends on no other plugin; Run
   Command… stays what it is, a line typed for a shell.
2. **A command line is the desktop's `Exec` grammar, and no shell reads
   it** (`skwir_platform::exec::Line`). Its words are the program and its
   arguments; a field code stands for whole arguments: `%F` (and `%U`,
   URIs) every chosen path in one run, `%f` (and `%u`) one run per file.
   A name, whatever it holds (quotes, `$(…)`, a newline, bytes that are
   not UTF-8), reaches the program as one argument and never becomes a
   command. A typed line is read strictly (`Line::typed`): quotes closed;
   one file code at most, outside quotes, `%F` and `%U` arguments of their
   own; no other code (`%i`, `%c`, `%k` and the deprecated ones mean
   nothing to an action); `%%` a percent sign; what a shell would read
   (`| > < ; & $ \` * ? ~ # ( )`) quoted, or the line run as
   `sh -c "…" sh %F`, said in the refusal. An action on files names them;
   nothing is appended unasked. On a folder's background `%f` is the
   folder. An application's entry is read as the desktop reads it
   (`Line::desktop`: lenient, the files appended where it names none),
   through the same expansion.
3. **The actions are a list setting, `custom-actions.actions`**, on
   Settings' Custom actions page (amended below): a label, the line, what it applies to (files,
   folders, both, the folder's background), how many (any, one, several),
   types (kinds, MIME types, `.ext`, checked by the menus' own matcher,
   `mime::names_types`, so they can add no other token to a `when`), how
   it runs (in the background, in a terminal, its output copied), the
   menu's group (ADR-099's, Open by default), a submenu of the user's
   naming, on or off (the row's tick). The list's order is the menu's.
   Every action has an id, which forms and keys name it by: the dialog
   makes one, a hand-written file gives one.
4. **One command, a form per action.** `custom-actions.run { action }`
   acts (an agent asks first, ADR-044), is offered in no other program's
   dialog and no viewer, and has one form per action on, so the palette,
   the Keyboard page and a key's binding (`args = {action}`) reach each.
   A key or the palette asks no `when`: the command checks what the action
   applies to, how many and which types, and says so when they do not
   hold. `custom-actions.list` answers the actions as data.
5. **The menus.** One item per action on, its label as written, where its
   group puts it, in its submenu if named; replaced whole when the list
   changes. A file's action for one item is in the preview's menu too.
   What cannot run on this system (a terminal off Linux) is not shown
   (every system runs one since 2026-11-29: amended below).
6. **Running.** The paths and the folder are taken when the action is
   asked, then run off the window's thread in their lane: the folder the
   paths share, else the one shown. In the background: started detached,
   `%f`'s runs in turns, a failure told. In a terminal (Linux): the
   terminal stays open on the user's shell once it ends; `%f` is refused
   there. Copying the output: run with a bound in time (30 s) and size (1
   MiB), `%f`'s runs one after another, their output joined; what failed
   is told with what it wrote to its errors. Never a plan, never undone:
   what a program does is its own (as Open With and Run Command…).
7. **Other file managers' actions are read where they keep them**, the
   user's own folders alone (the system's mostly repeat what Skwir does
   and are often compiled plugins): Dolphin's service menus, Nemo's
   actions, Thunar's custom actions, Nautilus's scripts, each read into
   the same action; what one asks that Skwir cannot honour leaves it out,
   saying why. They are listed in Settings by file manager, each with its
   tick, and read again when the window comes to the front.
8. **What is said.** Labels and submenus are the user's, shown as
   written (`Words::name_alone`); a form says the action by name in a
   message of its own; no label is made from an id.

## Consequences

- The palette, keys, F1, scripts and agents reach every action through
  one command; an agent's question names the action.
- Two grammars meet the user: Run Command… speaks the shell, an action
  speaks `Exec`. The refusal of what a shell would read says how to run a
  shell.
- An action is as trusted as the settings file: an agent changing the
  settings is asked first (ADR-044), as for a key bound to Run Command….

## Rejected

- **A template substituted into a shell string (`code {paths}`)**: a name
  holding `$(…)` or `;` would run.
- **One command per action**: commands are withdrawn by owner alone, and
  a key bound to one registered later waits for another change to wake;
  forms of one command have neither problem.
- **The system's service menus**: they repeat Skwir's own features (Ark's
  compress, Konsole's terminal) and are often plugins Skwir cannot run.

## Amendments

### 2026-11-28: a page of its own, and a way in from the menus

Folded under General's More settings (its four essentials taken), the
list was hard to find; the user chose:

- **Settings has a Custom actions page**, beside Keyboard, holding the
  user's actions and the other file managers': a page by its subject,
  as Exclusions and Index are, listed while the plugin is on. A page
  without essentials folds nothing, so both lists show at once.
- **Open With › Add Custom Action…**, beside Run Command…, opens a new
  action's form there (`custom-actions.add`), what it shows for and its
  types filled from the selection: the one type its files share, else
  the one kind. `ui.settings` takes `add` beside a list's `key`, a new
  record's fields, for any list.

Also on that day: a start that finds no program says it is not
installed (`process::spawn`), and an action another file manager keeps
whose program is not installed is left out, saying why (Thunar's
example runs Xfce's exo-open).

### 2026-11-28 (evening): one form for every list, and what fields take

On the user's review, "all settings consistent throughout" (their
choices, asked):

- **Every list of the settings edits a record in one form,** over the
  dialog, the form Network's servers are added in (`App::ask_form`):
  map tile servers, folder preview names, custom actions alike; the
  form drawn in the list is gone. A few choices are buttons, a dropdown
  where they do not fit; more, a dropdown; on and off, a switch; names
  and values, pairs (`form::Kind::Pairs`). An answer the list refuses is
  asked again saying why.
- **An action's tick is its row's alone,** absent from its form; "On" is
  "Shown in the menus" where it is said.
- **What a field takes** (ADR-137) is listed by a `?` inside it and F1,
  in any form (`form::Field::reference`): the command's codes, quoting
  and examples (`%` offers the codes); the types' kinds, patterns and
  extensions, the types the desktop knows (`mime::known`, read on a
  worker) offered as a part after a comma is typed
  (`Reference::separated`, `Group::offered_only`).
- **Submenu suggests** the names the other actions hold, any new one
  taken (`RecordField::suggesting`).
- What is asked above Settings (a form, a password) takes its own keys:
  Tab walked nothing there.

### 2026-11-28 (night): a terminal closes with its program

An action in a terminal said nothing of what the terminal does once the
program ends: it stayed open on the user's shell (Run Command…'s way),
which `vim %F` does not want. **When it ends** (`ends`: close, keep),
shown while the action runs in a terminal (`RecordField::shown_when`),
closes it with the program by default, as an application's terminal
does (`Terminal=true`, Nemo's actions); kept open, it falls back to the
user's shell to read what was written. A kept secret of a form may be
forgotten again (`form::SECRET_FORGOTTEN`, its Forget beside it), as the
list's own form allowed before every list edited in the one form.

### 2026-11-28 (late): the form shorter, groups named by their rows

The action's form asks each field after the one it follows from: Name,
Command, Runs, When it ends, then Shows for, How many, Types, then Menu
group and Submenu. A field says what it is only where its label and
choices do not: Command, How many, Types, Menu group, Submenu (three
section headings and the descriptions of Name, Runs, When it ends and
Shows for were tried and taken out, at the user's asking: the form read
too long). Each menu group is followed, muted, by its first two rows,
read from the menus as the form opens ("Opening (Open, Open With, …)",
`RecordField::of_menu_groups`, `menu::group_examples`, a form's
`Choice::aside`), so they follow the menus as plugins come and go, in
the reader's language; the ellipsis is a list item of its own, as a
row's title may end with one ("Edit as Text…"), and nothing reads or
trims what a title says. A form's lists of choices hang as popups under
their control, above it near the window's foot, as the `?` lists do.

### 2026-11-29: operations, Windows' terminal, the menu's submenus, what a line runs

At the user's asking, what was left for later:

- **As an operation**, a fourth way to run, is for a tool that works and
  ends (a conversion): shown in Activity with Cancel while it runs, as
  long as it takes (`process::run_until_end`: no time limit, its output
  let go of, the end of its errors kept), `%f`'s runs one after another
  with how many ended, a notice saying what the program wrote if it
  fails. **Copy its output** is shown so too, its 30 s limit gone (its
  1 MiB stays). **In the background** stays for a program with a window
  of its own, which no one waits for: listed, an editor would stay in
  Activity for hours, and Cancel would kill it. A run stopped from
  Activity says nothing more in the window; an agent or a script is told
  it was stopped. While what runs cannot tell how far it went, the strip
  says it works, never 0%.
- **Windows** runs an action in a terminal too: a console of its own,
  closed with the program; kept open, PowerShell (`pwsh` where
  installed) left open, given the call as an encoded command, each
  argument a literal string, so no command line or shell reads a name
  (`cmd /k` would). macOS still runs none. (Amended the next morning:
  PowerShell only starts the program, at the path its name is found at,
  with the command line std's `Command` gives it, a batch file's through
  `cmd` quoted as std quotes it: `& 'name'` ran PowerShell's own `sort`
  or `diff`, and let `cmd` read a batch file's `R&D.txt`.)
- **Submenu** suggests the context menu's own submenus beside the
  user's (Open With, Compress, Tags…), kept by id (`@open_with`) and said
  by the menu; the action joins it by its id alone
  (`Submenu::joining`), standing in the menu itself while none of the
  menu's items names it. Its Menu group still places it among the
  submenu's rows: Opening, the default, puts it last in Open With.
- **The command says what it runs** under its field as it is typed
  ("Runs “gimp” once, given every chosen item"), or why it cannot:
  the list's own refusals (one function for both,
  `action::command_line`) and a program not installed. A form's field
  may now do so (ADR-137, 5, amended).

### 2026-11-29 (later): a Mac's terminal, operations a few at once

- **macOS** runs an action in a terminal too, and so do Run Command and
  an application's `Terminal=true`: a Mac's terminal applications hand a
  command to a window and return at once, so it runs from a script the
  terminal opens (`open -a`), which says its process as it starts and
  its status as it ends; a thread waits for that process, so Bulk
  Rename's text edit, which waits for its editor, works there too.
  Compiled; the script's path is tried on Linux with a shell for the
  terminal.
- **An operation's runs** (`%f`, one a file) go as many at once as the
  processors, two at least, eight at most, in order. One failing stops
  none of the others; once all ended, it says how many failed and why
  the first did.

### 2026-11-29 (night): what the review found

- **In the background, in turns of its own.** A request's runs (`%f`'s)
  go sixteen at once at most, the others as those end; no count is
  shared between requests, as a program with a window may stay open for
  hours. The next runs start on a worker in the folder's lane, never on
  the thread that waits for every program skwir started.
- **What waits does so on a thread of its own.** An operation, and an
  output copied, hold no worker and no remote's lane while their
  programs run: only what reads (whether the action applies to what it
  was given) runs in the lane.
- **An agent's folder is checked too.** The folder an action runs in
  (the folder shown, or the one its files share) is refused to an
  agent's call where it is private or would reach another machine
  (`Checker::admits`), as what the agent names is.
- **What no pane lists is typed as a listing types it** (a folder, a
  link to one: `fs::stat_path`).
- **One action an id.** The list's check refuses a repeated id; a list
  read with one keeps the first, and no other file manager's action
  takes an id one of the user's has.
- **Other file managers, as they run them.** Thunar's `%f` and `%u` are
  the first chosen item alone, run once: such an action is shown for one
  item, and left out where Thunar shows it only for several. Nautilus's
  scripts are told its variables (`NAUTILUS_SCRIPT_SELECTED_FILE_PATHS`,
  `_SELECTED_URIS`, `_CURRENT_URI`). A line that names no file is given
  what is chosen only where its file manager gives it: Dolphin's runner
  (KIO) adds `%f` to it, as the desktop runs an entry; Nemo, Thunar,
  PCManFM-Qt and Caja run it as written (amended after the review of
  2026-11-30: every found line had the files appended). One that runs in
  a terminal once for each chosen item (`%f`, a FileManager-Actions
  `ExecutionMode=Terminal`) is shown for one item alone, and left out
  where it is shown only for several, as one of the user's is refused:
  it would open a terminal an item. A line holding `$` or `` ` ``
  within double quotes, which a shell reads there (Dolphin's runner hands
  such a line to `sh -c`), is left out, saying which.
- **Copying the output** is bound in all its runs (1 MiB), each run's
  errors on their own: a warning near the bound fails nothing.
- **What a line runs** is said without looking up a program written by
  its path on a remote (`fs::reach`), which a server that stopped
  answering would hold at each key.

### 2026-11-29 (afternoon): the palette says whose an action is

On the user's answer to the review, two lines of the palette that read
alike are no more:

- **Another file manager's action names it in the palette** and F1's
  list (`menus::form_title`): "Run “Open Terminal Here” (Thunar)", "Run
  “Resize” from “Tools” (Nautilus)", so that Nemo's and Thunar's of one
  name, or one of theirs and one of the user's, read apart. An action
  knows the file manager that keeps it (`Action::from`), which also says
  what its runs are told (Nautilus's variables). The menus say its label
  as written, as before (8).
- **The list's check refuses two of the user's that the palette would
  say alike**: the palette names a submenu of the user's
  (`Action::said_in`), not one the menu has of its own, so one in Open
  With (`@open_with`) and one in none, or in Compress, read "Run “X”"
  both. Refused saying so, as two of one name in one menu are.

Rejected: leaving out a found action one of the user's, or an earlier
one, already names (it would hide what another file manager offers);
leaving both alike.

### 2026-11-29 (evening): icons of the user's choosing

The command icon every action showed, a terminal's, said nothing of what
it does and made the user's own look like Skwir's: an action has no icon
unless given one. Its form offers one, and one for a submenu of the
user's, at the users' asking from both sources: Skwir's own icons
(symbolic, drawn in the menu's ink, on every system; six added for what
actions work on: picture, music, video, document, mail, web) and the
desktop's icon theme (Linux; any name of the theme in use, its parents
and hicolor, drawn as places' icons are), kept as `registry::Icon`
names them (`archive`, `theme:gimp`, never a path). They are chosen in
a grid under the field, filtered by what is typed, from a button inside
Name and inside Submenu (no new row: the form was found too long). A
submenu's icon is the submenu's: given in one action's form, every
action naming it holds it; one put there takes it. Other file managers'
actions bring theirs where it is a theme's name (Dolphin's `Icon`,
Nemo's `Icon-Name`, Thunar's `<icon>`; a path is left).

### 2026-11-30: two more file managers, names in the reader's language

- **PCManFM-Qt and Caja**: the FileManager-Actions files in
  `~/.local/share/file-manager/actions` (PCManFM-Qt reads them there;
  Caja, where it keeps them as files, not checked). An action with one
  profile is read with its conditions (types, `*.ext` names, count, the
  folder's background, how it runs, a menu holding it, its icon); one
  with several, or a condition Skwir cannot tell (`ShowIfRunning`,
  capabilities, folders, another desktop, a folder of its own to run
  in), is listed as left out, saying why.
- **Names in the reader's language**: Dolphin's, Nemo's and the
  FileManager-Actions' `Name[fr]`, Dolphin's submenu, Thunar's
  `xml:lang`, chosen as an application's name is
  (`apps::Translator`, the user's languages read once a reading). Ids
  stay the untranslated ones', a left-out action's too (the id it would
  have). A code of the FileManager-Actions format (`%d`, `%b`) is said
  as the format's, not as either file manager's; names and types asked
  together (`Basenames` and `MimeTypes`) leave the action out, saying
  so.
- Not done, by choice: Windows' context-menu verbs (most repeat Open
  With; wait for a Windows user), macOS's Quick Actions (Automator
  workflows run by `automator`, untestable here; the newer ones are
  Shortcuts, whose types no command reads).


### 2026-12-01: an action on the folder's background reads apart

On the user's answer after the review (CO-3). One action of PCManFM-Qt's
or Caja's shown both for what is chosen and on the folder's background
(`TargetContext` and `TargetLocation`) is two actions, of one name and
one file manager, which the palette said alike. Another file manager's
action on the folder's background says so: "Run “Open Terminal” in the
folder shown (PCManFM-Qt, Caja)" in the palette and F1's list, "Open
Terminal (in the folder shown)" in Settings' list (Nemo's too, whose
`Selection=none` is the same place). The menus say it as written, each
in its own menu.

### 2026-12-04: a run in the background says how it failed as Run does

With Run's failure notice (ADR-159, amended), the words for how a
program ended badly are one, `process::ended_said` (platform): "it ended
with status 3", "it crashed (SIGSEGV)", "it was stopped by signal
SIGUSR1", what it wrote after them where it was waited for; an
operation's run and an output copied say so. A run in the background
that someone stopped (`SIGTERM`, `SIGKILL`, `SIGINT`, `SIGHUP`: a task
manager's End or Kill, the session ending) says nothing any more
(`process::ended_in_background`): they know, and a program with a window
closed so was no failure of the action's. One waited for (an operation,
an output copied) still fails, however it was stopped: its work was not
done.
