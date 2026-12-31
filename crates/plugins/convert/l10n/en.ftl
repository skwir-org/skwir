# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# format: a format's name, as written (PNG, JPEG).
convert_already = { $name } is already a { $format } file

convert_already_there = { $name } is already there

convert_cancelled = Converting was cancelled

# A converted copy found its name taken, asked what becomes of it, and the user cancelled it.
convert_clash_cancelled = Cancelled: nothing was converted

# Why a converted copy was not made. Skwir is the program's name.
convert_closing = Skwir is closing

# The dialog's button: makes the JPEG copy, or copies.
convert_dialog_accept = Convert

# Said before a JPEG copy is made: what the format cannot keep. JPEG is the format's name, as written.
convert_dialog_intro = { $count ->
        [1] A copy is made beside it; the file stays as it is. JPEG keeps no transparency, which is put on white, and only the first frame of an animation.
       *[other] A copy is made beside each file; the files stay as they are. JPEG keeps no transparency, which is put on white, and only the first frame of an animation.
    }

# The title of the dialog asking a JPEG copy's quality. JPEG is the format's name, as written.
convert_dialog_title = { $count ->
        [1] Convert { $name } to JPEG
       *[other] Convert { $count } files to JPEG
    }

# Why a copy in another format is not made: the folder (a camera's or a phone's) cannot take a file made aside and moved in.
convert_in_place_only = { $name } takes only copies written in place: no converted copy is made there

# program: a program's name, as written (LibreOffice, Pandoc, ImageMagick).
convert_install_program = Install { $program } to convert { $name }

# What a file's copy in another format could not keep, after the file's name.
convert_loss_note = { $name }: { $said }

# What a step did, said once its plan ran. Begins in lower case.
convert_made = made { $copy }, { $file } in { $format }

convert_made_already = { $copy } was already { $file } in { $format }

# A step of a plan, in its review: the copy's name, its file's, then the format (PNG, JPEG) as written. Begins in lower case.
convert_make = make { $copy }, { $file } in { $format }

# The button of the question asking what becomes of the name a converted copy finds taken: make it, once that is answered.
convert_make_verb = Convert

# An error an agent or a script reads: the file named is a root.
convert_no_folder = The file is in no folder

# Why a copy in another format is not made: where it goes is no folder.
convert_not_a_folder = { $name } is not a folder

# Skwir is the program's name. Said of a file no program here converts.
convert_not_converted = Skwir does not convert { $name }

# A converted copy could not be put in place; why follows.
convert_not_placed = { $name } could not be placed in { $folder }

# format: a format's name, as written (PNG, DOCX).
convert_not_to = { $name } cannot be converted to { $format }

convert_nothing = Nothing to convert

# Under the title of the question asking what becomes of the name a converted copy finds taken.
convert_nothing_made = Nothing is converted until you choose.

# A plan's title, in its review, Activity and the History: the file, or how many, and the format (PNG, JPEG), as written. Begins in lower case: said inside other words too.
convert_plan = { $count ->
        [1] convert { $name } to { $format }
       *[other] convert { $count } files to { $format }
    }

# What the Convert To plugin does, said in Settings › Plugins.
convert_plugin_description = Make a copy of a file in another format beside it: pictures, documents, books, sound and films

# Why a step of a plan made before was refused: the plugin was turned off since.
convert_plugin_off = Converting needs the Convert To plugin on

convert_plugin_title = Convert To

# A field of the dialog: three cards, Best, High and Medium.
convert_quality = Quality

# A card of the JPEG dialog: quality 95.
convert_quality_best = Best

# Under the Best card of the JPEG dialog.
convert_quality_best_detail = Hardly told from the original; the largest file

# A card of the JPEG dialog: quality 90.
convert_quality_high = High

# Under the High card of the JPEG dialog.
convert_quality_high_detail = What a camera writes

# A card of the JPEG dialog: quality 80.
convert_quality_medium = Medium

# Under the Medium card of the JPEG dialog.
convert_quality_medium_detail = Smaller, for the web and messages

# An error an agent or a script reads: `quality` is the command's argument, as written.
convert_quality_range = A JPEG's `quality` is from 1 to 100

# What stops working without the print helper program, on the Plugins page.
convert_requirement = Converting files

# A section of the Privacy page: copies of files made in another format by Convert To.
convert_section = Converted copies

# A switch's title, on the Privacy page: a picture's, a film's or a sound's copy in another format (Convert To) keeps no location.
convert_setting_location = Leave out where pictures and films were taken

# The description of the switch leaving a location out of converted pictures, films and sound.
convert_setting_location_description = A copy in another format keeps its date and camera, without its location.

convert_to = Convert To a Format

convert_to_ask = Convert To…

convert_to_ask_description = Make a copy of each file in another format beside it, as `convert.to` does, asking a JPEG's quality first

# Read by agents and in F1's list of actions: the words in backticks are the command's arguments, png to webm the values `to` takes, as written, and the formats' and programs' names as written.
convert_to_description = Make a copy of each file in the format `to` (png, jpeg, webp, tiff, bmp, pdf, avif, heic, jxl, docx, odt, xlsx, ods, pptx, odp, html, markdown, epub, azw3, mp3, opus, flac, wav, m4a, mp4, webm) beside it, or in `dest`, named with the format's ending, by what is installed: a picture by Skwir (and what ImageMagick reads) to a picture's format or a PDF, AVIF, HEIC and JPEG XL where ImageMagick or the system writes them; an office document by LibreOffice to a PDF or its family's formats; markup and a word processor's document by Pandoc to DOCX, ODT, HTML, Markdown or EPUB; a book by calibre to EPUB, AZW3, PDF or DOCX; sound and films by ffmpeg, a film to MP4 or WebM and either to a sound format; a PDF's or a DjVu's pages, by Poppler or DjVuLibre, to a folder of pictures, a page each. `quality` a lossy picture's (JPEG, AVIF, HEIC, JPEG XL), 1 to 100; `location` false leaves out where a picture, a film or a sound was taken (the setting says without). What the format cannot keep is said (plan)

convert_went_missing = { $name } went missing as it was made

# What could not be made, before why: a folder in Skwir's cache, or beside the copy for a file of an encrypted drive.
convert_work_folder = A folder to make the copy in
