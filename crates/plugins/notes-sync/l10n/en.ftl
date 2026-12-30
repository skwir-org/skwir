# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# The button adding a folder to the list of those whose notes are kept in a notes file.
notes_sync_add = Add Folder

# Said after a sync that found nothing to change, here or in the notes file. folder: its name.
notes_sync_agree = The notes of { $folder } and its notes file agree

# Said after a sync of several folders that found nothing to change.
notes_sync_agree_many = The notes of { $count } folders and their notes files agree

# An error: a sync of a folder's notes was stopped while it read the folder, by the user or as Skwir closed.
notes_sync_cancelled = stopped before the end

# Why a notes file is not written: it changed (another machine synced) after this sync read it. file: its name.
notes_sync_changed_since = { $file } changed since it was read: sync again

notes_sync_command = Sync notes

# Read by agents and in F1's list of actions. notes-sync.folders and id are written as is.
notes_sync_command_description = Merge the notes of a folder listed in notes-sync.folders (by its `id`, or every one) with its notes file, three ways against this machine's last sync: a plan setting the notes of the files here that change, then writing the notes file

# Under a sync's title in its review. decided, names: counts.
notes_sync_decided_and_unnamed = Files whose rating or comment was changed here and on another machine: { $decided }, this machine's kept. Names that are not UTF-8 text, whose notes a notes file cannot hold: { $names }.

# Under a sync's title in its review.
notes_sync_decided_here = { $count ->
        [one] One file's rating or comment was changed here and on another machine: this machine's is kept.
       *[other] { $count } files' ratings or comments were changed here and on another machine: this machine's are kept.
    }

# A field of a folder whose notes are kept in a notes file: the file.
notes_sync_file = Notes file

# Under the Notes file field.
notes_sync_file_description = Where its notes are kept, made at the first sync: in a folder your other machines reach

# An error: a sync found no notes file where one was synced before. file: its path.
notes_sync_file_gone = { $file } is not there, though this folder was synced with it: connect its server or plug in its drive. To start it anew, take the folder off the list and add it again.

# An error: a folder's notes file could not be read. file: its path; error: what the system said.
notes_sync_file_unread = { $file } could not be read: { $error }

# An error: a folder's notes file could not be read. file: its path; reason: what is wrong with it.
notes_sync_file_wrong = { $file }: { $reason }

# A field of a folder whose notes are kept in a notes file: the folder.
notes_sync_folder = Folder

# Under the Folder field.
notes_sync_folder_description = The folder whose files' notes are kept, everything below it included

# Why a notes file cannot be written. file: its name.
notes_sync_folder_gone = the folder holding { $file } is not there: connect its server or plug in its drive, then sync again

# A list's title on the Tags and notes page: folders whose notes are kept in a notes file too.
notes_sync_folders = Notes kept in a file

# The description of the list of folders whose notes are kept in a notes file.
notes_sync_folders_description = Each folder's tags, ratings and comments, kept in a notes file where your other machines reach it too.

# Under the description of the list of folders whose notes are kept in a notes file, shown when asked.
notes_sync_folders_more = Keep it in a folder a sync tool shares, a server's folder or a git copy. Sync merges it with the files' own notes, here and on each machine.

# An error: a notes file of a later format. file: its path.
notes_sync_later = { $file } was written by a later version of Skwir: update Skwir to sync it

# An error: a sync was asked of a folder the list does not hold. id: the id it was given.
notes_sync_no_folder = No folder { $id } has its notes in a notes file

# Why a file named as a folder's notes file could not be read, after its path and a colon: its first line does not say it is one.
notes_sync_no_header = it is not a notes file of Skwir's

# An error: a sync was asked while the list of folders is empty.
notes_sync_none = No folder has its notes kept in a notes file: add one in Settings › Tags and notes

# Why a notes file could not be read, after its path and a colon.
notes_sync_not_utf8 = it is not UTF-8 text

# A plugin's description in Settings.
notes_sync_plugin_description = A folder's tags, ratings and comments kept in a notes file where you choose (a synced folder, a server's folder, a git copy), merged with the files' own when you sync

# A plugin's name in Settings: a folder's tags, ratings and comments kept in a file that another machine reads too.
notes_sync_plugin_title = Notes on several machines

# What a step undoing a sync did, said once it ran. Begins in lower case.
notes_sync_put_back_did = put { $file } back as it was

# A step undoing a sync: the notes file is put back as it was. Begins in lower case.
notes_sync_put_back_will = put { $file } back as it was

# An error: the folder whose notes are kept in a notes file could not be listed. folder: its path; error: what the system said.
notes_sync_root_not_read = { $folder } could not be read: { $error }

# An error: a folder whose notes are kept in a notes file is one the Exclusions page keeps private. folder: its path.
notes_sync_root_private = { $folder } is private: nothing in it is read

# A button on each folder whose notes are kept in a notes file: merges them now.
notes_sync_sync_now = Sync Now

# A task in Activity: a folder's notes merged with its notes file. folder: its name.
notes_sync_task = Sync the notes of { $folder }

# A task in Activity: several folders' notes merged with their notes files.
notes_sync_task_many = Sync the notes of { $count } folders

# A plan's title: a folder's notes merged with its notes file. Begins in lower case. folder: its name.
notes_sync_title = sync the notes of { $folder }

# A plan's title: several folders' notes merged with their notes files. Begins in lower case.
notes_sync_title_many = sync the notes of { $count } folders

# Under a sync's title in its review.
notes_sync_unnamed = { $count ->
        [one] One name is not UTF-8 text: a notes file cannot hold its notes.
       *[other] { $count } names are not UTF-8 text: a notes file cannot hold their notes.
    }

# What a step did, said once its plan ran. Begins in lower case.
notes_sync_write_did = kept the notes of { $folder } in { $file }

# A step of a plan, in its review: the notes file of a folder is written with the notes of its files merged. Begins in lower case. folder, file: their names.
notes_sync_write_will = keep the notes of { $folder } in { $file }

# Why a notes file could not be read, after its path and a colon. line: its number, from 1.
notes_sync_wrong_line = line { $line } is not a file's notes
