# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# Said when the application chosen as the default was it already. The type as the system describes it (PNG image), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way.
open_with_already_opens = { $app } already opens { $kind ->
        [folder] folders
        [unnamed] files of this type
       *[file] { $description } files
    }

# A check in the chooser: makes the application chosen the default for the type. The type is as the system describes it (PNG image, plain text document), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way.
open_with_always_use = Always use for { $kind ->
        [folder] folders
        [unnamed] files of this type
       *[file] { $description } files
    }

open_with_cancelled = opening cancelled

# A link after Properties' Opens with: chooses another application for the file's type.
open_with_change = Change…

open_with_choices = List applications for the selection

# Read by agents: the words in backticks are the command's arguments and commands, as written.
open_with_choices_description = List the applications that open the selected entries (or the pane's folder with `here`), recommended first, each with the `open_with` invocation that opens them; with `defaults`, each with the `open_with.set_default` that makes it the default for their type

# The title of the chooser of applications for the selection.
open_with_chooser = Open with

# The title of the chooser of applications: the file it opens, or how many.
open_with_chooser_title = { $count ->
        [1] Open { $name } with
       *[other] Open { $count } items with
    }

# Under an application's name in the chooser: it is the default.
open_with_default = Default

# Under an application's name in the chooser: it is the default, and what it is, as its desktop entry says (Image Viewer).
open_with_default_generic = Default · { $generic }

# An error: the path named is not there.
open_with_does_not_exist = { $path } does not exist

open_with_edit_associations = Rewrite a type's default application lines

open_with_edit_associations_description = Set the lines a MIME type has in one mimeapps.list (default, added and removed associations); what Undo and Redo of a default run

# A setting's title on the General page: the application that opens folders for every program.
open_with_file_manager = Default file manager

# Said in place of a program's name, under the Default file manager setting, when it cannot be read.
open_with_file_manager_another = Another program

# Open With and Always use are what a menu and its check box are called.
open_with_file_manager_description = Which application opens folders for every program: the same choice as Open With's Always use on a folder, and as the desktop's own settings.

# What a setting's description says after its first sentence, in its tooltip. Show in Folder is what browsers call the command.
open_with_file_manager_description_more = With Skwir chosen, another program's Show in Folder opens the folder in Skwir with its files selected, even when Skwir is not running.

# Said under the Default file manager setting with Skwir chosen, while another program (Dolphin's daemon) answers other programs and does not let go: program is its name.
open_with_file_manager_held = { $program } still shows the files other programs show in their folder, until it ends

open_with_file_manager_list = The default file manager

open_with_file_manager_list_description = The application that opens folders for every program, as Settings lists it: the applications that open folders to choose from, each with the `open_with.set_default` that makes it the default, and whether Skwir shows the files other programs show in their folder. Answers from memory

# Said under the Default file manager setting where Skwir's package did not install its entry (a build run from its folder).
open_with_file_manager_not_installed = Skwir cannot be chosen here: its desktop entry is not installed

# Said under the Default file manager setting while another application is chosen: what choosing Skwir gives.
open_with_file_manager_offer = Chosen, Skwir also shows the files other programs show in their folder

# Said under the Default file manager setting while the desktop's applications are read.
open_with_file_manager_reading = Reading the applications that open folders…

# Said under the Default file manager setting with Skwir chosen.
open_with_file_manager_shows = Skwir also shows the files other programs show in their folder

# The Default file manager setting's choice when the desktop names none, and nothing opens folders.
open_with_file_manager_unchosen = Not chosen

# The Default file manager setting's choice when the desktop names none: app is what opens folders meanwhile, as its desktop entry names it.
open_with_file_manager_unchosen_opens = Not chosen ({ $app })

# Said when a program that no application opens is opened (double-click, Enter), with buttons that run it. name: the file's name.
open_with_is_a_program = { $name } is a program

# Said when a program that no application opens is opened, while its file's permissions do not let the user run it. name: the file's name.
open_with_is_a_program_not_runnable = { $name } is a program, but its file is not marked as one you may run

open_with_menu = Name the default application in a menu

open_with_menu_description = A menu's Open for the selection, or for the files named (the preview's: `entries`, as the pane lists them), naming the default application they share, and the other applications for their types in its Open With submenu; no items when their types or the applications are not known yet. Answers from memory

# Properties' Opens with, for a file no application opens.
open_with_no_application = No application

open_with_no_applications = No applications found

# An error an agent or a script reads: the pane shows no folder yet.
open_with_no_location = pane has no location

# An error an agent or a script reads: the pane it named is not there.
open_with_no_such_pane = no such pane

# Said once a default is taken back and nothing opens the type. The type as the system describes it (PNG image), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way.
open_with_none_opens = No application opens { $kind ->
        [folder] folders
        [unnamed] files of this type
       *[file] { $description } files
    }

# Said when a pipe, a socket or a device is opened: what would wait or act is never opened.
open_with_not_a_file = { $name } is not a file: Skwir does not open it

# Why Run did nothing: the file is not one the user may run (its mode), or its name says it is no program (a picture, a document). name: the file's name.
open_with_not_a_program = { $name } is no program you may run

open_with_not_changed = The default application was not changed: { $error }

# An error: the application's desktop file ID (org.gnome.Loupe.desktop) is as it was given.
open_with_not_installed = no application { $id } is installed

# An error: the file named is not one of the user's mimeapps.list files.
open_with_not_your_list = { $path } is not one of your lists of default applications

open_with_nothing_to_open = nothing to open

# Under an application's name in the chooser of a default: the one that opens the type now.
open_with_now = Now

# Said once a default application is chosen, with Undo. The application is named as its desktop entry names it; the type as the system describes it (PNG image), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way.
open_with_now_opens = { $app } now opens { $kind ->
        [folder] folders
        [unnamed] files of this type
       *[file] { $description } files
    }

# An error an agent or a script reads: Show Package Contents was asked with no package, or several things, selected. A package is a folder macOS shows as one file (an application).
open_with_one_package = select one package to show what it holds

# Why Run did nothing: nothing, or more than one file, is selected.
open_with_one_program = Select one program to run

open_with_one_type_at_a_time = A default application is chosen for one type of file at a time

# A menu item and the action's name: enters the folder, or opens the files with their default applications.
open_with_open = Open

# Read by agents and in F1's list of actions.
open_with_open_description = Enter the selected directory, or open the selected files with the default application of their type, as the desktop's lists choose it (the one the context menu names)

# The title of the chooser of a default application for a type, as the system describes it (PNG image, plain text document), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way.
open_with_open_files_with = Open { $kind ->
        [folder] folders
        [unnamed] files of this type
       *[file] { $description } files
    } with

# A button of the question asked when a program is opened: open the file in the application that opens its kind of file (a script in its editor). app: the application's name.
open_with_open_in_button = Open in { $app }

open_with_open_terminal = Open terminal here

open_with_open_terminal_description = Open a terminal in the selected folder, else the folder shown, else (in a search) the folder holding the selection

# A context menu item: opens a terminal in the folder.
open_with_open_terminal_menu = Open Terminal Here

open_with_open_with = Open with an application by desktop ID

# A menu item opening the selection with its default application, named as its desktop entry names it.
open_with_open_with_app = Open With { $app }

open_with_open_with_description = Open the selected entries (or the pane's folder with `here`) with the application whose desktop file ID is `app`

# A row of Properties: the application the file's type opens with.
open_with_opens_with = Opens with

# The last item of the Open With submenu: chooses among every application.
open_with_other_application = Other Application…

# A heading in the chooser of applications: every other application.
open_with_other_applications = Other applications

open_with_plugin_description = Open files with their default application or one you choose, and open a terminal here

open_with_plugin_title = Open with

# A setting's title on the General page: what a double-click or Enter does with a program (a compiled program, a script, an AppImage).
open_with_programs = Opening a program

# A choice of the setting Opening a program: ask whether to run it, run it in a terminal or open it.
open_with_programs_ask = Ask each time

open_with_programs_description = What a double-click or Enter does with a program you may run: a compiled program, a script, an AppImage.

# What a setting's description says after its first sentence, in its tooltip.
open_with_programs_description_more = Only a file opened alone counts, which is a program by its name and by its contents: a photo marked as executable, or a program named as a document, never runs. Opened, a script shows in the application that opens its kind of file, and a program that nothing opens offers to run it.

# A choice of the setting Opening a program: as any file of its kind opens (a script in its editor).
open_with_programs_open = Open it

# A choice of the setting Opening a program: run it in the background.
open_with_programs_run = Run it

open_with_properties = Name the default application in Properties

open_with_properties_description = Properties' Opens with row for one file: the application its type opens with, and the way to change it

# A heading in the chooser of applications: those that open the type itself.
open_with_recommended = Recommended

# A heading in the chooser of applications: those that open a type it is a kind of (plain text, for a C source).
open_with_related = Related

# A context menu item and a command: run the program selected (a program, a script, an AppImage), in its folder, in the background.
open_with_run = Run

# A button of what is said of a program opened: run it in the background.
open_with_run_button = Run

open_with_run_description = Run the one program selected (a file the user may run whose name says it is a program, a script, an AppImage, or says nothing of it), or the one `path` names (alike), in its folder, in the background: what it writes goes nowhere

# A program the user ran in the background (Run) ended badly, said with a button that runs it again in a terminal, which shows what it wrote. name: the file's name; why: how it ended (it ended with status 127, it crashed).
open_with_run_ended = { $name } failed: { $why }

# A program the user ran from its menu did not start. name: the file's name; error: why (not a program the system can start, no permission).
open_with_run_failed = run { $name }: { $error }

# A context menu item and a command: run the program selected in a terminal, which stays open once it ends.
open_with_run_in_terminal = Run in Terminal

# A button of what is said of a program opened: run it in a terminal, which stays open once it ends.
open_with_run_in_terminal_button = Run in Terminal

open_with_run_in_terminal_description = Run the one program selected or the one `path` names, as Run does, in a terminal in its folder, which stays open on the user's shell once it ends

open_with_run_in_terminal_menu = Run in Terminal

open_with_run_menu = Run

# Asked when a program is opened (double-click, Enter) and the user chose to be asked, with buttons Run, Run in Terminal and, where an application opens it, Open in that application. name: the file's name.
open_with_run_program = Run { $name }?

# The chooser's field, before anything is typed in it.
open_with_search_applications = Search applications

# A heading of a section of the settings.
open_with_section_opening = Opening files

open_with_set_default = Set the default application for a type

open_with_set_default_description = Make the application whose desktop file ID is `app` the default for the MIME type `mime`, in the user's mimeapps.list; the notification offers Undo. On Windows, which lets no program choose one, its own Open with dialog is shown for the file named in `entries`, where the user chooses

# A context menu item and a command: show what a package holds, as a folder, instead of opening it. A package is a folder macOS shows as one file (an application, an .rtfd document); the words are Finder's.
open_with_show_package_contents = Show Package Contents

open_with_show_package_contents_description = Show what the selected package holds (a folder macOS shows as one file: an application, an .rtfd document), as a folder, instead of opening it

# An error an agent or a script reads, on Windows: a default application can only be chosen in Windows' own dialog, which is shown for a file of the type.
open_with_windows_names_a_file = On Windows, the default application is chosen in its Open with dialog, for a file: name one (entries)

# Said on Windows once its own Open with dialog opened the first of the files selected with the application chosen there: the dialog does not say which it was, and the default it left is not one Skwir can take for it, so the others were not opened.
open_with_windows_others_left = { $count ->
        [one] The other file was not opened: Windows does not say which application was chosen
       *[other] The { $count } other files were not opened: Windows does not say which application was chosen
    }
