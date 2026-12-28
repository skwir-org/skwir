# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was stopped while it looked through a folder, by the user or as Skwir closed.
cleaners_cancelled = stopped before the end

# A command's title (F1's list, agents): what a folder's Clean Up submenu offers.
cleaners_clean_up_menu = Name the cleaners in a folder's menu

cleaners_clean_up_menu_description = The items of a folder's Clean Up submenu: finding duplicates, similar pictures and empty folders below the folder selected alone, else the folder shown when nothing is selected, else `folder`; each only while what it tells files by is read. Answers from memory

# Said under a step of the review of a plan putting duplicate files in the trash: why this copy goes. kept: the copy kept, by its path below the folder looked through.
cleaners_duplicate_mark = The same as { $kept }, which is kept

# A command's title (the palette, F1's list): look below a folder for files whose contents are alike, and offer to put all but one copy of each in the trash.
cleaners_duplicates = Find duplicates to trash

# What the command Find duplicates to trash does, read by agents and in F1's list of actions.
cleaners_duplicates_description = Files below a folder whose contents are the same (by their hash): the oldest copy of each is kept, the others are put in the trash (plan, reviewed). Hard links are one file, never duplicates; empty files are left out

# Said in the review of a plan putting duplicate files in the trash: files of no size are never taken as copies of one another.
cleaners_duplicates_empty = { $count ->
        [one] { $count } empty file is left out: every empty file is alike.
       *[other] { $count } empty files are left out: every empty file is alike.
    }

# Said in the review of a plan putting duplicate files in the trash: which copies stay. groups: how many groups of copies; kept: the copies kept, by their paths below the folder looked through.
cleaners_duplicates_kept = { $groups ->
        [one] The copy modified first is kept: { $kept }.
       *[other] Of each group of copies, the one modified first is kept: { $kept }.
    }

# An error: duplicate files were asked for, and no plugin reads what files hold (their hashes): Index, a plugin's name, is off. Settings, Plugins is where it is turned on.
cleaners_duplicates_no_hashes = Duplicates are told by what files hold, which the Index plugin reads, and it is off: turn it on in Settings, Plugins

# An error: a search for duplicate files found none. root: the folder looked through.
cleaners_duplicates_none = no duplicates below { $root }

# An error: a search for duplicate files found none, but could not read some of the files it would have compared. root: the folder looked through; count: how many files.
cleaners_duplicates_none_unread = { $count ->
        [one] no duplicates below { $root }; { $count } file whose size another has could not be read
       *[other] no duplicates below { $root }; { $count } files whose size others have could not be read
    }

# An action's title: putting copies of files found elsewhere in the trash. Begins in lower case: said inside other words too (undo move 3 duplicate copies to the trash).
cleaners_duplicates_title = { $count ->
        [one] move { $count } duplicate copy to the trash
       *[other] move { $count } duplicate copies to the trash
    }

# Said in the review of a plan putting duplicate files in the trash: files whose contents could not be compared (unreadable, or nothing reads their hash).
cleaners_duplicates_unread = { $count ->
        [one] { $count } file whose size another has could not be read, and is left out.
       *[other] { $count } files whose size others have could not be read, and are left out.
    }

# What the window's Activity panel says while duplicate files are looked for, below a folder: folder is its name.
cleaners_duplicates_working = Find duplicates in { $folder }

# A command's title (the palette, F1's list): look below a folder for folders that hold nothing, and offer to put them in the trash.
cleaners_empty_folders = Find empty folders to trash

# What the command Find empty folders to trash does, read by agents and in F1's list of actions.
cleaners_empty_folders_description = Folders below a folder that hold nothing at all, not even a hidden file, or only empty folders, put in the trash, the outermost of each (plan, reviewed). The folder itself, what is hidden in it and every folder that is a place (the sidebar's, the desktop's own, a bookmark) are kept

# What the window's Activity panel says while folders that hold nothing are looked for, below a folder: folder is its name.
cleaners_empty_folders_working = Find empty folders in { $folder }

# Said under a step of the review of a plan putting empty folders in the trash: why this folder goes. inside: how many empty folders it holds, which go with it.
cleaners_empty_mark = { $inside ->
        [0] It holds nothing
        [one] It holds only { $inside } empty folder
       *[other] It holds only { $inside } empty folders
    }

# An error: a search for empty folders found none. root: the folder looked through.
cleaners_empty_none = no empty folders below { $root }

# Said in the review of a plan putting empty folders in the trash: folders that are places are never taken: those of the sidebar's (a drive's, a server's, a saved place's), the desktop's own (Music, Templates, Public…) and bookmarked folders.
cleaners_empty_places = { $count ->
        [one] { $count } folder that is a place (the sidebar's, your desktop's own, a bookmark) is kept, however empty.
       *[other] { $count } folders that are places (the sidebar's, your desktop's own, a bookmark) are kept, however empty.
    }

# An action's title: putting folders that hold nothing in the trash. Begins in lower case: said inside other words too (undo move 3 empty folders to the trash).
cleaners_empty_title = { $count ->
        [one] move { $count } empty folder to the trash
       *[other] move { $count } empty folders to the trash
    }

# Said in the review of a plan putting empty folders in the trash: folders holding only empty folders are taken whole, with those.
cleaners_empty_within = { $count ->
        [one] { $count } empty folder within them goes with them.
       *[other] { $count } empty folders within them go with them.
    }

# An item of a folder's Clean Up submenu: look below the folder for files with the same contents, and offer to put all but one copy of each in the trash, reviewed first.
cleaners_find_duplicates = Find Duplicates

# An item of a folder's Clean Up submenu: look below the folder for folders holding nothing, and offer to put them in the trash, reviewed first.
cleaners_find_empty_folders = Find Empty Folders

# An item of a folder's Clean Up submenu: look below the folder for pictures that look alike, and offer to put all but one of each in the trash, reviewed first.
cleaners_find_similar_pictures = Find Similar Pictures

# An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was asked of a folder inside a trash. folder: its path.
cleaners_in_trash = { $folder } is in the trash

# The last item of a list of files or folders a cleaner's plan names: how many more it does not name.
cleaners_more = { $count ->
        [one] { $count } more
       *[other] { $count } more
    }

# An error: old downloads were asked for, and the desktop names no Downloads folder, or it is not there.
cleaners_no_downloads = there is no Downloads folder

# An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was asked of a server's folder mounted by a program (sshfs, rclone, GVfs), where nothing can be put in a trash. folder: its path.
cleaners_no_trash_there = { $folder } is in a network folder a program mounts, which keeps no trash: what a cleaner finds goes to the trash

# Three sentences of what the review says of a cleaner's plan, one after the other: each is a whole sentence of its own.
cleaners_note_three = { $first } { $second } { $third }

# Two sentences of what the review says of a cleaner's plan, one after the other: each is a whole sentence of its own.
cleaners_note_two = { $first } { $second }

# What the Cleaners plugin does, under its name on the Plugins page.
cleaners_plugin_description = Finds duplicate files, similar pictures, empty folders and old downloads, and offers to put them in the trash: you review what it found before anything moves

# A plugin's name on the Plugins page: it finds duplicate files, similar pictures, empty folders and old downloads, and offers to put them in the trash.
cleaners_plugin_title = Cleaners

# An error: a cleaner could not list the folder it was asked to look through. folder: its path; error: what the system said.
cleaners_root_not_read = { $folder } could not be read: { $error }

# An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was asked of a folder the Exclusions page keeps private. root: the folder's path.
cleaners_root_private = { $root } is private: nothing in it is looked through

# A command's title (the palette, F1's list): look below a folder for pictures that look alike (resized or re-encoded copies), and offer to put all but the best of each group in the trash.
cleaners_similar = Find similar pictures to trash

# What the command Find similar pictures to trash does, read by agents and in F1's list of actions. distance is the argument's name, as written.
cleaners_similar_description = Pictures below a folder that look alike, by a hash of their looks read from their thumbnails: resized, re-encoded or lightly edited copies. Of each group the one with the most pixels is kept, then the one modified first; the others are offered for the trash, each marked unsure and left out until checked in the review (plan, reviewed). Hard links are one file. distance (0 to 16, 10 when omitted) is in how many of 64 bits two pictures may differ

# Said in the review of a plan putting pictures that look alike in the trash: which pictures stay. groups: how many groups of pictures; kept: the pictures kept, by their paths below the folder looked through.
cleaners_similar_kept = { $groups ->
        [one] Of pictures that look alike, the one with the most pixels is kept, then the one modified first: { $kept }.
       *[other] Of each group of pictures that look alike, the one with the most pixels is kept, then the one modified first: { $kept }.
    }

# Said under a step of the review of a plan putting pictures that look alike in the trash: why this picture goes. kept: the picture kept, by its path below the folder looked through.
cleaners_similar_mark = Looks like { $kept }, which is kept

# Said under a step of the review of a plan putting pictures that look alike in the trash: why this picture goes. kept: the picture kept, by its path below the folder looked through.
cleaners_similar_mark_larger = Looks like { $kept }, which is kept: it has more pixels

# Said under a step of the review of a plan putting pictures that look alike in the trash: why this picture goes, the kept one having as many pixels. kept: the picture kept, by its path below the folder looked through.
cleaners_similar_mark_older = Looks like { $kept }, which is kept: it was modified first

# An error: similar pictures were asked for, and no plugin reads what pictures look like (a hash of their thumbnails): Index, a plugin's name, is off. Settings, Plugins is where it is turned on.
cleaners_similar_no_looks = Similar pictures are told by their looks, which the Index plugin reads, and it is off: turn it on in Settings, Plugins

# An error: a search for pictures that look alike found none. root: the folder looked through.
cleaners_similar_none = no similar pictures below { $root }

# An error: a search for pictures that look alike found none, but could not read some pictures (no thumbnail could be made of them). root: the folder looked through; count: how many pictures.
cleaners_similar_none_unread = { $count ->
        [one] no similar pictures below { $root }; { $count } picture could not be read
       *[other] no similar pictures below { $root }; { $count } pictures could not be read
    }

# Said in the review of a plan putting pictures that look alike in the trash: pictures of a single color (blank) are never taken as alike.
cleaners_similar_plain = { $count ->
        [one] { $count } picture of one color is left out: it has no looks to compare.
       *[other] { $count } pictures of one color are left out: they have no looks to compare.
    }

# An action's title: putting pictures that look like others kept in the trash. Begins in lower case: said inside other words too (undo move 3 similar pictures to the trash).
cleaners_similar_title = { $count ->
        [one] move { $count } similar picture to the trash
       *[other] move { $count } similar pictures to the trash
    }

# An error said to an agent or a script that asked for similar pictures with too large a distance: distance is the argument's name, as written; most: the largest allowed.
cleaners_similar_too_far = distance is at most { $most }

# Said in the review of a plan putting pictures that look alike in the trash: pictures whose looks could not be read (no thumbnail could be made of them).
cleaners_similar_unread = { $count ->
        [one] { $count } picture could not be read, and is left out.
       *[other] { $count } pictures could not be read, and are left out.
    }

# What the window's Activity panel says while pictures that look alike are looked for, below a folder: folder is its name.
cleaners_similar_working = Find similar pictures in { $folder }

# A command's title (the palette, F1's list): look in the Downloads folder for files untouched for a long while, and offer to put them in the trash.
cleaners_stale_downloads = Find old downloads to trash

# What the command Find old downloads to trash does, read by agents and in F1's list of actions.
cleaners_stale_downloads_description = Files in your Downloads folder, and below it, untouched for 90 days (or the days given, 24 hours each): neither modified nor made, renamed or moved there since, whatever date they carry, put in the trash (plan, reviewed). A download still being written is never taken

# What the window's Activity panel says while files untouched for a long while are looked for in the Downloads folder: folder is its name.
cleaners_stale_downloads_working = Find old downloads in { $folder }

# Said under a step of the review of a plan putting old downloads in the trash: why this file goes. days: how many days (of 24 hours) since it was last modified, made, renamed or moved there.
cleaners_stale_mark = { $days ->
        [one] Untouched for { $days } day
       *[other] Untouched for { $days } days
    }

# An error said to an agent or a script that asked for old downloads with an age of 0 days: older_than_days is the argument's name, as written.
cleaners_stale_no_days = older_than_days is at least 1

# An error: a search for old downloads found none. days: the age asked, in days of 24 hours; folder: the Downloads folder's path.
cleaners_stale_none = { $days ->
        [one] nothing in { $folder } is older than a day
       *[other] nothing in { $folder } is older than { $days } days
    }

# Said in the review of a plan putting old downloads in the trash: which files it takes. days: the age asked; folder: the Downloads folder's path.
cleaners_stale_note = { $days ->
        [one] Files in { $folder } untouched for more than a day, of 24 hours: neither modified nor made, renamed or moved there since, whatever date they carry.
       *[other] Files in { $folder } untouched for more than { $days } days, of 24 hours each: neither modified nor made, renamed or moved there since, whatever date they carry.
    }

# An action's title: putting files of the Downloads folder untouched for a long while in the trash. Begins in lower case: said inside other words too (undo move 3 old downloads to the trash).
cleaners_stale_title = { $count ->
        [one] move { $count } old download to the trash
       *[other] move { $count } old downloads to the trash
    }

# Said in the review of a plan putting old downloads in the trash: files never taken, since a clock set wrong says nothing of their age.
cleaners_stale_unsure = { $count ->
        [one] { $count } file dated in the future is left out.
       *[other] { $count } files dated in the future are left out.
    }

# Said where a cleaner (duplicates, similar pictures, empty folders, old downloads) is asked again of a folder it looks through already. task: what it does, as Activity names it (Find duplicates in “Photos”).
cleaners_under_way = { $task } is under way already: what it finds is proposed for review once it ends
