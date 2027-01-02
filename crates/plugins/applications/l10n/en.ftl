# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# Why a package was neither installed nor removed.
applications_another_at_work = Nothing was changed: another program has been installing or removing packages for more than a minute. Try again once it is done

# Why an archive dropped on Applications is refused. name: the archive's; file: the path inside it of a special file (a device, a named pipe).
applications_archive_device = { $name } holds { $file }, a device or a pipe: no application needs one

# Why an archive dropped on Applications is not installed. name: the file's.
applications_archive_encrypted = { $name } is encrypted: extract it first, then install what it holds

# Why an archive dropped on Applications is not installed: none of its files is a program. name: the file's.
applications_archive_no_program = { $name } holds no application

# Why an archive dropped on Applications is refused. name: the file's; size: the most one may hold (16 GB).
applications_archive_too_large = { $name } holds more than { $size }, more than an application does

# Why an archive dropped on Applications is not installed. name: the file's.
applications_archive_too_many = { $name } holds more files than an application does

# Why an archive dropped on Applications is refused. name: the archive's; file: the path of a file inside it, as written.
applications_archive_unsafe = { $name } is not safe to unpack: { $file } would reach outside its folder

# Why a package is not installed, said before a password is asked for. manager: the program that installs it (apt, dnf, pacman); name: the package's; why: what that program says, in its own words, a line or several.
applications_cannot_install = { $manager } cannot install { $name }: { $why }

# Why an application is not uninstalled. manager: the program that would remove its package (dpkg, rpm, pacman); name: the application's; why: what that program says, in its own words, a line or several.
applications_cannot_uninstall = { $manager } cannot uninstall { $name }: { $why }

applications_empty = No applications

# Under "No applications", in the Applications place where none is installed.
applications_empty_detail = Drop an application's file here to install it. You see what it does before anything is changed.

# Under "No applications", in the Applications place where none is installed, on a Mac and on Windows, where Skwir installs none.
applications_empty_detail_lists = The applications you install are listed here

# Why an application is not installed: its file is no more the one the review spoke of.
applications_file_changed = { $name } changed since it was looked at: install it again

# Said when an application to uninstall is not installed any more.
applications_flatpak_gone = { $name } was uninstalled already

# Why a .flatpakref file dropped on Applications is not installed. name: the application's; flatpak is a program's name.
applications_flatpak_has = { $name } is installed already: flatpak updates it

# A step of a plan, in its review. name: the application's; id: the name Flatpak knows it by (org.example.App); file: the file it is installed from. flatpak is a program's name. Begins in lower case.
applications_flatpak_install = install { $name } ({ $id }) from { $file } with flatpak

# What a step did, said once its plan ran. Begins in lower case.
applications_flatpak_installed = installed { $name }

# Why an application is neither installed nor uninstalled: a plan names it so. name: what the plan says.
applications_flatpak_no_id = { $name } is no Flatpak application's name

# A step of a plan, in its review. name: the application's; id: the name Flatpak knows it by (org.example.App). flatpak is a program's name. Begins in lower case.
applications_flatpak_remove = uninstall { $name } ({ $id }) with flatpak

# What a step did, said once its plan ran. Begins in lower case.
applications_flatpak_removed = uninstalled { $name }

# Said when an application to install is installed already.
applications_flatpak_there = { $name } was installed already

# Why a Flatpak file dropped on Applications is not installed: it names no application. name: the file's.
applications_flatpak_unread = { $name } does not say what it installs: it may be damaged

# A format applications come in: a zip or tar archive holding the application's files.
applications_format_archive = Archive

# A format applications come in: a .deb file.
applications_format_deb = Debian package

# A format applications come in: a .pkg.tar.zst file.
applications_format_pacman = Arch Linux package

# A format applications come in: a .rpm file.
applications_format_rpm = RPM package

# Why an application is neither started nor uninstalled.
applications_gone = { $name } is no longer there

# Why Uninstall does nothing, on Windows.
applications_in_settings = { $name } is uninstalled in Windows' Settings, under Apps

# An action's name: install the application whose file is selected.
applications_install = Install application

applications_install_description = Install the applications the selected files hold (plan), on Linux: an AppImage, an archive or a Flatpak for you alone, a package of the system's for everyone, with an administrator's password. Nothing is run to look at them

# A step of a plan, in its review. application: its name and version; into: the folder it goes in. Begins in lower case.
applications_install_into = install { $application } in { $into }

# A plan's title: an application installed from a file. application: its name and version. Begins in lower case.
applications_install_plan = install { $application }

# A plan's title: applications installed from files. Begins in lower case.
applications_install_several = install { $count ->
        [one] { $count } application
       *[other] { $count } applications
    }

# What a step did, said once its plan ran. Begins in lower case.
applications_installed_into = installed { $application }

# Said where the desktop's own installer was handed a file and does not say whether it took it. name: the file's.
applications_installer_silent = { $name } was given to the desktop's installer, which has not answered yet

# Why an application is neither uninstalled nor updated: the desktop's installer put it in a folder of the user's choice. name: the application's; path: the folder or file.
applications_kept_elsewhere = { $name } has files where Skwir changes nothing ({ $path }): use your desktop's own application installer for it

# What an application is, in the Type column of the Applications place.
applications_kind = Application

# Why an uninstall stopped: some of the application's files could not be removed. name: the application's; path: the first of them.
applications_left = { $name } is still there ({ $path }), and stays listed as installed

# A step of a plan, in its review: the list of installed applications says this one. Begins in lower case.
applications_list = list { $name } as installed

applications_list_all = List applications

applications_list_all_description = Return the applications installed on this computer: the identifier, the name and the file of each, and whether it is uninstalled from here

# What a step did. Begins in lower case.
applications_listed = listed { $name } as installed

applications_menu = An application's menu

applications_menu_description = The context menu's items for the applications selected, and Install for a file that holds one. Answers from memory

# A menu item of an application: go to the folder its file is in (a desktop entry, a shortcut, its bundle).
applications_menu_file = Show File in Folder

# A menu item of a file that holds an application (an AppImage, an archive): the plan to install it is shown first.
applications_menu_install = Install…

# A menu item of an application: start it.
applications_menu_open = Open

# Why an application is not uninstalled: other packages need its own. name: the application's; packages: those packages' names, as a list; count: how many they are.
applications_needed = { $name } cannot be uninstalled: { $count ->
        [one] { $packages } needs it
       *[other] { $packages } need it
    }

# Why a package was neither installed nor removed. hyprpolkitagent and lxqt-policykit are packages' names; polkit is the system's own part that asks who may do what.
applications_no_agent = Nothing was changed: no program is running that asks for an administrator's password. Most desktops start one with the session; on Hyprland, Sway and others like them, install a polkit agent (hyprpolkitagent, lxqt-policykit…) and have it started there

# Why a file dropped on Applications is not installed: it is of no format applications come in, or it is not what its name says. name: the file's.
applications_no_application = { $name } is no application Skwir can install

# Why a package dropped on Applications is not installed: this copy of Skwir (an AppImage, one unpacked in the home folder) is not installed by the system, so no part of it may run as an administrator. name: the file's.
applications_no_helper = { $name } is a package of the system's: to install it from here, Skwir must be installed by your distribution's package too, with its package helper

# Why a package was not installed. name: the file's.
applications_no_memory = There is not enough memory to install { $name }: it is on an encrypted drive, so no copy of it is made on a disk

# Why a package was not installed. name: the file's.
applications_no_room = There is no room on the system's disk to install { $name }

# Why a package is neither installed nor removed. name: what was given as its name.
applications_not_a_package = { $name } is no package's name

# Why an archive dropped on Applications is not installed: the file that would be its program is something else. file: its path in the archive; name: the archive's.
applications_not_a_program = { $file } in { $name } is no program

# Why a package was neither installed nor removed: the system does not say which of them it is.
applications_not_allowed = Nothing was changed: no administrator's password was given, or not the right one, or this user may not do it

# Why a package is not installed, said before a password is asked for. name: the package's; packages: the names of others, as a list; manager: the program that installs it (apt, pacman).
applications_not_beside = { $name } cannot be installed beside { $packages }, which { $manager } would have to remove for it. Uninstall first what you no longer want.

# Why Uninstall does nothing: the application is not one that Skwir, Flatpak for this user, the system's package manager or a Mac's applications folder has.
applications_not_from_here = { $name } cannot be uninstalled from here yet: it came with the system, or was put there by hand

# Why a file dropped on Applications is not installed. name: the file's; system: macOS or Windows.
applications_not_yet = installing { $name } from here is not available on { $system } yet: open the file instead

# Under a step of a plan that installs a package. names: the applications it adds, as the user will see them, each with its own name in brackets where that is another, a comma between them.
applications_note_adds = In your applications it will be called: { $names }.

# Under a step of a plan that installs an application. arch, here: processors' names (aarch64, x86_64).
applications_note_arch = { $name } is built for { $arch } processors and this computer's is { $here }: it will probably not start.

# Under a step of a plan that installs a package: what it needs comes with it. manager: the program that installs it (apt, pacman); packages: the names of the others, as a list.
applications_note_brings = { $manager } also downloads and installs, or updates, { $packages }. Undo leaves them.

# Under a step of a plan that installs a package: dnf before its version 5 tells it to an administrator alone. manager: the program that installs it (dnf).
applications_note_brings_unknown = { $manager } may also download and install, or update, what it needs. It did not say what, nor whether it can be installed: if not, nothing is changed. Undo leaves what came with it.

# Under a step of a plan that uninstalls a package which holds several applications. package: the package's name; names: the other applications', as a list.
applications_note_brought = The package { $package } also brought { $names }, uninstalled with it.

# Under a step of a plan that uninstalls a package, where its manager did not say what it holds. package: the package's name.
applications_note_brought_unknown = All that the package { $package } brought goes with it, other applications too if it has any.

# Under a step of a plan that installs a Flatpak application. flatpak is a program's name; host: a site's name (dl.flathub.org), or a list of several.
applications_note_download = The file only says where the application is: flatpak downloads it from { $host }.

# Under a step of a plan that installs a Flatpak application. flatpak is a program's name; host: a site's name (dl.flathub.org), or a list of several.
applications_note_download_rest = What it needs besides, and its updates, flatpak downloads from { $host }.

# Under a step of a plan that installs an application. format: what the file is (AppImage, Archive); size: what it takes on disk.
applications_note_files = { $format }, { $size } once installed. Only you will have it, and no password is needed. Undo takes it away again.

# Under a step of a plan that installs a Flatpak application.
applications_note_flatpak = Only you will have it, and no password is needed. Skwir does not know which files and links it opens, nor what of your computer it may use: its maker chose that.

# Under a step of a plan that installs a Flatpak application: its runtimes are not removed with it. flatpak is a program's name.
applications_note_flatpak_undo = Undo uninstalls the application. What flatpak installs for it to run on stays.

# Under a step of a plan that installs a Flatpak application, after the sites it is downloaded from: what they send is not signed.
applications_note_flatpak_unsigned = The file gives no key to check what is downloaded with: go on only if you trust these sites.

# Under a step of a plan that installs a Flatpak application over the one installed.
applications_note_flatpak_update = It is installed already: this puts what the file holds in its place, and Undo does not bring the other back.

# Under a step of a plan that installs an application. file: the name of the file it is installed from.
applications_note_from = It comes from { $file }.

# Under a step of a plan that installs an application from an archive. file: the archive's name; program: the path in it of the file the application starts.
applications_note_from_archive = It comes from { $file }, and starts { $program } in it.

# A note in the review of a plan that installs or uninstalls applications and that another program wrote.
applications_note_given = A script or an agent wrote this plan. An application runs with your rights once started: go on only with what you know.

# Under a step of a plan that installs an application from a file of an encrypted drive.
applications_note_leaves = The file is on an encrypted drive: once installed, the application is outside of it, no longer protected by it.

# Under a step of a plan that installs an application. kinds: kinds of file and of address, as a list (PNG image and steam:).
applications_note_opens = It says it opens { $kinds }: files and links of these kinds open with it where you chose no other application.

# Under a step of a plan that installs a package of the system's.
applications_note_package = The system asks for an administrator's password. A package's own scripts run as an administrator.

# Under a step of a plan that installs a package over the same version of it, whose files may be others.
applications_note_package_again = This version is installed already: it is installed again, from this file. Undo does not bring the files that are there back.

# Under a step of a plan that installs a package over a later version of it. before: that one's name and version.
applications_note_package_older = It is older than { $before }, which is installed and which it takes the place of. Undo does not bring that back.

# Under a step of a plan that uninstalls a package of the system's.
applications_note_package_remove = The system asks for an administrator's password. Undo does not bring it back.

# Under a step of a plan that installs a package over the one installed. before: that one's name and version.
applications_note_package_update = It takes the place of { $before }, and Undo does not bring that back.

# Under a step of a plan that installs a package which takes the place of others. manager: the program that installs it (dnf); packages: the names of those removed, as a list.
applications_note_removes = { $manager } removes { $packages } for it, and Undo does not bring that back.

# Under a step of a plan that installs a package of the system's.
applications_note_signed = This package is signed by a maker this computer trusts.

# Under a step of a plan that installs a package of the system's.
applications_note_stranger = This package is signed by somebody this computer does not know: nothing here can tell who made it. Go on only if you trust where you got it.

# Under a step of a plan that installs an application, first, where the application replaced is not named as the new one. old, new: their names.
applications_note_takes_over = This takes the place of { $old }, which has another name: go on only if { $new } is what { $old } is called now.

# A note in the review of an uninstall: only the application's own files go.
applications_note_uninstall = What it keeps in your home folder, its settings and your documents, stays.

# Under a step of a plan that installs a package: some of its menu entries are links, too large, damaged or too many to look at.
applications_note_unread = It also adds applications that could not be read: what they are called, and what they open, is not known.

# Under a step of a plan that installs a package of the system's.
applications_note_unsigned = This package is not signed: nothing here can tell who made it, nor whether it was changed since. Go on only if you trust where you got it.

# Under a step of a plan that installs an application over an older version. format: what the file is (AppImage, Archive); size: what it takes on disk.
applications_note_update = { $format }, { $size } once installed. Only you will have it, and no password is needed. The version it replaces goes to the trash.

# An action's name: start the application selected in the Applications place.
applications_open = Open application

applications_open_description = Start the applications selected in the Applications place, or the one named

# Why a package dropped on Applications is not installed. name: the file's; format: what it is (Debian package, RPM package).
applications_other_manager = { $name } cannot be installed from here ({ $format }): this system's packages are of another kind, or of a manager Skwir does not work with yet

# Why a file dropped on Applications is not installed. name: the file's; system, here: names of systems (Windows, macOS, Linux, Android), the one it is for and this computer's.
applications_other_system = { $name } is for { $system }: it cannot be installed on { $here }

# The last of a list of packages' names, which is too long to say whole: how many more there are.
applications_others = { $count ->
        [one] { $count } other
       *[other] { $count } others
    }

# A step of a plan, in its review. application: the package's name and version; file: the file it is installed from; manager: the program that installs it (apt, pacman). Begins in lower case.
applications_package_install_from = install { $application } from { $file } for everyone, with { $manager }

# What a step did, a package manager having done it. Begins in lower case.
applications_package_installed = installed { $application }

# Said when a package to uninstall is not installed any more.
applications_package_not_there = { $name } was uninstalled already

# Said when a package to install is installed already, of the same version.
applications_package_there = { $application } was installed already

# Why a package dropped on Applications is not installed: its own records name no package, or name two. name: the file's.
applications_package_unclear = { $name } does not say clearly what it installs: it may be damaged, or made to mislead

# A step of a plan, in its review. name: the application's; package: the name its manager knows it by; manager: the program that removes it (apt, pacman). Begins in lower case.
applications_package_uninstall = uninstall { $name } (package { $package }) for everyone, with { $manager }

# What a step did, a package manager having done it. Begins in lower case.
applications_package_uninstalled = uninstalled { $name }

# What the Applications plugin does, under its name on the Plugins page.
applications_plugin_description = Lists the applications on this computer: open one, uninstall one, and on Linux drop an AppImage, an archive, a Flatpak or a package there to install it, once you have seen what that does

# Why a step of a plan made before was refused: the plugin was turned off since.
applications_plugin_off = Installing applications needs the Applications plugin on

# A plugin's name on the Plugins page: the place that lists the applications installed.
applications_plugin_title = Applications

# Why a package dropped on Applications is not installed: the system is an image, or its files are read-only (Fedora Silverblue, SteamOS). name: the file's; format: what it is (Debian package, RPM package).
applications_read_only = { $name } cannot be installed from here ({ $format }): this system's own files are changed by its updates alone. An AppImage or a Flatpak of it can be installed

# Why an application is neither installed nor uninstalled: another program changed the list of installed applications since the review.
applications_record_changed = What is installed changed meanwhile: try again

# Why an application is neither installed nor uninstalled: the file that remembers what was installed stays locked.
applications_record_held = Another program is changing the list of installed applications and does not finish: try again

# Why an application is neither installed nor uninstalled: the file that remembers what was installed is damaged, and is left as it is. name: the file's.
applications_record_unread = The list of installed applications ({ $name }) cannot be read

# An application and its version, inside a sentence: “Pixel Garden” 2.4.1.
applications_release = { $name } { $version }

# An application, inside a sentence: the name shown in the user's language, its own name, its version: “Jardin de pixels” (“Pixel Garden”) 2.4.1.
applications_release_shown = { $shown } ({ $name }) { $version }

# An application whose version is not known, inside a sentence: the name shown in the user's language, then its own name.
applications_release_shown_unknown = { $shown } ({ $name })

# An application whose version is not known, inside a sentence.
applications_release_unknown = { $name }

# What stops working without the archive helper program, on the Plugins page.
applications_requirement = Installing applications that come in an archive

# What stops working without Skwir's package helper, or without the program that asks for an administrator's password (pkexec), on the Plugins page.
applications_requirement_packages = Installing and uninstalling the system's packages

# Why a plan is refused: the file it installs is another application, or another version of it, than the plan says. name: the file's; application: the name and version the file says.
applications_says_other = { $name } is not what this plan says it is: it holds { $application }

# An action's name: show the Applications place.
applications_show = Go to applications

applications_show_description = Show the applications installed on this computer in the pane

# Why a file dropped on Applications is not installed: a .xbps package, which the system's package manager installs. name: the file's.
applications_system_package = { $name } is a package of the system's, installed for everyone: this kind cannot be installed from here yet

# What Activity says while a file to install is looked at. name: the file's.
applications_task_look = Look at { $name }

# What Activity says while files to install are looked at.
applications_task_look_several = Look at { $count ->
        [one] { $count } file
       *[other] { $count } files
    }

# What Activity says while an uninstall is prepared.
applications_task_uninstall = Look at what is installed

# The place that lists the applications installed on this computer, in the sidebar and as its title.
# noun
applications_title = Applications

# Why a file dropped on Applications is not installed: another dropped with it is the same application. name: the application's.
applications_twice = { $name } is given twice: install one file of it at a time

# An action's name: uninstall the application selected in the Applications place.
applications_uninstall = Uninstall application

applications_uninstall_description = Uninstall the applications selected in the Applications place, or the one named (plan): what was installed for you alone goes to the trash, or is removed by Flatpak; a package of the system's is removed for everyone by its manager, with an administrator's password

# What is done to an application, before it is. Begins in lower case.
applications_uninstall_one = uninstall { $name }

# A plan's title: an application uninstalled. Begins in lower case.
applications_uninstall_plan = uninstall { $name }

# A plan's title: applications uninstalled. Begins in lower case.
applications_uninstall_several = uninstall { $count ->
        [one] { $count } application
       *[other] { $count } applications
    }

# A menu item, and what Delete does, on an application: the plan to uninstall it is shown first.
applications_uninstall_verb = Uninstall…

# What was done to an application. Begins in lower case.
applications_uninstalled_one = uninstalled { $name }

# An error: an application named or selected is not installed, or no more.
applications_unknown = no such application is installed

# A step of a plan, in its review: the list of installed applications no longer says this one. Begins in lower case.
applications_unlist = list { $name } as no longer installed

# What a step did. Begins in lower case.
applications_unlisted = listed { $name } as no longer installed

# A step of a plan, in its review: an application installed over an older one. before, now: its name and version; into: the folder it is in. Begins in lower case.
applications_update = replace { $before } with { $now } in { $into }

# What a step did, said once its plan ran. Begins in lower case.
applications_updated = replaced { $before } with { $now }

# What could not be made, before why: a folder in Skwir's cache, or beside the file for one of an encrypted drive.
applications_work_folder = A folder to copy the file in

# Why a package was not installed. manager: the program that installs packages (dnf); packages: the names of others, as a list.
applications_would_remove = Nothing was installed: { $manager } would also remove { $packages }, which the review did not say
