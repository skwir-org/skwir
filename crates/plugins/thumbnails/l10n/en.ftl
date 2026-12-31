# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# A setting's title: how much memory thumbnails may take, in megabytes.
thumbnails_budget = Memory budget

thumbnails_budget_description = Decoded thumbnails kept in memory.

# What a setting's description says after its first sentence, in its tooltip.
thumbnails_budget_description_more = Higher values scroll large image folders more smoothly.

# A setting's title, among the thumbnails': how the pictures a folder is shown by are laid on its icon in the grid.
thumbnails_folder_cover_layout = Pictures on folders

thumbnails_folder_cover_layout_description = How a folder's pictures are laid on its icon.

# What a setting's description says after its first sentence, in its tooltip. Pile, Fan and One are the setting's choices.
thumbnails_folder_cover_layout_description_more = Pile lays its first picture on two more, each a little higher; Fan holds it in front of two more leaning out to either side; One shows it alone. A folder with fewer than three pictures shows one.

# A choice of how a folder's pictures are laid on its icon: the first in front of two more leaning out to either side.
thumbnails_folder_cover_layout_fan = Fan

# A choice of how a folder's pictures are laid on its icon: its first picture alone.
thumbnails_folder_cover_layout_one = One

# A choice of how a folder's pictures are laid on its icon: the first on two more, each a little higher.
thumbnails_folder_cover_layout_pile = Pile

# A setting's title, among the thumbnails': what a folder is shown by in the grid.
thumbnails_folder_covers = Folders

# A choice of what a folder is shown by in the grid: only a file named as its cover (cover.jpg, folder.png).
thumbnails_folder_covers_cover = Its cover only

thumbnails_folder_covers_description = In the grid, show a folder by pictures from inside it.

# What a setting's description says after its first sentence, in its tooltip. The folder preview: the setting naming the files a folder's preview shows.
thumbnails_folder_covers_description_more = The pictures are laid on the folder's icon: its cover in front, a file of a name the folder preview looks for (cover.jpg, folder.png), then its first pictures; where it holds folders alone, its first folder's. A folder with an icon of its own keeps it.

# A choice of what a folder is shown by in the grid: its cover, else pictures it holds.
thumbnails_folder_covers_inside = Pictures from inside

# A choice of what a folder is shown by in the grid: the folder's icon, no picture.
thumbnails_folder_covers_off = Its icon

# A setting's title. ImageMagick is a program's name.
thumbnails_imagemagick = Use ImageMagick

# ImageMagick is a program's name.
thumbnails_imagemagick_description = Draw with ImageMagick, when it is installed, the thumbnails and previews of the pictures no thumbnailer draws.

# Photoshop and GIMP are programs' names; HEIC and AVIF are formats' names. Skwir's HEIF helper is the program Skwir reads HEIC and AVIF pictures with, installed apart (skwir-heif).
thumbnails_imagemagick_description_more = It reads Photoshop and GIMP images, the camera raw files Skwir does not read, HEIC and AVIF where Skwir's HEIF helper is not installed, and more, isolated from your files and the network.

# An error in place of a picture's preview: no installed program (a thumbnailer, ImageMagick) draws its type.
thumbnails_none_draws = No thumbnailer draws this picture

thumbnails_plugin_description = Thumbnails from their cache, an image decoder, the system's thumbnailers and ImageMagick

thumbnails_plugin_title = Thumbnails

# What stops working without ImageMagick, in the settings' list of what a plugin needs. Photoshop and GIMP are programs' names.
thumbnails_requirement_magick = Pictures no thumbnailer draws (Photoshop and GIMP images, some raw files…)

# What stops working without the sandbox program (bubblewrap), in the settings' list of what a plugin needs: thumbnailers and ImageMagick are not run without it.
thumbnails_requirement_sandbox = Thumbnailers and ImageMagick run isolated

# A setting's title: whether thumbnails Skwir makes are kept where other applications find them.
thumbnails_write_cache = Share generated thumbnails

thumbnails_write_cache_description = Store new thumbnails in the desktop's thumbnail cache so other applications reuse them.
