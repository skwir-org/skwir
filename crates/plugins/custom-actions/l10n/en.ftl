# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# The button that adds a custom action to the list.
custom_actions_add = Add action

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

# Why a custom action failed: the program it ran ended badly. status: its exit status, a number.
custom_actions_ended = it ended with status { $status }

# Why a custom action failed: the program it ran ended badly. status: its exit status, a number; errors: what the program wrote, in its own words.
custom_actions_ended_saying = it ended with status { $status }: { $errors }

# A custom action could not be started, or ended with an error. action: its name, as the user wrote it; error: why.
custom_actions_failed = { $action } did not run: { $error }

# What a custom action is shown for in the menus.
custom_actions_field_applies = Shows for

# How many chosen items a custom action is shown for.
custom_actions_field_count = How many

# Whether a custom action is on: in the menus, the palette and the keys' lists.
custom_actions_field_enabled = On

# Which group of the menu a custom action stands in.
custom_actions_field_group = In the menu among

# A custom action's name, as its menu shows it.
custom_actions_field_label = Name

custom_actions_field_label_description = What its menu says.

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

custom_actions_field_submenu_description = Actions naming the same one are in it.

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

custom_actions_list = List the custom actions

custom_actions_list_description = The custom actions, in their order: each one's `id`, `label`, command `line`, what it `applies` to (files, folders, both, here), `count` (any, one, several), `types`, how it `runs` (background, terminal, output), menu `group`, `submenu` and whether it is `enabled`

# An error in a custom action's command, which is for files or folders. %F and %f are field codes: keep them as written.
custom_actions_names_no_files = the command names no files: add %F for all of them, or %f to run it once for each

# An error in the settings file's list of custom actions: a record written without an id (id = "…" is written as is).
custom_actions_needs_id = every action needs an id: give it one with id = "…"

# An error in the list of custom actions: one has no name.
custom_actions_needs_label = every action needs a name

# A key or a script ran a custom action that is no longer in the list. id: what names it, as written.
custom_actions_no_such = no custom action has the id { $id }: it may have been removed

# An error in a custom action's types. word: what was written; image, image/png, image/* and .png are examples to keep as written.
custom_actions_not_a_type = { $word } names no type: write a kind (image), a type (image/png, image/*) or an extension (.png)

# A key or a script ran a custom action the user turned off in its list.
custom_actions_off = { $action } is turned off

custom_actions_plugin_description = Your own programs, run on what is chosen from its menu, the palette or a key

custom_actions_plugin_title = Custom actions

custom_actions_run = Run a custom action

custom_actions_run_description = Run the custom action `action` (its id, as `custom-actions.list` gives it) on `entries`, else the pane's selection, or on the folder shown for an action of a folder's background

# A custom action's way to run: started and left to itself.
custom_actions_runs_background = In the background

# A custom action's way to run: to its end, what it writes put on the clipboard.
custom_actions_runs_output = Copy its output

# A custom action's way to run: in a terminal, left open once it ends.
custom_actions_runs_terminal = In a terminal

# The list of custom actions in the settings.
custom_actions_setting = Your actions

custom_actions_setting_description = Programs to run on what is chosen, from its menu, the palette or a key.

# %F, %f, %u, %U and %% are field codes, and sh -c "…" sh %F a command line: keep them as written.
custom_actions_setting_description_more = A command is a program and its arguments, which no shell reads: %F gives it every chosen path, %f runs it once for each, %u and %U give them as addresses, %% is a percent sign. To run a shell, write sh -c "…" sh %F.

# system: Linux, macOS or Windows.
custom_actions_terminal_not_yet = Running an action in a terminal is not available on { $system } yet

# An error in a custom action that runs in a terminal and names its files one by one (%f). %F and %U are field codes: keep them as written.
custom_actions_terminal_once = in a terminal, an action is given its files at once: use %F or %U

# An error in the list of custom actions: two with the same name in the same submenu.
custom_actions_twice = two actions are called { $action } in one menu: name one otherwise

# An error in a custom action: action is its name, error what is wrong.
custom_actions_wrong = { $action }: { $error }
