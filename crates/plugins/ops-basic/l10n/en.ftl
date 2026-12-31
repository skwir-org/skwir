# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# A command's title, in the list of actions: nothing waits to be pasted any more.
ops_basic_clipboard_clear = Forget cut or copied files

# Read by agents and in F1's list of actions.
ops_basic_clipboard_clear_description = Empty the clipboard; files that were cut stay where they are

# An error of Paste: the clipboard holds a picture or a text, and what the pane shows is no folder (a tag, a search, the trash). In lower case.
ops_basic_content_needs_folder = a picture or a text is pasted as a file: open a folder first

# An error of Paste in the trash: only files cut (moved) go there, never copies.
ops_basic_copied_into_trash = Copied files cannot be put in the trash: cut them instead

# An error of Paste in the trash, on a Mac: only files moved go there, never copies; files are moved with Move Item Here (Option-Command-V).
ops_basic_copied_into_trash_move = Copied files cannot be put in the trash: move them there instead

# What Copy Path says once the paths are on the clipboard, as text.
ops_basic_copied_paths = { $count ->
        [1] Copied the path
       *[other] Copied { $count } paths
    }

# A command's title, in the list of actions: the files are copied where they are pasted.
ops_basic_copy = Copy

# Read by agents and in F1's list of actions.
ops_basic_copy_description = Remember the selection, or the entries given, for a later paste (copy)

# A command's title, in the list of actions: the files' paths are copied as text.
ops_basic_copy_paths = Copy paths

# Read by agents and in F1's list of actions.
ops_basic_copy_paths_description = The selected paths, or the entries', or with nothing selected the folder shown, as text for the clipboard, one per line

# A command's title, in the list of actions: the files are moved where they are pasted.
ops_basic_cut = Cut

# Read by agents and in F1's list of actions.
ops_basic_cut_description = Remember the selection, or the entries given, for a later paste (move)

# A command's title: another application pasted the files cut in Skwir by copying them and asks Skwir to remove the originals (Windows), which ends their move.
ops_basic_cut_pasted = Finish moving the files cut

# A command's description, read where Skwir lists its commands for the user (no agent or script is offered it).
ops_basic_cut_pasted_description = End the move of the files cut here that another application pasted by copying them, asking for the originals to go (Windows): a plan removing for good those given that are still the files cut, only what the cut held as it was made, as it was then. Asked by the system's clipboard alone, never by an agent or a script

# An action's title, in the list of actions and the History: the files cut in Skwir that another application pasted by copying them, removed here to end their move. Begins in lower case: said inside other words too.
ops_basic_end_move_title = { $count ->
        [1] finish moving { $name }, pasted in another application
       *[other] finish moving { $count } items, pasted in another application
    }

# A context menu's item: the files are copied where they are pasted.
ops_basic_menu_copy = Copy

# A context menu's item: copies the file's path (or the folder's) as text.
ops_basic_menu_copy_path = Copy Path

# A context menu's item, for several files: copies their paths as text, one a line.
ops_basic_menu_copy_paths = Copy Paths

# A context menu's item: the files are moved where they are pasted.
ops_basic_menu_cut = Cut

# A context menu's item: deletes the files for good, after asking.
ops_basic_menu_delete = Delete Permanently

# A context menu's item, on a folder's background: makes an empty file in it, asking its name.
ops_basic_menu_new_file = New File

# A context menu's item, on a folder's background: makes a folder in it, asking its name.
ops_basic_menu_new_folder = New Folder

# A context menu's item: opens the folder in a new tab.
ops_basic_menu_open_tab = Open in New Tab

# A context menu's item: opens the folder in a new window.
ops_basic_menu_open_window = Open in New Window

# A context menu's item, on a folder's background: puts what was cut or copied in the folder.
ops_basic_menu_paste = Paste

# A context menu's item, on a folder's background: reads the folder again.
ops_basic_menu_refresh = Refresh

# A context menu's item: renames the file.
ops_basic_menu_rename = Rename

# A context menu's item, where files of many folders are listed (a search): shows the file in the folder it is in.
ops_basic_menu_show_in_folder = Show in Folder

# A context menu's item: moves the files to the trash, from where they can be restored.
ops_basic_menu_trash = Move to Trash

# On a Mac, as Finder says it: a menu item and an action's title (Option-Command-V) that moves what was copied into the folder shown, where Paste would copy it.
ops_basic_move_here = Move Item Here

# Why Copy and Cut do nothing on what is listed but is no file or folder (an application).
ops_basic_no_file = What is selected is no file: it cannot be copied or moved

# An error of Paste: what the pane shows (a search) takes no files. In lower case.
ops_basic_nothing_pasted_here = nothing can be pasted here

# An error of Paste: the clipboard named no file. In lower case.
ops_basic_nothing_to_paste = nothing to paste

# An error of Paste: the pane pasted into shows no folder or place. In lower case.
ops_basic_pane_shows_nothing = the pane shows nothing

# A command's title, in the list of actions: what was cut or copied is put in the folder shown.
ops_basic_paste = Paste

# A command's title: the picture or the text on the clipboard is made a new file in the folder shown.
ops_basic_paste_content = Paste as a file

# A command's description, read where Skwir lists its commands for the user (no agent or script is offered it).
ops_basic_paste_content_description = Make a new file, in the folder the pane shows, of the picture or the text on the clipboard (plan). Asked by the window that read it, never by an agent or a script

# Read by agents and in F1's list of actions. clipboard and move are arguments' names, as typed.
ops_basic_paste_description = Copy or move the clipboard into the current directory (plan): Skwir's, or the files given as `clipboard`; `move` moves what was copied (a Mac's Move Item Here, where files have no Cut)

# An action's title: the picture on the clipboard is made a new file in the folder. Begins in lower case: said inside other words too.
ops_basic_paste_picture = paste a picture in { $folder }

# An action's title: the text on the clipboard is made a new file in the folder. Begins in lower case: said inside other words too.
ops_basic_paste_text = paste a text in { $folder }

# An error of Copy Path: a file's name is bytes no text spells (not UTF-8).
ops_basic_path_not_text = The path of { $name } is not text the clipboard can hold

ops_basic_plugin_description = Default key bindings, context menu, and clipboard

ops_basic_plugin_title = Basic operations
