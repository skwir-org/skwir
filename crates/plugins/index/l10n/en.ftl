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

index_forget = Forget the Index

index_forget_description = Let go of what was read of the indexed folders, or of the one named: read again at the next run

# A setting's title: files larger than this many megabytes are not read for the index.
index_max_mb = Largest file read

index_max_mb_description = In megabytes. A larger file is not read for the index; a search reads it when it looks.

index_pause = Pause Indexing

index_pause_description = Read no more files for the index in the background until resumed

index_plugin_description = Searches by content find words in PDFs and in any text file; what files read as text, kept for searches

index_plugin_title = Index

index_resume = Resume Indexing

index_resume_description = Read files for the index in the background again, as its setting says

# A setting's title: how many megabytes the text read of documents may take in the cache.
index_room_mb = Room for what is read

index_room_mb_description = In megabytes, in the cache. Past it, the oldest text read is let go of, and read again when needed.

# Describes a setting kept as data, for agents and scripts. { $shape } says what it holds.
index_roots_data = The folders indexed: { $shape }

index_status = Index Status

index_status_description = Each folder indexed: whether its index is checked or as of when, the files read and not read, the folders left out, and whether it is being read
