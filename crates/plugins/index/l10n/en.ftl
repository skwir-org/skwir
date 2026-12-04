# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# A setting's title on the Index page: whether Skwir reads the files of the indexed folders by itself, so searches by content answer at once.
index_background = Index in the background

# A choice: read files while Skwir is open, on battery too, still pausing while the user works.
index_background_always = Always while open

# What the setting indexing in the background says.
index_background_description = Reads the indexed folders while you leave Skwir alone, so a search by content answers from the index.

# What a setting's description says after its first sentence, in its tooltip.
index_background_description_more = Off, files are read only when a search asks, or when you ask to index now.

# A choice: read files only while the user leaves the window alone, the machine is not busy and not on battery.
index_background_idle = While idle

index_background_off = Off

index_build = Index Now

index_build_description = Read the indexed folders now, or the one named, whatever the background setting says; in the background, ending when done

# Said to an agent or a script that asked to index one folder now. folder: the folder as it was given.
index_build_not_indexed = { $folder } is not among the folders indexed

# Under a folder's name in the list of folders indexed, before it is compared again this session: when the index was made; read: files read; unread: files not read.
index_folder_as_of = { $folder } · as of { $when }: { $read ->
        [one] { $read } file read
       *[other] { $read } files read
    }, { $unread } not

# Under a folder's name in the list of folders indexed: when its files were last all compared with the index; read: files read; unread: files not read (too large, or a read that failed).
index_folder_checked = { $folder } · checked { $when }: { $read ->
        [one] { $read } file read
       *[other] { $read } files read
    }, { $unread } not

# Under a folder's name in the list of folders indexed, when the folder itself is kept from the index (the Exclusions page, or a file such as .noindex in it): none of its files is read.
index_folder_excluded = { $folder } · not indexed: kept from the index by an exclusion, or a marker in it

# Under a folder's name in the list of folders indexed, when the index of contents reached its room (a setting on the same page) and reads no more files; read: files read; unread: files not read.
index_folder_full = { $folder } · stopped learning, the index is full: { $read ->
        [one] { $read } file read
       *[other] { $read } files read
    }, { $unread } not

# Under a folder's name in the list of folders indexed, when the folder cannot be listed (gone, or a drive not plugged in).
index_folder_gone = { $folder } · not found

# Under a folder's name in the list of folders indexed, when the folder itself is private (Settings, Privacy): none of its files is read.
index_folder_private = { $folder } · not indexed: it is private

# Under a folder's name in the list of folders indexed, while its files are read. read: how many were read.
index_folder_reading = { $folder } · being read, { $read ->
        [one] { $read } file so far
       *[other] { $read } files so far
    }

# Under a folder's name in the list of folders indexed, when the folder is on a network mount: its files are never read unasked.
index_folder_remote = { $folder } · not indexed: on a server, whose files are read only when asked

# Under a folder's name in the list of folders indexed, before its files were ever read.
index_folder_unread = { $folder } · not read yet

# Under a folder's name in the list of folders indexed, while its files are not read for a while. why: what it waits for (you use the window).
index_folder_waits = { $folder } · waits: { $why }

# A setting's title on the Index page: the folders whose files are read for searches by content.
index_folders = Folders indexed

index_folders_add = Add Folder…

index_folders_add_command = Index a Folder

index_folders_add_command_description = Add a folder to those read for searches by content

# Said when the home folder itself is added to the folders indexed for searches by content.
index_folders_add_home = Your home folder itself is not indexed: add the folders in it whose files you search by what they hold

# Said when a folder whose name holds bytes that are no text is added to the folders indexed. folder: its path, the bytes that are no text replaced.
index_folders_add_not_text = { $folder } cannot be indexed: the settings cannot keep its name, which is not text

# Said when a folder inside one of the folders indexed is added to them. folder: the folder added; root: the folder indexed that holds it.
index_folders_add_within = { $folder } is indexed already, with { $root }

index_folders_description_first = Their files are read once, for searches by what they hold.

# What a setting's description says after its first sentence, in its tooltip.
index_folders_description_more = What the exclusions keep from the index is left out.

index_folders_list = Folders Indexed

index_folders_list_description = The folders indexed, as the Index page lists them: each one's state, and what indexing in the background does

index_folders_name = Folder

# Under the list of folders indexed, while indexing in the background is off. Index Now is a command's name.
index_folders_note_off = Indexing in the background is off: files are read when a search asks, or with Index Now in the palette.

# Under the list of folders indexed, while indexing in the background is on.
index_folders_note_on = Read in the background while you leave Skwir alone. A search by content in these folders answers from the index.

index_folders_remove = Stop Indexing a Folder

index_folders_remove_description = Take a folder out of those read for searches by content, and let go of what was read of it

index_folders_state = State

index_forget = Forget the Index

index_forget_description = Let go of what was read of the indexed folders, or of the one named: read again at the next run

# A setting's title: files larger than this many megabytes are not read for the index.
index_max_mb = Largest file read

index_max_mb_description_first = In megabytes.

# What a setting's description says after its first sentence, in its tooltip.
index_max_mb_description_more = A larger file is not read for the index; a search reads it when it looks.

index_pause = Pause Indexing

index_pause_description = Read no more files for the index in the background until resumed

index_plugin_description = Searches by content find words in PDFs and in any text file; what files read as text, kept for searches

index_plugin_title = Index

index_resume = Resume Indexing

index_resume_description = Read files for the index in the background again, as its setting says

# A setting's title: how many megabytes the text read of documents may take in the cache.
index_room_mb = Room for what is read

index_room_mb_description_first = In megabytes, in the cache.

# What a setting's description says after its first sentence, in its tooltip.
index_room_mb_description_more = Past it, the oldest text read is let go of, and read again when needed.

# Describes a setting kept as data, for agents and scripts. { $shape } says what it holds.
index_roots_data = The folders indexed: { $shape }

index_status = Index Status

index_status_description = Each folder indexed: whether its index is checked or as of when, the files read and not read, the folders left out, and whether it is being read

# Why a folder's files are not read now, after "waits:".
index_waits_battery = on battery

# Why a folder's files are not read now, after "waits:".
index_waits_busy = the computer is busy

# Why a folder's files are not read now, after "waits:".
index_waits_input = you are using the window

# Why a folder's files are not read now, after "waits:".
index_waits_memory = memory is short

# Why a folder's files are not read without a window, after "waits:": the desktop gives no idle hint.
index_waits_no_idle = the desktop does not say when you are away

# Why a folder's files are not read now, after "waits:".
index_waits_off = indexing was turned off

# Why a folder's files are not read now, after "waits:": the user chose Pause Indexing, until Resume Indexing.
index_waits_user = you paused indexing

# A setting's title on the Index page: whether the indexed folders are read when no window of Skwir is open.
index_while_closed = Also while Skwir is closed

# What the switch indexing while Skwir is closed says.
index_while_closed_description = Reads the indexed folders a few minutes after you log in, then every hour, while your session is idle.

# What a setting's description says after its first sentence, in its tooltip.
index_while_closed_description_more = It adds an entry to your system's service manager, taken away when turned off. Where the desktop does not say when you are away, nothing is read.

# error: what the system's service manager said.
index_while_closed_failed = Indexing while Skwir is closed could not be turned on: { $error }
