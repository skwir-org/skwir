# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# The button that adds a custom action to the list.
custom_actions_add = Add action

custom_actions_add_command = Add a custom action for the selection

custom_actions_add_command_description = Open a new custom action's form in Settings, what it shows for and its types filled from `entries`, else the pane's selection

# An item of Open With, a file's submenu: starts a custom action for what is selected, in Settings.
custom_actions_add_menu = Add Custom Action…

custom_actions_applies_both = Files and folders

custom_actions_applies_files = Files

custom_actions_applies_folders = Folders

# A custom action shown on a folder's background, for the folder itself.
custom_actions_applies_here = The folder shown

# What was put on the clipboard, placed in the window's “Copied …”: what a custom action wrote. action: its name, as the user wrote it.
custom_actions_copied = the output of { $action }

custom_actions_count_any = Any number

custom_actions_count_one = One

custom_actions_count_several = Several

custom_actions_describe = Say what a custom action's command runs

custom_actions_describe_description = What the command line `text` of an action whose other fields hold `values` (`applies`, `runs`) runs, as `says`, or why it cannot run: what its form says under the field as it is typed

# Why a custom action failed: the program it ran ended badly. status: its exit status, a number.
custom_actions_ended = it ended with status { $status }

# Why a custom action failed: the program it ran ended badly. status: its exit status, a number; errors: what the program wrote, in its own words.
custom_actions_ended_saying = it ended with status { $status }: { $errors }

# A custom action's terminal closes once its program ends.
custom_actions_ends_close = Close the terminal

# A custom action's terminal stays open on the user's shell once its program ends.
custom_actions_ends_keep = Keep it open

# A custom action could not be started, or ended with an error. action: its name, as the user wrote it; error: why.
custom_actions_failed = { $action } did not run: { $error }

# What a custom action is shown for in the menus.
custom_actions_field_applies = Shows for

# How many chosen items a custom action is shown for.
custom_actions_field_count = How many

# What the choice of how many chosen items a custom action is shown for means.
custom_actions_field_count_description = Shown whatever the number of chosen items, for one alone, or for several at once.

# Whether a custom action is on: in the menus, the palette and the keys' lists; the tick before it in its list.
custom_actions_field_enabled = Shown in the menus

# What the terminal a custom action runs in does once the program ends.
custom_actions_field_ends = When it ends

# Which group of the menu a custom action stands in.
custom_actions_field_group = Menu group

# What the choice of a custom action's group of the menu means: each choice names the menu's first items in it.
custom_actions_field_group_description = The part of the menu it stands in, among the items named.

# The button at the start of a custom action's Name: the icon its menu shows beside it, none by default.
custom_actions_field_icon = Icon

# A custom action's name, as its menu shows it.
custom_actions_field_label = Name

# An example of a custom action's name.
custom_actions_field_label_placeholder = Open in my editor

# The command line a custom action runs.
custom_actions_field_line = Command

# %F and %f are field codes: keep them as written.
custom_actions_field_line_description = The program and its arguments: %F gives it every chosen path, %f runs it once for each.

# An example of a command line: a program and the field code %F, kept as written (the program's name may be translated).
custom_actions_field_line_placeholder = editor %F

# How a custom action runs.
custom_actions_field_runs = Runs

# The submenu a custom action is in, named by the user.
custom_actions_field_submenu = Submenu

# What a custom action's submenu is: one the user names, shared by the actions naming it, or one the menu already has (Open With).
custom_actions_field_submenu_description = One of yours, where actions naming it meet, or one the menu has.

# The button at the start of a custom action's Submenu, while it names one of the user's: the icon the submenu shows, the same for every action in it.
custom_actions_field_submenu_icon = Submenu icon

# What the field of a custom action's submenu shows while empty: it is in none.
custom_actions_field_submenu_placeholder = None

# The types of files a custom action is shown for.
custom_actions_field_types = Types

custom_actions_field_types_description = Kinds, types or extensions, after commas; empty for any.

# An example of types: a kind (image), an extension and a MIME type, kept as written.
custom_actions_field_types_placeholder = image, .gpx, application/pdf

# A custom action for files was asked for a folder (by a key or the palette).
custom_actions_for_files = { $action } is for files

# A custom action for folders was asked for a file (by a key or the palette).
custom_actions_for_folders = { $action } is for folders

# A custom action for one item was asked for several (by a key or the palette).
custom_actions_for_one = { $action } is for one item at a time

# A custom action for several items was asked for one (by a key or the palette).
custom_actions_for_several = { $action } is for several items at once

# A custom action for some types was asked for others (by a key or the palette). types: the kinds, types or extensions it is for, as the user wrote them.
custom_actions_for_types = { $action } is for { $types }

# A way to run a custom action, in the palette and F1's list of actions: action is its name, as the user wrote it.
custom_actions_form = Run { $action }

# A way to run a custom action, in the palette and F1's list of actions: action is its name, submenu the submenu it is in, both as the user wrote them.
custom_actions_form_in = Run { $action } from { $submenu }

# A way to run an action another file manager keeps, in the palette and F1's list of actions: action is its name, submenu the submenu it is in, both as written there; manager is that file manager's name (Dolphin, Nemo, Thunar, Nautilus), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”.
custom_actions_form_in_kept = Run { $action } from { $submenu } ({ $manager })

# A way to run, on the folder shown, an action another file manager keeps for a folder's background, in the palette and F1's list of actions: action is its name, submenu the submenu it is in, both as written there; manager is that file manager's name (Nemo), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”.
custom_actions_form_in_kept_here = Run { $action } from { $submenu } in the folder shown ({ $manager })

# A way to run an action another file manager keeps, in the palette and F1's list of actions: action is its name, as written there; manager is that file manager's name (Dolphin, Nemo, Thunar, Nautilus), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”.
custom_actions_form_kept = Run { $action } ({ $manager })

# A way to run, on the folder shown, an action another file manager keeps for a folder's background, in the palette and F1's list of actions: action is its name, as written there; manager is that file manager's name (Nemo), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”.
custom_actions_form_kept_here = Run { $action } in the folder shown ({ $manager })

# Why an action another file manager keeps is left out: its command holds a code of that file manager (%P, %N…). code: as written; manager: the file manager's name.
custom_actions_found_code = its command uses { $code }, which is { $manager }'s own

# Why an action of PCManFM-Qt's or Caja's is left out: its command holds a code (%d, %b…) its format, FileManager-Actions, has and the desktop's has not. code: as written; FileManager-Actions is the format's name.
custom_actions_found_code_format = its command uses { $code }, which is the FileManager-Actions format's own

# Why an action another file manager keeps is left out: it asks for a program running, a D-Bus answer, or something else Skwir cannot tell.
custom_actions_found_condition = it is shown on a condition Skwir does not know

# Why an action another file manager keeps is left out: it asks for, say, exactly three items.
custom_actions_found_count = it is for a number of items Skwir does not ask for

custom_actions_found_description = The actions Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt and Caja keep for you, run as yours are.

# What a setting's description says after its first sentence, in its tooltip.
custom_actions_found_description_more = Only yours are read, where each file manager keeps them; one that asks what Skwir cannot do is listed with why.

# Why an action another file manager keeps is left out: it names the desktops it is shown on (OnlyShowIn, NotShowIn), and the user's is not among them.
custom_actions_found_desktop = it is shown on other desktops than yours

# Why an action another file manager keeps is left out: its command holds $ or ` inside double quotes, which that file manager's shell would expand. character: the sign, as written.
custom_actions_found_expands = its command has { $character } within double quotes, where a shell reads it and Skwir does not

# Why an action Thunar keeps is left out: it is for two items or more, and its command (%f) is given only the first chosen one.
custom_actions_found_first_only = it is shown for several items and given the first of them alone

# Why an action of PCManFM-Qt's or Caja's format is left out: it names the folder its command runs in (Path), where Skwir runs it in the folder of what is chosen.
custom_actions_found_folder = it runs in a folder of its own, not in the chosen items' folder

custom_actions_found_follow = Read another file manager's actions, or not

custom_actions_found_follow_description = Offer the actions the file manager `manager` (dolphin, nemo, thunar, nautilus, or file-manager-actions for PCManFM-Qt and Caja) keeps, or not, as `on` says

# In Settings, the list of the actions other file managers keep: one run on the folder shown, from a folder's background (where the same action may be listed for what is chosen too). action: its name, as written there.
custom_actions_found_here = { $action } (in the folder shown)

# Under an action another file manager keeps, in Settings: why Skwir does not offer it.
custom_actions_found_left_out = Left out: { $why }

custom_actions_found_list = List other file managers' actions

custom_actions_found_list_description = The actions Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt and Caja keep for you, as Settings lists them: by file manager, each with its tick, or why it is left out

# Why an action another file manager keeps is left out: the program its command starts is not found. program: its name, as written there.
custom_actions_found_missing = it runs { $program }, which is not installed

# Why an action of the FileManager-Actions format (PCManFM-Qt's, Caja's) is left out: it is shown only for files whose name ends as it says (*.txt) and whose type is one it names, both at once.
custom_actions_found_names_and_types = it is for names and types together, where Skwir asks one or the other

# Why the actions of a Dolphin service menu (a file) are left out: the file is not executable. Dolphin is a program's name.
custom_actions_found_not_executable = Dolphin runs a service menu of yours only once it is marked executable

# Why an action another file manager keeps is left out: it is only for remote protocols (ftp, smb…).
custom_actions_found_not_files = it is for places other than files on this computer

# Why an action another file manager keeps is left out: the names it is for are patterns other than an extension (*.jpg).
custom_actions_found_pattern = it is for names Skwir does not read as types

# Why an action of PCManFM-Qt's or Caja's format is left out: it holds several ways to run it (profiles), the first whose conditions hold being run, or none at all.
custom_actions_found_profiles = it has several profiles, chosen by conditions Skwir does not read, or none

# The list, in Settings, of the actions other file managers keep (Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt, Caja), which Skwir offers too.
custom_actions_found_setting = From other file managers

# Why an action another file manager keeps is left out: it runs in a terminal once for each chosen item (its command names them one by one, %f), and is shown only where two or more are chosen, which would open as many terminals.
custom_actions_found_terminal_each = it opens a terminal for each chosen item, and is shown for several

custom_actions_found_tick = Turn another file manager's action on or off

custom_actions_found_tick_description = Offer the action `id` another file manager keeps in Skwir's menus, or not, as `on` says

# Why an action another file manager keeps is left out: a type it is for, as written there.
custom_actions_found_type = it is for { $word }, which Skwir does not read as a type

# A group of a file's menu: rename, move.
custom_actions_group_change = Changing

# A group of a file's menu: tags, ratings, comments.
custom_actions_group_describe = Describing

# A group of a file's menu: copy, its path, the shelf, bookmarks.
custom_actions_group_keep = Copying and keeping

# A group of a file's menu: new, extract, compress, find similar.
custom_actions_group_make = Making and finding

# A group of a file's menu: what opens it.
custom_actions_group_open = Opening

# A group of a file's menu: the views and tools it opens.
custom_actions_group_tools = Views and tools

# Read by agents: the data holding which of the actions other file managers keep are not offered.
custom_actions_hidden_data = The actions other file managers keep that are turned off, by id

custom_actions_line_example_compare = Compare the chosen files

custom_actions_line_example_editor = Open what is chosen in one editor window

# An example's meaning: a shell command whose words are quoted, given the paths.
custom_actions_line_example_shell = Run a shell: what it reads in quotes, the paths after sh

# A heading of whole commands given as examples; choosing one writes it in the field.
custom_actions_line_examples = Examples

# A heading of what a custom action's command takes: the codes that stand for the files chosen.
custom_actions_line_files = The chosen files

# Under the codes of a custom action's command. %f is a code, kept as written.
custom_actions_line_files_note = One of them at most, outside quotes. A command for files names them: nothing is added where it does not. On a folder's background, %f is the folder.

custom_actions_line_many = Every chosen path, in one run

# What %U stands for in a custom action's command; file://… is written as is.
custom_actions_line_many_uris = Every chosen file as an address (file://…), in one run

# What %f stands for in a custom action's command.
custom_actions_line_one = One path: the command runs once for each

# What %u stands for in a custom action's command.
custom_actions_line_one_uri = One address: the command runs once for each

custom_actions_line_percent = A percent sign

# What double quotes do in a custom action's command; the signs are kept as written.
custom_actions_line_quoted = One argument, spaces and all; inside, \ keeps ", `, $ and \ as they are

# The heading of what a custom action's command line takes, listed by its ? button.
custom_actions_line_reference = Command

# Under how a custom action's command is written; the signs and sh -c "…" sh %F are kept as written.
custom_actions_line_shell = No shell reads the command: | > < ; & $ * ? ~ # ( ) and ` are refused outside quotes. To run a shell, write sh -c "…" sh %F.

# What single quotes do in a custom action's command.
custom_actions_line_single = One argument, every character as it is

# A heading of what a custom action's command takes: how its words are written.
custom_actions_line_writing = Writing

custom_actions_list = List the custom actions

custom_actions_list_description = The custom actions that may run, in their order, yours first, then those other file managers keep: each one's `id`, `label`, command `line`, what it `applies` to (files, folders, both, here), `count` (any, one, several), `types`, how it `runs` (background, operation, terminal, output), what its terminal does once it `ends` (close, keep), menu `group`, `submenu` (a name of yours, or `@` and the id of one the menu has: `@open_with`), its `icon` and its submenu's (`submenu_icon`), each one of Skwir's own by name (`archive`) or `theme:` and a name of the desktop's icon theme, and whether it is `enabled`

# An error in a custom action's command, which is for files or folders. %F and %f are field codes: keep them as written.
custom_actions_names_no_files = the command names no files: add %F for all of them, or %f to run it once for each

# An error in the settings file's list of custom actions: a record written without an id (id = "…" is written as is).
custom_actions_needs_id = every action needs an id: give it one with id = "…"

# An error in the list of custom actions: one has no name.
custom_actions_needs_label = every action needs a name

# An error of the command following another file manager's actions: manager is what was asked, as written; dolphin, nemo, thunar and nautilus are the values it takes, as written.
custom_actions_no_manager = { $manager } is no file manager whose actions Skwir reads: dolphin, nemo, thunar, nautilus or file-manager-actions

# A key or a script ran a custom action that is no longer in the list. id: what names it, as written.
custom_actions_no_such = no custom action has the id { $id }: it may have been removed

# An error in a custom action's types. word: what was written; image, image/png, image/* and .png are examples to keep as written.
custom_actions_not_a_type = { $word } names no type: write a kind (image), a type (image/png, image/*) or an extension (.png)

# A key or a script ran a custom action the user turned off in its list.
custom_actions_off = { $action } is turned off

# Read by agents: the data holding which file managers' actions are not offered; the names are values, as written.
custom_actions_off_data = The file managers whose actions are not read: dolphin, nemo, thunar, nautilus, file-manager-actions (PCManFM-Qt's and Caja's)

# Why a custom action whose output is copied failed: run once for each item (%f), what its runs wrote in all is more than the clipboard is given. size: the bound, a size (1 MiB).
custom_actions_output_too_much = together its runs wrote more than { $size }, too much to copy

custom_actions_plugin_description = Your own programs, run on what is chosen from its menu, the palette or a key

custom_actions_plugin_title = Custom actions

custom_actions_run = Run a custom action

custom_actions_run_description = Run the custom action `action` (its id, as `custom-actions.list` gives it) on `entries`, else the pane's selection, or on the folder shown for an action of a folder's background

# A custom action's way to run: started and left to itself (a program with a window of its own, an editor).
custom_actions_runs_background = In the background

# Why a custom action run once for each item (%f) failed: how many of its runs ended badly, then why the first did.
custom_actions_runs_failed = { $failed } of { $count } runs failed: { $error }

# A custom action's way to run: shown in the window's Activity panel, which can cancel it, until it ends (a conversion).
custom_actions_runs_operation = As an operation

# A custom action's way to run: to its end, what it writes put on the clipboard.
custom_actions_runs_output = Copy its output

# A custom action's way to run: in a terminal.
custom_actions_runs_terminal = In a terminal

# Said under a custom action's command as it is typed: %F gives the program every chosen item at once. program: the program's file name, as written.
custom_actions_says_all = Runs { $program } once, given every chosen item.

# Said under the command of a custom action of a folder's background, which names no file, as it is typed. program: the program's file name, as written.
custom_actions_says_alone = Runs { $program } in the folder shown.

# Said under a custom action's command as it is typed: %f runs the program once for each chosen item. program: the program's file name, as written.
custom_actions_says_each = Runs { $program } once for each chosen item.

# Said under the command of a custom action of a folder's background as it is typed. program: the program's file name, as written.
custom_actions_says_folder = Runs { $program }, given the folder shown.

# The list of custom actions in the settings.
custom_actions_setting = Your actions

custom_actions_setting_description = Programs to run on what is chosen, from its menu, the palette or a key.

# %F, %f, %u, %U and %% are field codes, and sh -c "…" sh %F a command line: keep them as written.
custom_actions_setting_description_more = A command is a program and its arguments, which no shell reads: %F gives it every chosen path, %f runs it once for each, %u and %U give them as addresses, %% is a percent sign. To run a shell, write sh -c "…" sh %F.

# A custom action under way was stopped with Cancel in the window's Activity panel: what an agent or a script that ran it is told. action: its name, as the user wrote it.
custom_actions_stopped = { $action } was stopped

# An error in a custom action that runs in a terminal and names its files one by one (%f). %F and %U are field codes: keep them as written.
custom_actions_terminal_once = in a terminal, an action is given its files at once: use %F or %U

# An error in the list of custom actions: two with the same name in the same submenu.
custom_actions_twice = two actions are called { $action } in one menu: name one otherwise

# An error in the list of custom actions: two with the same name, one in a submenu the menu has of its own (as Open With) and the other in another such or in none, which the palette and F1's list of actions name alike (“Run …”).
custom_actions_twice_in_palette = two actions are called { $action } and neither is in a submenu of yours: the palette would say them alike, so name one otherwise

custom_actions_types_any = Any type of pictures: the part before / alone

custom_actions_types_extension = A name's last extension, whatever its type

# A heading of what a custom action's types take: kinds of files, as the search's kind: has them.
custom_actions_types_kinds = Kinds

# A heading of the MIME types offered as a custom action's types are typed.
custom_actions_types_known = Types the desktop knows

# Under the kinds a custom action's types take.
custom_actions_types_note = After commas, any of them will do; every chosen file is one of them.

custom_actions_types_one = One type, and those it covers (text/plain covers code)

# The heading of what a custom action's types take, listed by its ? button.
custom_actions_types_reference = Types

# A heading of what a custom action's types take: MIME types and extensions.
custom_actions_types_types = Types and extensions

# What the window's Activity panel says of a custom action under way on several items. action: its name, as the user wrote it; count: how many.
custom_actions_working_many = { $count ->
        [one] { $action } on { $count } item
       *[other] { $action } on { $count } items
    }

# What the window's Activity panel says of a custom action under way on one item. action: its name, as the user wrote it; name: the file's or folder's.
custom_actions_working_one = { $action } on { $name }

# An error in a custom action: action is its name, error what is wrong.
custom_actions_wrong = { $action }: { $error }
