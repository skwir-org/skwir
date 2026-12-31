# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# What the games are sorted by, in a menu under “Sort by”.
games_by_name = Name

# What the games are sorted by, in a menu under “Sort by”: when each was last played.
games_by_played = Last played

# What the games are sorted by, in a menu under “Sort by”: the disk space each takes.
games_by_size = Size

# What the games are sorted by, in a menu under “Sort by”: how long each was played in all.
games_by_time = Play time

# A menu item on the games selected: puts their names on the clipboard.
games_copy_name = { $count ->
        [one] Copy Name
       *[other] Copy Names
    }

# What the plugin does, on the Plugins page of the settings.
games_description = The games Steam, Heroic, Lutris and other launchers installed, in one place with their covers

# folder: a folder of games on a drive or a server that is slow to answer.
games_drive_waits = { $folder } does not answer yet: its games appear once it does

# What the place of the games says when no launcher has one installed.
games_empty = No games installed

# Under “No games installed”: how the place fills.
games_empty_detail = Games you install with Steam, Heroic, Lutris or another launcher appear here.

# Why a game did not start, after “…did not start:”. Begins in lower case. folder: where it is installed.
games_files_missing = its files are not in { $folder }; is its drive connected?

# What a game is, in its row's Type: launcher is the program that installed it (Steam, Heroic, Lutris).
games_kind = { $launcher } game

# Why a game does not start: the program that installed it (Steam, Lutris) is gone. It ends an error, after what was being done.
games_launcher_not_found = { $launcher } was not found on this computer

# launcher: the program that installed them (Steam, Lutris); error: why its library could not be read.
games_library_failed = The games of { $launcher } could not be read: { $error }

games_menu = A game's menu

# Read by agents and in F1's list of actions.
games_menu_description = The context menu's items for the games selected in Games. Answers from memory

# An item of a game's menu: shows the folder it is installed in.
games_menu_files = Show Game Files

# An item of a game's menu: opens the program that installed it (Steam, Lutris).
games_menu_launcher = Show in { $launcher }

# The first item of a game's menu, and a button: starts the game.
games_menu_play = Play

# Why a game is not started. launcher: RetroArch, whose programs that play a console's games are called cores; name: the game.
games_no_core = { $launcher } has no core chosen for { $name }. Open it there once and choose one: then it plays from here too.

# Why a game's files are not shown. launcher: the program that installed it; name: the game.
games_no_folder = { $launcher } does not say where { $name } is installed

# Why a games:/ address opens nothing. name: what was typed after games:/, where steam or heroic is expected.
games_no_launcher = No launcher here is called { $name }

# Why nothing was started: no game is selected.
games_none_selected = Select a game first

# name: a game; error: why its launcher did not start it.
games_not_started = { $name } did not start: { $error }

# A question in a toast, once, where Steam or another launcher has a game installed and the Games plugin is off. Its button: Show Games.
games_offer = There are games on this computer. Show them all in one place, by their covers?

# The button of that question: turns the Games plugin on, which adds Games to the sidebar.
games_offer_accept = Show Games

# Why nothing was started: several games are selected.
games_one_at_a_time = Select one game

# A command: starts the game selected, in the program that installed it.
games_play = Play game

# Read by agents and in F1's list of actions.
games_play_description = Start the game selected in Games, with the launcher that installed it

# A command: shows the folder the game selected is installed in.
games_show_files = Show game files

# Read by agents and in F1's list of actions.
games_show_files_description = Show the folder the game selected in Games is installed in

# A command: opens the program that installed the game selected, at the game's page where it has one.
games_show_in_launcher = Show game in its launcher

# Read by agents and in F1's list of actions.
games_show_in_launcher_description = Open the launcher that installed the game selected in Games, at the game's page where the launcher can be asked for it

# A message as a game starts, which may take a while. name: the game; launcher: the program that starts it (Steam).
games_starting = Starting { $name } with { $launcher }…

# The place that lists the games installed on this computer: in the sidebar, its tab, its heading.
# noun
games_title = Games

# A view among List and Grid, for the games alone: large covers.
games_view = Covers
