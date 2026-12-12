# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# An action's name, on a Mac: it opens the page of System Settings where Skwir is given Full Disk Access, which the system asks before a program reads the trash.
trash_allow = Allow Skwir to show the trash

# Read by agents and in F1's list of actions.
trash_allow_description = Open the Full Disk Access page of System Settings, where a Mac lets Skwir read the trash

# On a Mac, why the page of System Settings where Skwir is given Full Disk Access did not open. error: why.
trash_allow_failed = Could not open System Settings: { $error }

trash_empty = The trash is empty

trash_empty_all = Empty the trash

trash_empty_all_description = Delete every file in the trash for good (plan, irreversible)

trash_empty_detail = Files moved to the trash wait here until it is emptied: restore them from their menu.

# Under the question before emptying a Mac's trash: another user's folders, and items locked so that only an administrator may unlock them (by another user, or by the system), are left, for Finder to remove once given an administrator's password. Another user's files go with the rest.
trash_empty_left = { $count ->
        [one] One item stays, as only an administrator may remove it: empty the trash in Finder to remove it.
       *[other] { $count } items stay, as only an administrator may remove them: empty the trash in Finder to remove them.
    }

# Under the question before emptying a Mac's trash: items locked in Finder (Get Info, Locked) are unlocked and deleted with the rest.
trash_empty_locked = { $count ->
        [one] One item is locked: it is deleted too.
       *[other] { $count } items are locked: they are deleted too.
    }

# Under the question before emptying a Mac's trash: items locked in Finder are unlocked and deleted with the rest; another user's folders, and items locked so that only an administrator may unlock them, are left, for Finder to remove once given an administrator's password.
trash_empty_locked_left = Locked items are deleted too. { $count ->
        [one] One item stays, as only an administrator may remove it: empty the trash in Finder to remove it.
       *[other] { $count } items stay, as only an administrator may remove them: empty the trash in Finder to remove them.
    }

# A button and a menu item: it asks before it empties.
trash_empty_menu = Empty Trash…

# An action's title: deleting for good what the trash holds. Begins in lower case: said inside other words too.
trash_empty_title = empty the trash

trash_folder_empty = This folder is empty

trash_folder_empty_detail = Nothing it held is left in the trash.

trash_list = List the trash

trash_list_description = Return the files in the trash: each one's name, where it came from, where it is, and when it was put there

# An action's title: moving files to the trash. Begins in lower case: said inside other words too.
trash_move_title = move to trash

# Under "You don't have permission to open this folder" in place of the trash's files, on a Mac: the system lets a program read the trash only once the user allows it Full Disk Access (Privacy & Security, in System Settings).
trash_needs_access = Skwir needs Full Disk Access to show the trash. Turn it on for Skwir in System Settings, then open Skwir again.

# Why Empty Trash does nothing on a Mac: the trash holds only another user's folders, or items locked so that only an administrator may unlock them (by another user, or by the system), which Finder removes once given an administrator's password.
trash_only_left = Only an administrator may remove what the trash holds: empty it in Finder to remove it.

# A button under the words saying Skwir needs Full Disk Access to show the trash: it opens that page of the Mac's System Settings.
trash_open_privacy = Open Privacy Settings

# Why files of a Mac's trash are not restored: neither Skwir nor Finder put them there, so nothing says where they were. name: the first such file, as the trash shows it.
trash_origin_unknown = { $count ->
        [one] Where { $name } came from is not known: drag it out of the trash to where you want it.
       *[other] Where { $count } of these files came from is not known: drag them out of the trash to where you want them.
    }

trash_plugin_description = The trash as a place: restore its files, delete them for good, empty it

trash_plugin_title = Trash

trash_put = Put in the trash

# Read by agents and in F1's list of actions.
trash_put_description = Move files to the trash (plan): a pane's selection, or the entries given (files dropped on the Trash)

trash_restore = Restore from the trash

trash_restore_description = Put files of the trash back where they came from (plan): the trash pane's selection, or the entries given

# An action's title: putting files of the trash back where they came from. Begins in lower case: said inside other words too.
trash_restore_title = restore from the trash

# The place that holds what was moved to the trash.
# noun
trash_title = Trash
