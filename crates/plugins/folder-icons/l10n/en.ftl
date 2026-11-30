# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# The form's answer.
folder_icons_accept = Set

# What a step found done already, said once its plan ran.
folder_icons_already = { $name } already had the icon { $icon }

# What a step found done already, said once its plan ran.
folder_icons_already_reset = { $name } already had the theme's folder icon

# Why a folder's icon was refused: the name given holds a line break.
folder_icons_bad_icon = An icon's name is one line

folder_icons_choose = Change folder icon…

# Read in F1's list of actions.
folder_icons_choose_description = Ask which icon the folders given, or the selected ones, should have, among the icon theme's folder icons or a picture.

# What a step did, said once its plan ran. Begins in lower case.
folder_icons_did = gave { $name } the icon { $icon }

# What a step did, said once its plan ran. Begins in lower case.
folder_icons_did_reset = gave { $name } the theme's folder icon

# The label of the button that opens the grid of icons.
folder_icons_field = Icon

# Said under the icon's button: a folder with no icon chosen is drawn as every folder.
folder_icons_field_help = Left empty, the folder keeps the icon theme's folder icon.

# The title of the form that chooses the icon of several folders.
folder_icons_form_title = Icon of { $count } folders

# The title of the form that chooses a folder's icon. name: the folder's name.
folder_icons_form_title_one = Icon of { $name }

# Why a step that sets a folder's icon cannot run: the folder's .directory is a link to a file kept elsewhere, which writing would turn into a file. name: the .directory file.
folder_icons_linked = { $name } is a link, which Skwir leaves as it is

folder_icons_menu = Change Icon…

# Why a picture's path was refused as a folder's icon: no file is there.
folder_icons_no_picture = { $path } is no picture file

# Why a step that sets a folder's icon cannot run.
folder_icons_not_folder = { $name } is no folder

# Why a picture was refused as a folder's icon: its type is another (a JPEG, a document). SVG and PNG are the formats' names.
folder_icons_not_svg_png = { $path } is neither an SVG nor a PNG picture

# Why Change Icon… did nothing. system: the operating system's name (Windows, macOS).
folder_icons_not_yet = A folder's own icon is not available on { $system } yet

# The label of the field that holds a picture's path, in place of a theme's icon.
folder_icons_path = Or a picture

# Said under the field that holds a picture's path.
folder_icons_path_help = An SVG or PNG file, by its whole path.

# Why a picture was refused as a folder's icon: the file is larger than the views read. size: that bound.
folder_icons_picture_too_large = { $path } is larger than a folder's icon is drawn from ({ $size })

# Why a picture was refused as a folder's icon: its path holds bytes that are no UTF-8 text, which the folder's .directory file cannot hold. .directory is a file's name, as written.
folder_icons_picture_unnamed = { $path } cannot be written in a .directory, which holds UTF-8 text alone

# Why a picture was refused as a folder's icon: it is no SVG or PNG the views can draw. error: what went wrong.
folder_icons_picture_unread = { $path } could not be read as a picture: { $error }

# A plan's title. icon: the icon's name (folder-cloud) or a picture's path.
folder_icons_plan = set folder icon { $icon }

# A plan's title: the folders' own icons are taken away.
folder_icons_plan_reset = give folders the theme's icon

# A plugin's description in Settings. .directory is a file's name, as written.
folder_icons_plugin_description = A folder's own icon, chosen from the icon theme or a picture, kept in the folder's .directory as Dolphin keeps it

folder_icons_plugin_title = Folder icons

folder_icons_set = Set folder icon

# Read by agents and in F1's list of actions. folder-cloud and .directory are written as is.
folder_icons_set_description = Give the folders given, or the selected ones, the icon `icon`: an icon theme's name (folder-cloud) or the absolute path of an SVG or PNG picture; omitted, they get the theme's folder icon back. Kept in each folder's .directory.

# Why a step that sets a folder's icon cannot run. name: the .directory file. error: what went wrong.
folder_icons_unreadable = { $name } could not be read: { $error }

# The row above the grid of icons that gives a folder back the icon theme's folder icon, which every folder has.
folder_icons_unset = The theme's folder

# A step of a plan, in its review. Begins in lower case.
folder_icons_will = give { $name } the icon { $icon }

# A step of a plan, in its review: the folder's own icon is taken away. Begins in lower case.
folder_icons_will_reset = give { $name } the theme's folder icon
