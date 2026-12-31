# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# An entry of a Mac's or Windows' access list in Properties. group: a group's name; how: allow or deny, what the entry does; rights: what it allows or denies.
access_ace_group = group { $group }: { $how ->
        [deny] denied { $rights }
       *[allow] { $rights }
    }

# An entry of a Mac's or Windows' access list in Properties. user: a user's name; how: allow or deny, what the entry does; rights: what it allows or denies (on a Mac as the system writes them, read,write).
access_ace_user = user { $user }: { $how ->
        [deny] denied { $rights }
       *[allow] { $rights }
    }

# A row of Properties: who else may read or change the file, beyond its mode (a POSIX access control list).
access_acl = Access list

# A row of a folder's Properties: the access list each item made in it is given.
access_acl_default = Default for new items

# An entry of a file's access list in Properties. group: a group's name or number; permissions: rwx notation, as written.
access_acl_group = group { $group }: { $permissions }

# The last entry of a file's access list: what no user or group it names may exceed. permissions: rwx notation, as written.
access_acl_mask = at most { $permissions }

# An entry of a folder's default access list: what everyone else may do with an item made in it. permissions: rwx notation, as written.
access_acl_others = others: { $permissions }

# An entry of a folder's default access list: what the owner of an item made in it may do. permissions: rwx notation, as written.
access_acl_owner = owner: { $permissions }

# An entry of a folder's default access list: what the group of an item made in it may do. permissions: rwx notation, as written.
access_acl_owning_group = group: { $permissions }

# An entry of a file's access list in Properties. user: a user's name or number; permissions: rwx notation (r read, w write, x run), as written.
access_acl_user = user { $user }: { $permissions }

# A row of a program's Properties: the privileges it is given when it runs (file capabilities, as setcap sets them).
access_capabilities = Capabilities

# What an entry of Windows' access list allows or denies, as Explorer's Security tab says it.
access_rights_full = full control

# What an entry of Windows' access list allows or denies: read, run, write and delete, as Explorer says it.
access_rights_modify = modify

# What an entry of Windows' access list allows or denies: read, as Explorer says it.
access_rights_read = read

# What an entry of Windows' access list allows or denies: read and run (Explorer's Read & execute).
access_rights_read_run = read and run

# What an entry of Windows' access list allows or denies, when it is none of Explorer's basic rights (Explorer's Special permissions).
access_rights_special = special rights

# What an entry of Windows' access list allows or denies: write, as Explorer says it.
access_rights_write = write

# Why a default application was not chosen on a Mac: the system (Launch Services) refused it, or knows no such type. app: the application's name.
apps_default_refused = the system did not make { $app } the default

# Why a default application may not be chosen on a Mac: the system (Launch Services) did not answer in time. app: the application's name.
apps_default_unanswered = the system did not say whether { $app } is the default

# An application Skwir started to open files ended badly, at once (it could not read what it was given) or later. app: the application's name, as it names itself; why: how it ended (it ended with status 1, it crashed).
apps_ended = { $app } failed: { $why }

# An application could not be started. app: its name, as it names itself; error: why.
apps_launch_failed = launch { $app }: { $error }

# Why a default application was not chosen: the desktop's list of them (mimeapps.list) is a link to a file that cannot be written, as a configuration managed elsewhere (Nix's Home Manager) makes it.
apps_list_read_only = the list of default applications is read-only; change it where it is managed

# An application's desktop entry gives no program to start. app: the application's name, as it names itself.
apps_no_command = { $app } has no command to run

# Why a default application cannot be chosen: the user has no configuration folder to write the choice in.
apps_no_config_dir = no configuration directory

# Why Windows' Open with dialog was not shown (Always use for, Properties' Change…): one is open already, waiting for the user's choice.
apps_windows_dialog_open = Windows' Open with dialog is already open, waiting for a choice

# Why files did not open with the application chosen, on Windows: listed when the menu or the chooser was shown, it is no longer among the applications Windows names for these files nor for those it was listed for (removed meanwhile), and it is no program Skwir can start itself (a Store application). app: the application's name.
apps_windows_gone = { $app } could not be started: Windows no longer lists it

# Why a file could not be opened, an application asked to open one, or Windows' Open with dialog shown: the system's shell (COM) did not start.
apps_windows_no_shell = Windows' shell did not answer

# Why a file inside an archive cannot be read: the archive was rewritten since it was shown.
archive_changed = Archive changed since it was listed; select it again

# Why an archive cannot be read: it was moved or deleted.
archive_gone = The archive is gone

# Why an archive could not be made: what reads the files for the helper stopped.
archive_handing_failed = handing the files over failed

# Why an archive's file could not be read: the program that reads archives stopped.
archive_helper_exited = archive helper exited unexpectedly

# Why an archive could not be extracted or made, its helper saying nothing. status: how it ended, as the system says it (exit status: 2).
archive_helper_failed = the archive helper failed ({ $status })

# Why an archive could not be extracted or made, before the system's reason.
archive_helper_not_started = the archive helper could not start

# Why an archive's file could not be read: the program that reads archives took too long.
archive_helper_timed_out = archive helper timed out

# Said where an archive cannot be opened. program: the helper's name (skwir-archive-worker).
archive_install = Install { $program } to open archives

# Why a file inside an archive cannot be shown: the archive no longer lists it.
archive_member_missing = Missing archive member

# Why a file inside an archive cannot be taken out: the place asked has no folder.
archive_member_nowhere = Nowhere to write the member

# Why a file inside an archive is not previewed: it is larger than the preview reads. size: that bound (16 MB).
archive_member_too_large = Member preview exceeds { $size } limit

# Why an archive cannot be made: the place asked has no folder.
archive_nowhere = Nowhere to write the archive

# Why an archive could not be made: a file to put in it was written to while it was read. name: its name in the archive.
archive_part_changed = { $name } changed as it was read

# Why an archive could not be made: a file to put in it could not be read. name: its name in the archive.
archive_part_unread = { $name } could not be read

# Why an archive of another format (7z, tar) cannot be made with a password here.
archive_password_zip_only = Only a ZIP archive can have a password

# macOS: a file taken out of a downloaded archive could not be marked as downloaded too. name: the file's name.
archive_quarantine_unheld = { $name } could not be held in quarantine

# macOS: what a downloaded archive is marked with (where it came from) could not be read, so its files are not marked alike.
archive_quarantine_unread = the archive's quarantine could not be read

# Said when files dragged out of Ark (KDE's archive manager) were dropped in a folder and Ark, asked to extract them there, did not answer or refused. folder: where they were dropped; error: why, in English.
ark_not_asked = Ark could not extract into { $folder }: { $error }

# Said when files dragged out of Ark (KDE's archive manager) are dropped where the session bus it answers on does not exist.
ark_not_yet = Extracting what is dragged out of Ark is not available on { $system } yet

# ssh is the program that connects to servers (a name).
askpass_unsupported = asking for a password through ssh is not available on this system yet

# Why a book was not converted: what calibre wrote is empty.
convert_calibre_empty = calibre made an empty copy

# Why a book was not converted: calibre, which converts it, wrote nothing. A book protected by its seller cannot be converted.
convert_calibre_none = calibre made no copy (the book may be protected)

# The copy the helper program converted cannot be read.
convert_copy_unread = the helper's copy could not be read

# The helper program that converts files left an empty copy.
convert_empty_copy = the helper wrote an empty copy

# The helper program that converts files failed. status: how it ended, as the system says; said: the first line it wrote of why.
convert_failed = No copy could be made in that format ({ $status }): { $said }

# The helper program that converts files to other formats is missing. program: its name.
convert_install = Install { $program } to convert files

# Why a sound or a film was not converted: reading it failed before its end (its drive was pulled out, its server stopped answering). said: why, as ffmpeg says it, in English.
convert_media_cut_short = ffmpeg could not read all of it: { $said }

# Why a sound or a film was not converted: what ffmpeg wrote is empty.
convert_media_empty = ffmpeg made an empty copy

# Why a sound or a film was not converted: ffmpeg, which converts it, failed. status: how it ended, as the system says; said: the first line it wrote of why.
convert_media_failed = ffmpeg could not make the copy ({ $status }): { $said }

# Why a sound or a film was not converted: ffmpeg, which converts it, wrote nothing.
convert_media_none = ffmpeg made no copy

# Why a sound or a film was not converted: ffmpeg's tool that reads what it holds did not.
convert_media_unread = ffmpeg could not read it

# The helper program that converts files left no copy.
convert_no_copy = the helper wrote no copy

# Why a paged document (a PDF, a DjVu) was not converted: the program that draws its pages drew none.
convert_no_pages = No page was drawn

# Why a film was not converted to a sound format: it has no sound track.
convert_no_sound = It has no sound

# Why a document was not converted: what LibreOffice wrote is empty.
convert_office_empty = LibreOffice made an empty copy

# Why a document was not converted: LibreOffice, which converts it, wrote nothing.
convert_office_none = LibreOffice made no copy (the file may be protected by a password, or damaged)

convert_pages_empty = The copy made is empty

# Why a paged document (a PDF, a DjVu) was not converted: the program that draws its pages wrote nothing.
convert_pages_none = No copy was made

# Why a document was not converted: what Pandoc wrote is empty.
convert_pandoc_empty = Pandoc made an empty copy

# Why a document was not converted: Pandoc, which converts it, wrote nothing.
convert_pandoc_none = Pandoc made no copy

# The helper program that converts files ended without its answer.
convert_silent = the convert helper said nothing

# Why a picture was not converted to a format the system writes (HEIC on a Mac): it wrote nothing.
convert_system_none = The system made no copy

# The system's own picture writer (Windows' WIC) is not used here yet: a format's name, then the system's (Windows).
convert_system_not_yet = Writing { $format } through the system is not available on { $system } yet

# path: the file Skwir writes the helper's job to, in a folder of its own.
convert_unwritten = { $path } could not be written

# The badge on Skwir's tile in the Dock: how far the operations under way are, in percent (42%).
desktop_dock_percent = { $percent }%

# A button of the desktop's notice that an operation ended: it shows Skwir's window.
desktop_notice_show = Show

# A button of the notice that shows while Skwir works without a window: it stops every operation.
desktop_notice_stop = Stop all

# A button of the notice, or an entry of the tray's menu, that shows while Skwir works without a window: it opens a window.
desktop_open = Open Skwir

# Where the desktop's fonts were read: the desktop portal (xdg-desktop-portal), placed where a desktop's or a toolkit's name goes (sizes read from the portal).
desktop_style_portal = the portal

# An entry of the menu of Skwir's icon in the tray, in place of Pause all: every paused operation goes on.
desktop_tray_go_on = Go on

# An entry of the menu of Skwir's icon in the tray, while it works without a window: it opens a window.
desktop_tray_open = Open Skwir

# An entry of the menu of Skwir's icon in the tray: it pauses every operation under way.
desktop_tray_pause = Pause all

# An entry of the menu of Skwir's icon in the tray: it stops every operation, and Skwir ends.
desktop_tray_stop = Stop all and quit

# said: what the diagram helper wrote of why (often the diagram's mistake), as it wrote it.
diagram_failed = The diagram cannot be drawn: { $said }

# What to do to see a document's Mermaid diagrams drawn. program: what to install, the package holding the diagram helper (skwir-documents), or the helper's own name (skwir-mermaid-worker) where no package does.
diagram_install = Install { $program } to draw diagrams

# What to do to see a document's Mermaid diagrams drawn, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the diagram helper (withMermaid), a name kept as written.
diagram_install_nix = Turn on { $flag } in Skwir's Nix package to draw diagrams

# Why a Mermaid diagram in a document is shown as its text: it is longer than is drawn.
diagram_too_long = The diagram is too long to draw

# Why a page of a document is not shown: the file was rewritten since it was opened.
document_changed = document changed; reopen the preview

# What could not be made when pages were joined into a PDF, before the system's reason: a temporary folder beside the result.
document_compose_folder = a folder to compose the document in

# What could not be done when pages were joined into a PDF, before the system's reason: putting the result in its place.
document_compose_keep = keep the composed document

# Why a passage of a document was not looked for in its pages: the passage is too long.
document_locate_too_long = text to locate exceeds limit

# Why a page of a document is not shown: the program that reads it was started again and did not open it.
document_reopen = the document worker was started again but did not open the document

# Why a search in a PDF's text was not run: what was typed is too long.
document_search_too_long = search query exceeds limit

# Why a page of a PDF or another document is not shown: the program that reads it stopped.
document_worker_exited = document worker exited unexpectedly

# Why a PDF or another document could not be opened: the program that reads it stopped before it was ready.
document_worker_stopped = document worker stopped during startup

# Why a page of a PDF or another document is not shown: the program that reads it took too long.
document_worker_timed_out = document worker timed out

# An error in a command line someone typed (a custom action's): a backslash outside quotes before a letter, a digit or nothing, as in a Windows path. \\ is two backslashes, as written: keep it.
exec_backslash = a backslash outside quotes keeps the character after it as it is: put a path with backslashes in quotes, or write each backslash as \\

# An error in a command line someone typed (a custom action's): %F or %U inside a longer word. code: the field code, as written.
exec_code_alone = `{ $code }` stands for several files, so it is an argument of its own

# An error in a command line someone typed (a custom action's). code: a field code that names files, as written.
exec_code_in_quotes = `{ $code }` is not replaced inside quotes: take it out of them

# An error in a command line someone typed (a custom action's): nothing was written.
exec_empty = the line is empty: it starts with the program to run

# An error in a command line someone typed (a custom action's): a % alone, outside quotes. %% is how it is written: keep it.
exec_lone_percent = a percent sign is written %%

# An error in a command line someone typed (a custom action's). %f, %u, %F and %U are field codes: keep them as written.
exec_one_code = a line names its files once, with one of %f, %u, %F or %U

# An error in a command line someone typed (a custom action's).
exec_open_quote = a quote is opened and never closed

# An error in a command line someone typed (a custom action's): its first word is a field code or empty, not a program.
exec_program_first = the line starts with the program to run

# An error in a command line someone typed (a custom action's). character: the character, as written; sh -c "…" sh %F is a command line to keep as written.
exec_shell_character = `{ $character }` means something to a shell, and no shell reads this line: quote it, or run the line as sh -c "…" sh %F

# An error in a command line someone typed (a custom action's). code: what was written; %f, %u, %F, %U and %% are field codes: keep them as written.
exec_unknown_code = `{ $code }` is no field code here: %f, %u, %F and %U name the files, and %% is a percent sign

# A label in Properties: a photo's aperture (f/2.8).
exif_aperture = Aperture

# A photo's aperture, as cameras write it (f/2.8).
exif_aperture_value = f/{ $f }

# A label in Properties: who took a photo, as written in it.
exif_artist = Artist

# A label in Properties: the camera a photo was taken with.
exif_camera = Camera

# A label in Properties: a photo's copyright notice, as written in it.
exif_copyright = Copyright

# A label in Properties: a photo's exposure time (1/250 s).
exif_exposure = Exposure

# A photo's exposure time under a second, as cameras write it (1/250 s).
exif_exposure_fraction = 1/{ $denominator } s

# A photo's exposure time of a second or more (2.5 s).
exif_exposure_seconds = { $seconds } s

# A label in Properties: whether the flash fired, as the camera wrote.
exif_flash = Flash

# A label in Properties: the focal length a photo was taken at (35 mm).
exif_focal_length = Focal length

# A photo's focal length in millimetres (35 mm, 4.3 mm).
exif_focal_length_value = { $mm } mm

# A label in Properties: a photo's sensitivity, as cameras name it.
exif_iso = ISO

# Where a photo was taken, its latitude then its longitude in degrees, five digits after the decimal sign (48.85661, 2.35222): a language writing a decimal comma parts them otherwise.
exif_latitude_longitude = { $latitude }, { $longitude }

# A label in Properties: the lens a photo was taken with.
exif_lens = Lens

# A label in Properties: how a photo is turned, as the camera wrote.
exif_orientation = Orientation

# A label in Properties: where a photo was taken, as latitude and longitude.
exif_position = Position

# A label in Properties: the program that last wrote a photo.
exif_software = Software

# A label in Properties: when a photo was taken, as its camera wrote.
exif_taken = Taken

# Why skwir, started to show files for other programs or to answer their dialogs, ends at once on a system where neither is written yet. system: its name (macOS, Windows).
file_manager_not_yet = Answering other programs is not available on { $system } yet

# Why a file of the desktop's (its bookmarks, its default applications) was not changed: its path names no folder. path: the file's path.
file_no_folder = { $path } has no folder

# Why the files' Git state is not shown: the repository has no work tree (a bare repository, in Git's words).
git_bare = A bare repository has no files checked out

# said: what the Git helper wrote of why, as it wrote it.
git_history_failed = The history cannot be read: { $said }

# program: the Git helper's name (skwir-git-worker).
git_install_history = Install { $program } to show a history of commits

# program: the Git helper's name (skwir-git-worker). The files' Git state: whether each is changed, new, ignored.
git_install_status = Install { $program } to show the files' Git state

# Why a commit's changes are not shown: what was asked is no commit's id. id: what was asked, as written.
git_not_commit = Not a commit: { $id }

# Why a commit's changes are not shown: the Git helper wrote no file of them.
git_patch_not_written = The patch was not written

# said: what the Git helper wrote of why, as it wrote it.
git_status_failed = The files' Git state cannot be read: { $said }

# Said of the tree-sitter CLI's configuration file on the Reading page: it is not JSON. error: what the JSON reader said, in English.
grammars_config_invalid = its configuration is not valid JSON ({ $error }), so none of the parser directories it names is read

# Said of the tree-sitter CLI's configuration file on the Reading page: it could not be read.
grammars_config_unreadable = its configuration cannot be read, so none of the parser directories it names is read

# Why a grammar of Emacs's is not offered: Emacs colors code otherwise. Emacs is an editor's name.
grammars_emacs_no_colors = Emacs keeps no colors with its grammars: put the grammar's repository in Skwir's grammars folder (it need not be built)

# Why a grammar is not offered: its library, a path, is not in the folder it was found in, which is all its helper may read.
grammars_library_outside = its library { $library } lies outside its folder

# Why a grammar made of one program's library and another's queries is not offered. source: whose library it is; why: what the tree-sitter helper said, as it wrote it.
grammars_library_refused = { $source ->
        [skwir] a library in Skwir's folder
        [tree-sitter] the tree-sitter CLI's library
        [zed] Zed's library
        [helix] Helix's library
        [neovim] Neovim's library
        [emacs] Emacs's library
       *[system] the system's library
    } cannot be used ({ $why })

# Why a grammar is not offered: nothing says how its language is colored (a highlights query, a file of tree-sitter's).
grammars_no_highlights = no highlights query found for its language: put the grammar's repository in Skwir's grammars folder (it need not be built)

# Why a grammar is not offered: nothing says how its language is colored (a highlights query, a file of tree-sitter's).
grammars_no_highlights_repository = no highlights query in its repository, nor in the system's

# Why a grammar is not offered: its repository holds no compiled library. `tree-sitter build` is a command, as written.
grammars_no_library = no library: build the grammar (`tree-sitter build`)

# Said of a folder on the Reading page: the tree-sitter CLI's configuration names it, and it does not exist.
grammars_parser_dir_missing = its configuration names this parser directory, which does not exist

# Why a grammar is not offered: an editor's queries color only its own grammars. editor: which editor's (Zed, Helix, Neovim, Emacs are their names).
grammars_queries_not_lent = no queries installed with it, and { $editor ->
        [zed] Zed's
        [helix] Helix's
        [emacs] Emacs's
       *[neovim] Neovim's
    } are not lent to another's library: put the grammar's repository in Skwir's grammars folder (it need not be built)

# Why a grammar made of one program's library and a repository's queries is not offered. source: whose library it is; why: what the tree-sitter helper said, as it wrote it.
grammars_repository_queries_refused = its repository's queries do not fit { $source ->
        [skwir] a library in Skwir's folder
        [tree-sitter] the tree-sitter CLI's library
        [zed] Zed's library
        [helix] Helix's library
        [neovim] Neovim's library
        [emacs] Emacs's library
       *[system] the system's library
    } ({ $why }): check the repository out at the revision its library was built from

# Where tree-sitter grammars were found, as the Reading page names it. Zed, Helix, Neovim and Emacs are editors' names.
grammars_source_label = { $source ->
        [skwir] Skwir
        [tree-sitter] the tree-sitter CLI
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] the system
    }

# Where tree-sitter grammars were found, at the head of a choice on the Reading page. Zed, Helix, Neovim and Emacs are editors' names.
grammars_source_short = { $source ->
        [skwir] Skwir's folder
        [tree-sitter] tree-sitter CLI
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] System
    }

# Why a grammar made of one program's library and the system's queries is not offered. source: whose library it is; why: what the tree-sitter helper said, as it wrote it.
grammars_system_queries_refused = the system's queries do not fit { $source ->
        [skwir] a library in Skwir's folder
        [tree-sitter] the tree-sitter CLI's library
        [zed] Zed's library
        [helix] Helix's library
        [neovim] Neovim's library
        [emacs] Emacs's library
       *[system] the system's library
    } ({ $why }): put the grammar's repository, at the revision its library was built from, in Skwir's grammars folder

# Said of a grammar's repository on the Reading page: the tree-sitter CLI does not look this deep. folder: the folder it reads, a path; inner: the folder between, a path; parser-directories is its setting's name.
grammars_too_deep_cli = one folder too deep: it reads only the folders directly in { $folder }; add { $inner } to its parser-directories, or link the repository into Skwir's grammars folder

# Said of a grammar's repository on the Reading page: it is in a folder inside Skwir's grammars folder. folder: Skwir's grammars folder, a path.
grammars_too_deep_skwir = one folder too deep: Skwir reads only the folders directly in it ({ $folder }); move or link the repository there

# A choice of which grammars color code: bat's (bat is a program's name, written in lower case), unless only a tree-sitter grammar knows the language.
highlight_bat_first = bat first

# Why a block of code in a document is not colored by its tree-sitter grammar. size: the longest colored.
highlight_block_too_long = a block longer than { $size }

# A choice of the code theme settings: the colors of the palette chosen, else Skwir's own.
highlight_default = Default

# A choice of the code theme settings: the theme chosen, which bat's themes folder no longer has. theme: its name.
highlight_not_found = { $theme } (not found)

# A choice of which grammars color code: the tree-sitter grammars found, unless only bat's know the language.
highlight_tree_sitter_first = Tree-sitter first

# Why a download failed: the server redirected it too many times, nowhere, or from a secure address to one that is not.
http_bad_redirect = the server sent the request elsewhere, where it is not followed

# Why a request failed: the connection was lost before the server's whole answer came.
http_broke_off = the connection to the server broke off

# Why a download ended: it was cancelled.
http_cancelled = the download was stopped

# Why a request failed: no network, or none that leads to the server.
http_no_route = the network does not reach the server

# Why a request was not made: what it was to be sent to is no web address.
http_not_address = not an address

# Why a request failed: the server's certificate, or its encryption, was not accepted.
http_not_secure = no secure connection to the server could be made

# Why a request failed: the proxy the user set (an https:// address) is one Skwir cannot use.
http_proxy_unspoken = the proxy set is reached through TLS, which Skwir does not support

# Why a request failed: nothing listens at the server's address.
http_refused = the server refused the connection

# Why a download failed: nothing came from the server for a while.
http_stalled = the server stopped sending

# Why a download failed: the server's answer is not the file. status: its HTTP status, a number (404: not found).
http_status = the server answered { $status }

# Why a request was not made: what makes them broke down.
http_stopped = the requests stopped

# Why a request failed: the server it was sent to was waited for long enough.
http_timed_out = the server did not answer in time

# Why a request failed: what the server sent is larger than what is read of it.
http_too_large = the server's answer is larger than expected

# Why a request failed: no connection to it could be made (its name not found, for one).
http_unreachable = the server could not be reached

# A preview's notice: only the beginning of a long document is shown; Source is the button that shows the file's own text.
inspection_blocks_notice = { $count ->
        [1] Only the first block is shown · Source shows the rest
       *[other] Only the first { $count } blocks are shown · Source shows the rest
    }

# A count alone, as the value of a row in a preview's Properties (Pages: 1,234).
inspection_count = { $count }

# Why a compressed drawing (.svgz) is not shown: unpacked, it is larger than the preview reads.
inspection_drawing_inflated = The drawing is too large to read

# Why an SVG drawing is not previewed: it is larger than the preview reads. size: that bound (16 MB).
inspection_drawing_too_large = The drawing exceeds the { $size } preview limit

# Why a picture a document names is not shown. size: the largest read (16 MB).
inspection_embedded_image_limit = An embedded image exceeds the { $size } preview limit

# A column's header in the hexadecimal view: where each row of bytes is in the file.
inspection_hex_offset = Offset

# Why a picture inside a document is not shown. size: the largest read (16 MB).
inspection_image_too_large = Embedded image exceeds { $size }

# A text preview's title: how many lines the file has.
inspection_lines = { $count ->
        [one] { $count } line
       *[other] { $count } lines
    }

# Why a pipe, a socket or a device is not previewed.
inspection_not_regular = preview needs a regular file

# A preview's notice: the text had no mark of its encoding and was read in this one. encoding: its name (Windows-1252, UTF-16LE).
inspection_read_as = Read as { $encoding }

# A link after a picture's position in Properties: it opens the Map view.
inspection_show_on_map = Show on map

# Why a drawing is not shown: it declares a width or height of zero.
inspection_svg_no_size = SVG picture has no size

# Why a text is not previewed: it is larger than the preview reads. size: that bound (2 MB).
inspection_text_too_large = The text exceeds the { $size } preview limit

# Why an XML file is not shown: its DOCTYPE declaration is written in a way the reader does not take.
inspection_xml_doctype = its document type is not read

# Why an XML file is not shown: the entities its document type declares would make it larger than this. size: that bound (2 MB).
inspection_xml_entities = its entities expand past { $size }

# Why an XML file is not shown, after what could not be read. count: the most levels read (512).
inspection_xml_too_deep = it nests its elements deeper than { $count ->
        [one] { $count } level
       *[other] { $count } levels
    }

# Why a helper program was asked nothing more: it stopped reading what Skwir asks.
line_channel_closed = worker closed its requests

# Why a helper program was asked nothing more: it has stopped, or hangs.
line_channel_not_reading = worker is not reading its requests

# What could not be done, before why (start skwir-archive: No such file or directory). program: the helper's name.
line_channel_start = start { $program }

# said: what the math helper wrote of why, as it wrote it.
math_failed = The formulas cannot be typeset: { $said }

# What to do to see a document's formulas drawn. program: what to install, the package holding the math helper (skwir-documents), or the helper's own name (skwir-math-worker) where no package does.
math_install = Install { $program } to typeset formulas

# What to do to see a document's formulas drawn, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the math helper (withMath), a name kept as written.
math_install_nix = Turn on { $flag } in Skwir's Nix package to typeset formulas

# A notice in the player: a control (a seek, a track switch) could not be carried out, and playback goes on. why: the player's reason, in English as it wrote it.
media_control_refused = The player could not do that: { $why }

# Why a play, pause or seek was not done: the player is still taking the ones before, or it has stopped.
media_controls_busy = video controls busy or session closed

# What could not be done before a film plays, before the system's reason: a place in memory for its pictures.
media_frame_slot = create video frame slot

# Why a film or a sound does not play: GStreamer, the program that plays it, lacks a plugin; what is GStreamer's own description of each (MPEG-2 Transport Stream demuxer), in English. bad and ugly are the names of GStreamer's plugin sets, as their packages are named.
media_missing_plugin = Playing this needs a GStreamer plugin that is not installed: { $what }. GStreamer's bad and ugly plugin sets bring most formats.

# Why a film or a sound does not play: GStreamer, the program that plays it, which Skwir brings with it here (nothing can be added to it), lacks a plugin; what is GStreamer's own description of each (MPEG-2 Transport Stream demuxer), in English.
media_missing_plugin_carried = Skwir cannot play this: the GStreamer it comes with lacks { $what }.

# Why a film or a sound does not play: GStreamer, the program that plays it, lacks a plugin, and GStreamer's plugin sets that bring most formats are already installed; what is GStreamer's own description of each (MPEG-2 Transport Stream demuxer), in English.
media_missing_plugin_elsewhere = Playing this needs a GStreamer plugin that is not installed: { $what }. None of GStreamer's plugin sets installed here has it.

# Why a film or a sound does not play: GStreamer, the program that plays it, lacks a plugin; what is GStreamer's own description of each (MPEG-2 Transport Stream demuxer), in English. bad and ugly are the names of GStreamer's plugin sets, as their packages are named; package is the name of Skwir's package that installs everything (skwir-full, or skwir-full-git where Skwir was built from its latest commit), as written.
media_missing_plugin_full = Playing this needs a GStreamer plugin that is not installed: { $what }. GStreamer's bad and ugly plugin sets bring most formats; { $package } installs them.

# Why a film or a sound does not play, in a Skwir built by Nix: GStreamer, the program that plays it, lacks a plugin; what is GStreamer's own description of each (MPEG-2 Transport Stream demuxer), in English. bad and ugly are the names of GStreamer's plugin sets; full is the name of a variant of Skwir's Nix package (as nix run …#full names it), gstPlugins the option that names the player's plugins, both as written.
media_missing_plugin_nix = Playing this needs a GStreamer plugin that is not installed: { $what }. GStreamer's bad and ugly plugin sets bring most formats; the full variant of Skwir's Nix package has them, or name them in gstPlugins.

# Why a film or a sound stopped playing: the program that plays it stopped.
media_worker_exited = video worker exited

# Why a film or a sound does not play: the program that plays it stopped before it was ready.
media_worker_stopped = video worker stopped during startup

# Why a film or a sound does not play: the program that plays it took too long to start.
media_worker_timed_out = video worker timed out

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_archives = Archives

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_audio = Music and audio

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_documents = Documents

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_folders = Folders

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_fonts = Fonts

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_images = Images

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_presentations = Presentations

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_programs = Programs

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_spreadsheets = Spreadsheets

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_text = Text and code

# A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters.
mime_kind_videos = Videos

# The type of a file encrypted by age, a file encryption tool: in the Type column and a heading of files grouped by type.
mime_own_age = Encrypted file (age)

# The type of the file that makes a folder a Cryptomator vault (a folder of encrypted files Cryptomator opens): in the Type column.
mime_own_cryptomator = Cryptomator vault

# The type of the file that makes a folder a gocryptfs vault (a folder of encrypted files gocryptfs opens): in the Type column.
mime_own_gocryptfs = gocryptfs vault

# The type of a file VeraCrypt opens as an encrypted drive: in the Type column.
mime_own_veracrypt = VeraCrypt volume

# The type of a file with no extension whose type the type database names not (or not yet). In the Type column and a heading of files grouped by type.
mime_unnamed = File

# The type of a file whose type the type database names not (or not yet), by its extension, written in capitals: CSV file. In the Type column and a heading of files grouped by type.
mime_unnamed_extension = { $extension } file

# said: what the model helper wrote of why, as it wrote it.
model_failed = The model cannot be drawn: { $said }

# What to do to see 3D models. program: the model helper's name (skwir-model-worker).
model_install = Install { $program } to draw 3D models

# A label in Properties: where a film was made, as latitude and longitude.
mp4_position = Position

# A terminal could not be started. program: the terminal's program; error: why.
open_launch_failed = launch { $program }: { $error }

# A terminal was asked to run a program, and none was given.
open_no_command = no command to run

# No terminal program is installed that Skwir knows; $TERMINAL is the environment variable that names one (not translated).
open_no_terminal = no terminal emulator found (set $TERMINAL)

# Why a position is not shown in the desktop's maps application: it is no geo: address.
open_not_geo = not a map location

# Why a game is not started: its address is none of a launcher's own.
open_not_launcher = not a game launcher's address

# Why a link in a document or the terminal is not followed: it is neither a web page nor a mail address.
open_not_web_or_mail = only web and mail links open from here

# The desktop's opener (xdg-open, gio, a Mac's open) did not open a file or an address it was handed: what an error opening it says after the file. opener: its program's name; ending: how it ended (it ended with status 4).
open_opener_failed = { $opener }: { $ending }

# The desktop's default application could not be started for a file. path: the file; error: why.
open_path_failed = open { $path }: { $error }

# Why a program run in a terminal window was not waited for: the terminal application never started it.
open_terminal_never_ran = the terminal did not run the command

# Files dropped on an application (a Mac's .app) could not be handed to it. app: the application's path; error: why (it ended with status 1).
open_with_package_failed = open with { $app }: { $error }

# An agent or a script asked to open files with an application (a Mac's .app) that is none, or is not there. app: the name it gave.
open_with_package_not_an_application = { $app } is no application

# An agent or a script asked to open files with a Mac's application (a folder shown as one file) where the system has none.
open_with_package_not_yet = Opening files with an application package is not available on { $system } yet

# Why fetching a model ended: it was cancelled.
packs_cancelled = the model's fetch was stopped

# Why a fetch of a model did not begin: the same model is being removed from the user's folder now, by this Skwir or another on this computer.
packs_fetch_removing = the model is being removed: fetch it once its removal has ended

# Why a fetch of a model did not begin: another fetch of the same model, by another Skwir on this computer, is under way.
packs_fetch_under_way = the model is being fetched already

# Why a model is not used, or a fetch failed: one of its files is not of the size or hash its description says. file: the file's path in the model.
packs_file_altered = { $file } is not the file the model names

# Under a model's name in Settings › AI: what it does (task: a phrase of its own, such as Reads what texts mean), what it takes on disk, and where it is: beside the program, in the package Skwir was installed from; removed with it.
packs_line_carried = { $task } · { $size } · carried by Skwir's package

# Under a model's name in Settings › AI: what it does (task: a phrase of its own, such as Reads what texts mean), what it takes on disk, and where it is: in the user's own data folder, where it was fetched, so the user may remove it.
packs_line_own = { $task } · { $size } · in your data folder

# Under a model's name in Settings › AI: what it does (task: a phrase of its own, such as Reads what texts mean), what it takes on disk, and where it is: in a data folder of the system's, put there by the system, a package or whoever looks after the computer; only they remove it.
packs_line_system = { $task } · { $size } · installed for every user of this computer

# Why a model is not used: its model.toml names an id, a layout, a file or a hash Skwir cannot take.
packs_manifest_broken = the model's description does not hold together

# Why a model is not removed: only one fetched into the user's own folder is.
packs_not_own = this model was installed by the system or a package, not by you

# Why a model could not be made from its authors' files: their matrix is not of the type or shape its description says.
packs_original_not_static = the original model's matrix is not one Skwir can make smaller

# Why a model is not removed: it is being downloaded now, by this Skwir or another on this computer.
packs_remove_fetching = the model is being fetched: remove it once its fetch has ended

# What a model does, on its line in Settings › AI: it turns words into numbers saying what they mean, for searches by meaning.
packs_task_text_embedding = Reads what texts mean

# What a model does, on its line in Settings › AI, where it was made for a task this version of Skwir knows nothing of (a model a later version uses, found in the same folder).
packs_task_unknown = For a task this Skwir does not know

# BitLocker is Windows' encryption of drives (a name).
places_bitlocker_asks = Windows asks for a BitLocker drive's password itself: open the drive

# Why a bookmark was not kept: the desktop's bookmarks file is a link to a file that cannot be written, as a configuration managed elsewhere (Nix's Home Manager) makes it.
places_bookmarks_read_only = the bookmarks file is read-only; change it where it is managed

# Why a volume was not mounted, unlocked or unmounted: the system no longer has the device the sidebar showed. device: its path (/dev/sdb1).
places_device_gone = { $device } is no longer there

# diskutil is the program that mounts a Mac's volumes (a name).
places_diskutil_no_mount_point = diskutil did not say where it mounted the volume

# diskutil is the program that mounts and unlocks a Mac's volumes (a name). error: why it could not be run.
places_diskutil_unrun = diskutil could not be run: { $error }

# A Windows drive, as Windows names it. label: the drive's own name; letter: its drive letter (C:).
places_drive = { $label } ({ $letter })

# Why Open as Volume refused a disk image (.img): it is a copy of a whole disk, not of one volume.
places_image_partitions = This image holds partitions, as a whole disk does: Skwir does not open them yet

# Why a Mac's bookmark cannot be changed in Skwir: it is one of Finder's sidebar favorites, which Skwir shows and never changes.
places_kept_by_finder = Finder keeps { $name } in its sidebar: change it in Finder

# Why a bookmark cannot be renamed or moved on Windows: the bookmarks are Explorer's Quick Access, which names and orders its folders itself.
places_kept_by_quick_access = Explorer names and orders the folders of Quick Access: change { $name } there

# A Windows drive that has no name of its own, as Windows names it. letter: its drive letter (C:).
places_local_disk = Local Disk ({ $letter })

# Why a volume shown in the sidebar is not mounted. system: the system's name (Windows).
places_mount_not_yet = Mounting a volume is not available on { $system } yet

# Why a bookmark cannot be kept: the user has no configuration folder to write it in.
places_no_config_dir = no configuration directory

# Why a volume (a drive, a disk image) was not mounted, after a colon: it was never formatted, or by a system this one does not read.
places_no_filesystem = it holds no filesystem this system knows

# Why a folder was not bookmarked on Windows, where the bookmarks are Explorer's Quick Access.
places_not_pinned = Quick Access did not pin { $name }

# Why a bookmark was not removed on Windows, where the bookmarks are Explorer's Quick Access.
places_not_unpinned = Quick Access did not unpin { $name }

# Why an encrypted volume was not unlocked: the passphrase was typed wrong, or has changed.
places_passphrase_refused = The passphrase was not accepted

# Why a volume was not mounted, unlocked or unmounted: the system wants the user's or an administrator's password, and the desktop runs no program that asks for it. polkit is a name.
places_password_unasked = a password is needed, and no program is running to ask for it (a polkit authentication agent)

# Said on Windows, where the bookmarks are Explorer's Quick Access, when it took too long to pin a folder: the sidebar shows the bookmark by itself once Quick Access has pinned it.
places_pin_unanswered = Quick Access has not answered yet: { $name } is bookmarked once it pins it

# The name of the volume the system runs from (/), in the sidebar's Devices.
# noun
places_root = Root

# Skwir asks for an encrypted volume's passphrase on this system; the system has no dialog of its own for it.
places_system_asks_not = This system does not ask for a volume's passphrase itself

# Why a volume was not mounted, unlocked or unmounted: the system's service that does it (udisks, a name) gave no answer in time (half a minute to find the device, ten minutes for what may wait for the user's password).
places_udisks_silent = udisks did not answer in time

# udisks is the system's service that mounts and unlocks volumes (a name). error: why, as the system said it.
places_udisks_unreached = udisks could not be reached: { $error }

# Why a volume was not unmounted. system: the system's name (Windows).
places_unmount_not_yet = Unmounting a volume is not available on { $system } yet

# Said on Windows, where the bookmarks are Explorer's Quick Access, when it took too long to unpin a folder: the bookmark leaves the sidebar by itself once Quick Access has unpinned it.
places_unpin_unanswered = Quick Access has not answered yet: { $name } leaves the bookmarks once it unpins it

# Why Undo of a choice of what answers other programs' Open and Save dialogs did nothing: the portal's configuration file was edited after the choice. Begins in lower case: said after other words.
portals_changed_since = the file was changed since Skwir wrote it, and is kept as it is

# Why a choice of what answers other programs' Open and Save dialogs was not written: the user's portal configuration (its file or its folder) is a link, kept by a program such as home-manager or a dotfiles folder; target: where the link leads. Begins in lower case: said after other words.
portals_linked = it is a link to { $target }, which another program keeps: choose there

# An error choosing what answers other programs' Open and Save dialogs: the user has no configuration folder (no XDG_CONFIG_HOME, no home).
portals_no_config_folder = There is no configuration folder to write the choice in

# Why the desktop portal's configuration file was left alone: its text is not UTF-8, which the portal reads. Begins in lower case: said after other words.
portals_not_utf8 = it is not written in UTF-8

# Why a picture of a file is not shown: the file was written to while it was drawn.
preview_changed = file changed during preview

# Why an office document is not shown: it was written to while it was turned into a PDF.
preview_changed_converting = file changed during conversion

# Why a document is not shown: it was written to while it was opened.
preview_changed_opening = file changed during document open

# Why a sound file does not play. program: the helper's name (skwir-media-worker).
preview_install_audio = Install { $program } and GStreamer's playback plugins to play this

# Why a sound file does not play, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the player (withMedia), a name kept as written.
preview_install_audio_nix = Turn on { $flag } in Skwir's Nix package to play this

# Why a sound file does not play. package: the package of this system's that holds the player and what it needs (skwir-media).
preview_install_audio_package = Install { $package } to play this

# Why a PDF is not shown with the engine the settings chose. program: its helper's name (skwir-poppler-worker); engine: the engine's name (Poppler, MuPDF).
preview_install_engine = Install { $program } and its library to read documents with { $engine }

# Why a PDF is not shown with the engine the settings chose, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds its helper (withPoppler), a name kept as written; engine: the engine's name (Poppler, MuPDF).
preview_install_engine_nix = Turn on { $flag } in Skwir's Nix package to read documents with { $engine }

# Why a PDF is not shown with the engine the settings chose. package: the package of this system's that holds its helper and what it needs (skwir-poppler); engine: the engine's name (Poppler, MuPDF).
preview_install_engine_package = Install { $package } to read documents with { $engine }

# Why a film does not play. program: the helper's name (skwir-media-worker); Still frames is a choice of the Video engine setting, Video the settings page.
preview_install_video = Install { $program } and GStreamer's playback plugins to play this, or choose Still frames as the Video engine

# Why a film does not play, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the player (withMedia), a name kept as written; Still frames is a choice of the Video engine setting, Video the settings page.
preview_install_video_nix = Turn on { $flag } in Skwir's Nix package to play this, or choose Still frames as the Video engine

# Why a film does not play. package: the package of this system's that holds the player and what it needs (skwir-media); Still frames is a choice of the Video engine setting, Video the settings page.
preview_install_video_package = Install { $package } to play this, or choose Still frames as the Video engine

# Why a PDF is not shown: the program that reads it found no page.
preview_no_pages = PDF has no readable pages

# Why an office document is not shown: LibreOffice, which turns it into a PDF to show, made none.
preview_office_no_pdf = LibreOffice did not produce a PDF (the file may be encrypted or unsupported)

# Why an office document is not shown: what LibreOffice made of it is not a PDF.
preview_office_not_pdf = conversion did not produce a PDF

# Why a picture of a file is not shown: the program that drew it wrote more than the preview reads.
preview_output_too_large = preview output is too large

# Why a PDF is not shown. path: where the setting says the library is; Settings › Reading › Documents › PDFium library is where that setting is, as the window names it.
preview_pdfium_library_missing = PDFium's library is not at { $path }, where the settings say it is (Settings › Reading › Documents › PDFium library)

# Why a picture of a file is not shown: the program that drew it made it larger than asked.
preview_too_wide = preview dimensions exceed limit

# Why a PDF is not shown: the settings name an engine that is none. auto, pdfium, poppler and mupdf are the setting's values, as written in a settings file.
preview_unknown_backend = unknown PDF backend; choose auto, pdfium, poppler or mupdf

# The button of the desktop's print dialog that prints.
print_accept = Print

# The desktop's print dialog ended in a way it does not explain. code: the number it answered.
print_dialog_ended = the print dialog ended ({ $code })

# The pages chosen in the desktop's print dialog cannot be read. ranges: what it answered (1-2,4); refused: why.
print_dialog_pages = the print dialog's pages { $ranges }: { $refused }

# Windows' print dialog ended before it answered.
print_dialog_stopped = the print dialog stopped

# The helper program that makes what is printed left an empty document.
print_job_empty_pdf = the print helper wrote an empty PDF

# The print helper failed. status: how it ended, as the system says; said: the first line it wrote of why.
print_job_failed = The PDF could not be made ({ $status }): { $said }

# The helper program that lays out what is printed is missing. program: its name.
print_job_install = Install { $program } to print

# Said when a long code file is printed: the rest of its lines are left out.
print_job_lines_cut = { $count ->
        [1] Only the first line is printed
       *[other] Only the first { $count } lines are printed
    }

# The helper program that makes what is printed left no document.
print_job_no_pdf = the print helper wrote no PDF

# The helper program that makes what is printed ended without its answer.
print_job_silent = the print helper said nothing

# path: the file Skwir writes the print job to, in a folder of its own.
print_job_unwritten = { $path } could not be written

# PDFium is the library that draws the pages on the printer (a name).
print_needs_pdfium = printing needs PDFium, which is not there

# error: what the desktop's print portal answered.
print_no_dialog = this desktop shows no print dialog (its print portal: { $error })

# The desktop's print dialog answered without what Skwir needs to print what was chosen.
print_no_token = the print dialog answered no token

# The desktop refused to print what its dialog chose. code: the number it answered.
print_not_taken = the desktop's printing did not take it ({ $code })

# Why nothing is printed. system: the system's name, or this system.
print_not_yet = Printing is not available on { $system } yet

# The desktop's printing service no longer answers.
print_portal_silent = the print portal stopped answering

# The desktop's printing service ended while its dialog was shown.
print_portal_stopped = the print portal stopped

# Why no print dialog shows: Skwir cannot hear the desktop's answers (its print portal, on the session bus).
print_portal_unheard = the print portal cannot be listened to

# error: why the printing system did not take the document.
print_refused = the printer refused it: { $error }

# Windows' print dialog answered settings shorter than they are.
print_settings_short = the printer's settings are not whole

# How a program Skwir started (a custom action, Run) ended badly: it crashed. signal: the signal that ended it, as the system names it (SIGSEGV).
process_crashed = it crashed ({ $signal })

# How a program Skwir started (a custom action, Run) ended badly: a signal ended it. signal: the signal, as the system names it (SIGUSR1), or its number.
process_ended_by_signal = it was stopped by signal { $signal }

# How a program Skwir started ended badly, then what it wrote of why. ending: how it ended (it ended with status 3); errors: what the program wrote, in its own words.
process_ended_saying = { $ending }: { $errors }

# How a program Skwir started (a custom action, Run) ended badly. status: its exit status, a number.
process_ended_status = it ended with status { $status }

# A program Skwir ran ended with an error. program: its name; status: how it ended, as the system says it (exit status: 1); said: what it wrote of why.
process_failed = { $program } failed ({ $status }): { $said }

# Why a script did not start: the interpreter its first line (#!) names is there, but cannot start itself. interpreter: its path; why: why it cannot (its own interpreter is not there).
process_interpreter_cannot_start = its first line names { $interpreter } to run it, which cannot start: { $why }

# Why a script did not start: the interpreter its first line (#!) names is not on this system. interpreter: its path, as the line writes it.
process_interpreter_missing = its first line names { $interpreter } to run it, which is not there

# Why a script did not start: its first line (#!/bin/sh) ends in a carriage return, as lines written on Windows do, which the system takes as part of the interpreter's name. interpreter: the interpreter's path, without the carriage return.
process_interpreter_windows_lines = its lines end as on Windows, so the system looks for { $interpreter } with a carriage return after it

# Why a program did not start: it names a loader (the C library's dynamic linker) that this system has not, as a program built for another Linux distribution may. loader: its path.
process_loader_missing = it was built for a system that has { $loader }, which this one does not

# program: the name of a program Skwir runs (libreoffice, bwrap), or its path, as written.
process_not_installed = { $program } is not installed

# A helper program failed, and it is older than Skwir. error: why it failed; program: the helper's file name.
process_older_build = { $error }. { $program } is from an older build of Skwir, which may be why: rebuild or reinstall it

# A helper program failed, and it is not of the build Skwir is. error: why it failed; program: the helper's file name; theirs, ours: the two builds' versions.
process_other_build = { $error }. { $program } is from another build of Skwir ({ $theirs }; Skwir is { $ours }), which may be why: rebuild or reinstall it

# An error: a program reads its passphrase through a numbered descriptor, which Skwir cannot give it on this system yet.
process_secret_descriptor_not_yet = Giving { $program } a passphrase is not available on { $system } yet

# A program that copies or converts was stopped: it stopped saying how far it went. program: its name (rsync).
process_stalled_minutes = { $program } stopped: it said nothing of its progress for { $count ->
        [one] { $count } minute
       *[other] { $count } minutes
    }

# A program that copies or converts was stopped: it stopped saying how far it went. program: its name (rsync).
process_stalled_seconds = { $program } stopped: it said nothing of its progress for { $count ->
        [one] { $count } second
       *[other] { $count } seconds
    }

# What could not be done, before why (start ffmpeg: No such file or directory). program: the program's name.
process_start = start { $program }

# program: the name of a program Skwir ran, stopped as it took too long.
process_timed_out = { $program } timed out

# program: the name of a program Skwir would run, not run as what it would be given is too large.
process_too_much_input = { $program }: input too large

# program: the name of a program Skwir ran, stopped as it wrote more than Skwir reads.
process_too_much_output = { $program }: excessive output

# A helper program failed, and it is of the new version Skwir was updated to since it started, which may be why. error: why it failed; version: the new version's number (0.9.4).
process_updated_build = { $error }. Skwir was updated to { $version } while it was open: restart it to finish the update

# Said in the Recent place where the desktop's list of the files used lately (recently-used.xbel) could not be read; what the place listed before stays. error: why, as the system says it.
recent_list_unread = The desktop's list of recent files could not be read: { $error }

# Said in the Recent place where the desktop's list of the files used lately (recently-used.xbel) is not XML; what the place listed before stays.
recent_list_unreadable = The desktop's list of recent files is not one Skwir can read

# Why a file chosen through another program's dialog was not added to the desktop's recently used files: the list is a link to a file that cannot be written (a dotfile manager's).
recent_read_only = The list of recently used files is read-only; change it where it is managed

# Said in the Recent place on a Mac where Spotlight refused the question of the files used lately; what the place listed before stays.
recent_spotlight_refused = Spotlight refused to list the recent files

# Said in the Recent place on a Mac where Spotlight, asked for the files used lately, did not answer within a few seconds; what the place listed before stays.
recent_spotlight_slow = Spotlight did not answer in time: the recent files could not be listed

# Said in the Recent place on Windows where the system did not give the folder of shortcuts it keeps to the files opened lately; what the place listed before stays.
recent_windows_no_folder = Windows did not say where its Recent folder is

# Said in the Recent place on Windows where the folder of shortcuts Windows keeps to the files opened lately could not be read; what the place listed before stays. error: why, as the system says it.
recent_windows_unread = Windows' Recent folder could not be read: { $error }

# Why a book's fixed-layout page is not shown: it declares a width or height of zero.
rich_preview_page_no_size = page has no size

# Why a page's stylesheet beside it is not read. size: the largest read (2 MB).
rich_preview_stylesheet_limit = A stylesheet exceeds the { $size } preview limit

# Why a converter does not run. system: the system's name (Windows).
sandbox_converter_not_yet = Running a converter isolated from your files is not available on { $system } yet

# Why a converter or plugin program does not run: bubblewrap, a program's name, is not installed.
sandbox_needs_bubblewrap = This needs bubblewrap, to run isolated from your files

# Why a converter or plugin program does not run on macOS: the system's sandbox does not work here.
sandbox_needs_sandbox = This needs the system's sandbox, to run isolated from your files

# Why a plugin from outside, a program, does not run. system: the system's name (Windows).
sandbox_plugin_not_yet = Running a plugin's program isolated from your files is not available on { $system } yet

# The desktop's keyring, which keeps passwords (GNOME Keyring, KWallet), did not answer. error: why.
secrets_no_keyring = No keyring answered: { $error }

# A password kept in the system's keyring cannot be read as text.
secrets_not_text = The keyring's secret is not text

# Skwir keeps passwords in the system's keyring; it knows none on this system.
secrets_unsupported = No keyring is supported on this system yet

# part: a path or an argument of a command the system's service manager runs for Skwir (connecting a server at login, indexing while Skwir is closed).
service_entry_control_character = { $part } holds a character a service manager does not read

# it: the system's service manager's program (systemctl, launchctl, schtasks); status: how it ended, as the system says it (exit status: 1).
service_entry_ended = it ended ({ $status })

# error: why systemd did not start the unit; unit: its name. The command in brackets is typed as it is.
service_entry_journal = { $error } (journalctl --user -u { $unit } says why)

service_entry_no_config = there is no configuration folder

service_entry_no_home = there is no home folder

service_entry_no_schtasks = the Task Scheduler's schtasks is missing

# Why a server does not connect at login, or Skwir does not index while closed: the system's service manager is systemd's, and its program is missing.
service_entry_no_systemd = systemd is not here (no systemctl)

service_entry_no_user = Windows does not say who the user is (USERNAME)

# part: a path or an argument of a command the system's service manager runs for Skwir (connecting a server at login, indexing while Skwir is closed).
service_entry_not_text = { $part } is not text a service manager reads

# Why a server does not connect at login, or Skwir does not index while closed: Skwir does not ask this system's service manager yet. system: the system's name.
service_entry_not_yet = Running a program by the system's service manager is not available on { $system } yet

# Why the system's service manager was not given an entry of Skwir's (connecting a server at login, indexing while Skwir is closed): its file is a link to one that cannot be written, as a configuration managed elsewhere (Nix's Home Manager) makes it. file: the file's path.
service_entry_read_only = { $file } is read-only; change it where it is managed

# Why a server's shared folder was not connected: the name or the password was not accepted.
shares_login_refused = the server refused the login

# Why a share is not mounted the Mac's way. NetFS is the Mac's name for it; system: the system's name (Windows).
shares_netfs_not_yet = Mounting a share through NetFS is not available on { $system } yet

# address: what was typed to connect to a server (smb://server/share).
shares_no_address = { $address } is no address the system reads

# NetFS is macOS's service that connects servers' shared folders (a name): it said it connected one, and not where.
shares_no_mount_point = NetFS said no mount point

# Why a Windows share is not connected to. system: the system's name (macOS).
shares_windows_not_yet = A Windows share is not available on { $system } yet

# Why the variables a login shell sets were not read: the shell failed. shell: its path; status: how it ended, as the system says it (exit status: 1).
shell_environment_failed = { $shell } ended with { $status }

# The copy the helper program made cannot be read.
shrink_copy_unread = the shrink helper's copy could not be read

# The helper program that makes smaller copies left an empty copy.
shrink_empty_copy = the shrink helper wrote an empty copy

# The helper program that makes smaller copies failed. status: how it ended, as the system says; said: the first line it wrote of why.
shrink_failed = No smaller copy could be made ({ $status }): { $said }

# path: a PDF whose smaller copy is checked, gone meanwhile.
shrink_gone = { $path } is not there

# The helper program that makes smaller copies of files is missing. program: its name.
shrink_install = Install { $program } to make smaller copies

# The helper program that makes smaller copies left no copy.
shrink_no_copy = the shrink helper wrote no copy

# The helper program said it made a smaller copy, and the copy is not smaller.
shrink_no_smaller = the shrink helper wrote a copy no smaller than the file

# The helper program that makes smaller copies ended without its answer.
shrink_silent = the shrink helper said nothing

# path: the file a smaller copy is made of.
shrink_unread = { $path } could not be read

# path: the file Skwir writes the helper's job to, in a folder of its own.
shrink_unwritten = { $path } could not be written

# Why code was not colored: the helper that colors it had stopped.
tree_sitter_ended = the tree-sitter helper ended

# Why code was not colored: the helper that colors it had stopped. why: what stopped it.
tree_sitter_ended_why = the tree-sitter helper ended: { $why }

# Why code was not colored: the helper that colors it stopped.
tree_sitter_exited = the tree-sitter helper exited unexpectedly

# What to do to color code with the grammars found. program: the helper's name (skwir-tree-sitter-worker).
tree_sitter_install = Install { $program } to color code with tree-sitter grammars

# Why code was not colored: the helper that colors it took too long.
tree_sitter_no_answer = the tree-sitter helper did not answer in { $count ->
        [one] { $count } second
       *[other] { $count } seconds
    }

# Why code was not colored: the helper that colors it took too long to start.
tree_sitter_not_started = the tree-sitter helper did not start in { $count ->
        [one] { $count } second
       *[other] { $count } seconds
    }

# Why code was not colored: the helper that colors it took too long, and was stopped.
tree_sitter_timed_out = the tree-sitter helper timed out

# Why a text is not colored by its tree-sitter grammar: it is larger than the helper reads. size: that bound.
tree_sitter_too_large = the text exceeds { $size }

# Why code is not colored by the tree-sitter grammars found: there are too many of them.
tree_sitter_too_many = the grammars found are more than the tree-sitter helper is told at once

# Why a private channel for scripts and agents cannot be made: Windows did not name the user it is for.
windows_no_user = Windows does not say who the user is

# Windows' own dialog for a BitLocker drive's password ended without an answer.
windows_unlock_silent = Windows' unlock dialog did not answer

# Windows' own dialog for a BitLocker drive's password. error: why it did not open.
windows_unlock_unopened = Windows' unlock dialog could not be opened: { $error }
