# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

jump_candidates = Jump candidates

# Read by agents and in F1's list of actions.
jump_candidates_description = Rank jump targets for a query, from what zoxide and the recent files list said last

# An error of Jump to: the path it was given is in no folder.
jump_no_folder = { $path } has no folder

jump_no_pane = no such pane

# An error of Jump to: the path it was given.
jump_not_absolute = { $path } is not an absolute path

jump_plugin_description = Frecency jump from zoxide and recently used files; the recent: location

jump_plugin_title = Jump

# The place listing the files recently used in any application, in the sidebar and the address.
# noun
jump_recent = Recent

jump_recent_empty = No recent files

jump_recent_empty_detail = The files you open in your applications are listed here, as the desktop records them.

# Under No recent files, in the Recent place on a Mac. days: for how many days back files are listed (30).
jump_recent_empty_detail_macos = { $days ->
        [one] The documents, pictures and media you opened in the last day are listed here, as Spotlight records them on the disks it indexes.
       *[other] The documents, pictures and media you opened in the last { $days } days are listed here, as Spotlight records them on the disks it indexes.
    }

# Under No recent files, in the Recent place on Windows. Start settings: Settings, Personalization, Start, whose switch shows recently opened items.
jump_recent_empty_detail_windows = The files you open are listed here, as Windows records them for File Explorer. Windows records none where its Start settings say not to show recent files.

jump_scores = Jump scores in a folder

jump_scores_description = How much the user goes to each name of a folder, from what zoxide and the recent files list said last: a folder counts the folders within it

jump_to = Jump to

jump_to_description = Go to a directory, or to a file's directory selecting it
