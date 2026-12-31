# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# The button adding a folder to the list of those whose notes are kept the same on several machines.
notes_sync_add = Add Folder

# Said after a sync that found nothing to change, here or elsewhere. folder: its name.
notes_sync_agree = The notes of { $folder } are the same here and on your other machines

# Said after a sync of several folders that found nothing to change.
notes_sync_agree_many = The notes of { $count } folders are the same here and on your other machines

# A question that stays, with the button Look Over: a folder set to sync by itself was never synced. folder: its name.
notes_sync_ask_first = The notes of { $folder } are ready for a first sync with your other machines

# A question that stays, with the button Look Over: tags, ratings or comments are gone from files, or an older copy of a file was put back, and Skwir did neither. folder: the synced folder's name.
notes_sync_ask_waits = { $count ->
        [one] A file in { $folder } had its notes lost or replaced outside Skwir. Look it over?
       *[other] { $count } files in { $folder } had their notes lost or replaced outside Skwir. Look them over?
    }

# A setting's title: notes are synced between machines by themselves.
notes_sync_automatic = Sync automatically

# Under the Sync automatically switch.
notes_sync_automatic_description = While Skwir is open, notes changed on one machine are changed on the others.

# What a setting's description says after its first sentence, in its tooltip.
notes_sync_automatic_more = What you change is shared a few seconds later, and what another machine changed is applied as its file arrives, without a review: History lists each sync and can undo it. Two things wait for you to look them over: a folder's first sync, and notes lost or replaced outside Skwir.

# Under the Sync automatically switch, while it is on. time: a time of day; machines: how many others keep a file in the sync folder.
notes_sync_automatic_synced = { $machines ->
        [0] On. Last synced at { $time }; no other machine has yet.
        [one] On. Last synced at { $time }, with one other machine.
       *[other] On. Last synced at { $time }, with { $machines } other machines.
    }

# An error: a sync of a folder's notes was stopped while it read the folder, by the user or as Skwir closed.
notes_sync_cancelled = stopped before the end

# What a step undoing a sync did, said once it ran. Begins in lower case.
notes_sync_carried_did = left what your command sent as it is

# A step undoing a sync: the command line the user set (git, rclone) is not run. Begins in lower case.
notes_sync_carried_will = leave what your command sent as it is

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_carry_did = ran your command in the sync folder

# The last step of a sync, in its review: the command line the user set (git, rclone) is run. Begins in lower case.
notes_sync_carry_will = run your command in the sync folder

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_clear_did = removed the notes of { $name }

# A step of a sync: a file loses its tags, its rating and its comment, removed on another machine. Begins in lower case.
notes_sync_clear_will = remove the notes of { $name }

notes_sync_command = Sync notes

# Read by agents and in F1's list of actions. notes-sync.folders and id are written as is.
notes_sync_command_description = Merge the notes of a folder listed in notes-sync.folders (by its `id`, or every one) with what the other machines say of its files in the sync folder, the latest change of each note kept: a plan setting the notes of the files here that change, then writing this machine's notes file

# An error: the command the user set to carry the sync folder (git, rclone) could not run or ended badly. reason: why, with what it wrote.
notes_sync_command_failed = The sync folder's command failed: { $reason }

# A setting's title: a command line run in the sync folder around a sync of notes.
notes_sync_command_setting = Command to run

notes_sync_command_setting_description = Run in the sync folder around a sync, for a tool that does not follow it by itself: git, rclone.

# What a setting's description says after its first sentence, in its tooltip. The guide: Skwir's documentation.
notes_sync_command_setting_more = Skwir writes this machine's file, runs the command, then reads the other machines' files; every two minutes at most while syncing automatically. The guide has lines for git and for WebDAV. Skwir keeps no password: the tool uses its own.

# Under a sync's title in its review.
notes_sync_decided = { $count ->
        [one] One file's rating or comment was changed here and on another machine: the latest change is kept.
       *[other] { $count } files' ratings or comments were changed here and on another machine: the latest changes are kept.
    }

# An error: a sync found this machine's notes file gone from the sync folder. file: its path.
notes_sync_file_gone = { $file } is not there, though this folder was synced with it: connect its server or plug in its drive. To start it anew, take the folder off the list and add it again.

# An error: the sync folder, or a machine's notes file in it, could not be read. file: its path; error: what the system said.
notes_sync_file_unread = { $file } could not be read: { $error }

# An error: this machine's notes file in the sync folder could not be written, or the sync folder made. file: its path; error: what the system said.
notes_sync_file_unwritten = { $file } could not be written: { $error }

# An error: a machine's notes file in the sync folder could not be read. file: its path; reason: what is wrong with it.
notes_sync_file_wrong = { $file }: { $reason }

# A field of a synced folder: the folder.
notes_sync_folder = Folder

# Under the Folder field.
notes_sync_folder_description = The folder whose files' notes are synced, everything below it included

# A list's title on the Tags and notes page: folders whose notes are kept the same on several machines.
notes_sync_folders = Folders synced

notes_sync_folders_description = The folders whose files' tags, ratings and comments are the same on your machines.

# What a setting's description says after its first sentence, in its tooltip.
notes_sync_folders_more = Each machine holds a copy of its own of the folder, wherever it likes: what pairs two is their name, and a file's path inside.

# An error: a machine's notes file of a later format. file: its path.
notes_sync_later = { $file } was written by a later version of Skwir: update Skwir to sync it

# A button on a question: opens the review of a sync of notes.
notes_sync_look = Look Over

notes_sync_machine_description = The name this machine's files have in the sync folder, made once.

# A field of a synced folder: the name all machines give it, wherever each keeps it.
notes_sync_name = Name on every machine

# Under the Name on every machine field.
notes_sync_name_description = Given alike on each machine; empty, the folder's own name

# An error: a sync of a folder whose name on every machine another folder of the list has too. name: that name.
notes_sync_name_shared = Several folders are named { $name }: give each its own name, in Settings › Tags and notes

# An error: the name a synced folder has on every machine is empty or holds a character some system refuses. name: that name; folder: the folder's path.
notes_sync_name_wrong = { $name } cannot name a file on every system: give { $folder } another name, in Settings › Tags and notes

# An error: a sync was asked of a folder the list does not hold. id: the id it was given.
notes_sync_no_folder = No folder { $id } is synced

# Why a file named as a folder's notes file could not be read, after its path and a colon: its first line does not say it is one.
notes_sync_no_header = it is not a notes file of Skwir's

# An error: a sync of notes was asked while the Sync folder setting is empty.
notes_sync_no_place = No sync folder is chosen: name one your other machines reach, in Settings › Tags and notes

# An error: a sync was asked while the list of folders is empty.
notes_sync_none = No folder is synced: add one in Settings › Tags and notes

# Under a sync's title in its review, when an agent or a script asked for it: the command the user set to carry the sync folder (git, rclone) runs only once the plan is accepted.
notes_sync_not_brought = Your command was not run first: what the other machines changed since it last ran comes with a later sync.

# Why a notes file could not be read, after its path and a colon.
notes_sync_not_utf8 = it is not UTF-8 text

# Two sentences of what the review says of a sync, one after the other: each is a whole sentence of its own.
notes_sync_note_two = { $first } { $second }

# A setting's title: the folder all the user's machines reach, where each keeps a notes file.
notes_sync_place = Sync folder

notes_sync_place_description = A folder all your machines reach, where each keeps the notes of its files.

# Why a folder's notes cannot be synced. folder: the sync folder's name. Begins in lower case.
notes_sync_place_gone = the sync folder { $folder } is not there: connect its server or plug in its drive, then sync again

# What a setting's description says after its first sentence, in its tooltip.
notes_sync_place_more = One a sync tool carries (Syncthing, Nextcloud, Dropbox), a server's opened in Skwir, or a git copy. Each machine writes a file of its own in it, so no two ever write the same one.

# A plugin's description in Settings.
notes_sync_plugin_description = The tags, ratings and comments of your folders kept the same on your machines, through a folder they share: one a sync tool carries, a server's, a git copy

# A plugin's name in Settings: a folder's tags, ratings and comments kept the same on several machines.
notes_sync_plugin_title = Notes on several machines

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_retag_did = tagged { $name } { $tags }, and took { $gone } off it

# A step of a sync: a file is given tags and loses others, as on another machine. tags, gone: their names, as lists. Begins in lower case.
notes_sync_retag_will = tag { $name } { $tags }, and take { $gone } off it

# An error: why the notes of a folder are not kept in a notes file. folder: its path.
notes_sync_root_encrypted = { $folder } is on an encrypted drive or in a vault: a notes file would hold its files' names and notes unencrypted

# An error: the folder whose notes are synced could not be listed. folder: its path; error: what the system said.
notes_sync_root_not_read = { $folder } could not be read: { $error }

# An error: a folder whose notes are kept in a notes file is one the Exclusions page keeps private. folder: its path.
notes_sync_root_private = { $folder } is private: nothing in it is read

# A heading on the Tags and notes page of Settings: keeping notes the same on several machines.
notes_sync_section = On several machines

# A step of a sync found done already.
notes_sync_set_already = { $name } already had the notes synced

# What a step of a sync did, said once its plan ran (the past of notes_sync_set_will). Begins in lower case.
notes_sync_set_did = set the notes of { $name }: { $notes }

# A step of a sync: a file is given the notes the merge made: two or three of its tags, rating and comment change. notes: its tags, its rating in stars and its comment, as they will be. Begins in lower case.
notes_sync_set_will = set the notes of { $name }: { $notes }

# What a step did, said once its plan ran. Begins in lower case.
notes_sync_settle_did = shared the notes of { $folder } with your other machines

# The last step of a sync's plan, in its review: this machine's notes file in the sync folder is written. Begins in lower case. folder: the synced folder's name.
notes_sync_settle_will = share the notes of { $folder } with your other machines

# A button on each synced folder: merges its notes with the other machines' now.
notes_sync_sync_now = Sync Now

# A setting's title: what the user chose for tags is synced with the notes. Categories: those holding one tag at a time.
notes_sync_tags = Colors, pins and categories too

notes_sync_tags_description = Your tags have the same colors, pins and one-at-a-time categories on every machine.

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_tags_did = gave your tags the colors, pins and categories they have on your other machines

# What a setting's description says after its first sentence, in its tooltip. A tag dictionary: a file saying what tags are called in another language.
notes_sync_tags_more = They go in the sync folder with the notes, the latest change of each kept. A tag dictionary you put in the sync folder and add on one machine is used on all of them.

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_tags_tell_did = shared your tags' colors, pins and categories with your other machines

# A step of a sync, in its review: nothing changes here. Begins in lower case. Categories: those holding one tag at a time.
notes_sync_tags_tell_will = share your tags' colors, pins and categories with your other machines

# A step of a sync, in its review: settings of tags change here. Begins in lower case. Categories: those holding one tag at a time.
notes_sync_tags_will = give your tags the colors, pins and categories they have on your other machines

# A task in Activity: a folder's notes merged with the other machines'. folder: its name.
notes_sync_task = Sync the notes of { $folder }

# A task in Activity: several folders' notes merged with the other machines'.
notes_sync_task_many = Sync the notes of { $count } folders

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_tell_did = removed the notes { $name } has no more from your other machines

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_tell_tags_did = took { $tags } off { $name } on your other machines too

# A step of a sync, in its review: tags are gone from a file here, removed outside Skwir: they would be removed on the other machines too. Begins in lower case. tags: their names, as a list; name: the file's.
notes_sync_tell_tags_will = take { $tags } off { $name } on your other machines too

# A step of a sync, in its review: a file's rating, comment or tags are gone here, removed outside Skwir: they would be removed on the other machines too. Begins in lower case. name: the file's name.
notes_sync_tell_will = remove the notes { $name } has no more from your other machines

# A plan's title: a folder's notes merged with the other machines'. Begins in lower case. folder: its name.
notes_sync_title = sync the notes of { $folder }

# A plan's title: several folders' notes merged with the other machines'. Begins in lower case.
notes_sync_title_many = sync the notes of { $count } folders

# Under a sync's title in its review.
notes_sync_unnamed = { $count ->
        [one] One name is not UTF-8 text: a notes file cannot hold its notes.
       *[other] { $count } names are not UTF-8 text: a notes file cannot hold their notes.
    }

# Under a sync's title in its review: files left out of it, here and in the notes file.
notes_sync_unread = { $count ->
        [one] One file's notes could not be read: they are left as they are.
       *[other] { $count } files' notes could not be read: they are left as they are.
    }

# What a step undoing a sync did, said once it ran. Begins in lower case.
notes_sync_unsettle_did = kept the notes of { $folder } as they were here

# A step undoing a sync: what the other machines said is not given to this machine's files again by itself. Begins in lower case. folder: the synced folder's name.
notes_sync_unsettle_will = keep the notes of { $folder } as they were here

# What a step of a sync did, said once its plan ran. Begins in lower case.
notes_sync_untag_did = took { $tags } off { $name }

# A step of a sync: a file loses tags, removed on another machine. tags: their names, as a list. Begins in lower case.
notes_sync_untag_will = take { $tags } off { $name }

# What a step undoing a sync did, said once it ran. Begins in lower case.
notes_sync_untags_did = gave your tags back the colors, pins and categories they had here

# A step undoing a sync. Begins in lower case.
notes_sync_untags_will = give your tags back the colors, pins and categories they had here

# What a step undoing a sync did, said once it ran. Begins in lower case.
notes_sync_untell_did = gave { $name } its notes back on your other machines

# A step undoing a sync that removed a file's notes on the other machines. Begins in lower case. name: the file's name.
notes_sync_untell_will = give { $name } its notes back on your other machines

# A warning under the Sync automatically switch: notes gone from files, or of an older copy put back, which wait for the user to say which stand. Sync Now: the button on each folder.
notes_sync_waits = { $count ->
        [one] One file had its notes lost or replaced outside Skwir: press Sync Now to look it over.
       *[other] { $count } files had their notes lost or replaced outside Skwir: press Sync Now to look them over.
    }

# A warning under the Sync automatically switch. folder: a synced folder's name. Sync Now: the button on each folder.
notes_sync_waits_first = { $folder } waits for its first sync: press Sync Now to look it over.

# Why a notes file could not be read, after its path and a colon. line: its number, from 1.
notes_sync_wrong_line = line { $line } is not a file's notes
