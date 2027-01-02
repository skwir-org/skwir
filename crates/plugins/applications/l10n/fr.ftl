# French catalog of skwir-plugin-applications, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
applications_another_at_work = Rien n’a été modifié : un autre programme installe ou supprime des paquets depuis plus d’une minute. Réessayez quand il aura terminé

# draft
applications_archive_device = { $name } contient { $file }, un périphérique ou un tube : aucune application n’en a besoin

# draft
applications_archive_encrypted = { $name } est chiffré : extrayez-le d’abord, puis installez ce qu’il contient

# draft
applications_archive_no_program = { $name } ne contient aucune application

# draft
applications_archive_too_large = { $name } contient plus de { $size }, plus que n’en contient une application

# draft
applications_archive_too_many = { $name } contient plus de fichiers qu’une application

# draft
applications_archive_unsafe = Décompresser { $name } n’est pas sûr : { $file } sortirait de son dossier

# draft
applications_cannot_install = { $manager } ne peut pas installer { $name } : { $why }

# draft
applications_cannot_uninstall = { $manager } ne peut pas désinstaller { $name } : { $why }

# draft
applications_empty = Aucune application

# draft
applications_empty_detail = Déposez ici le fichier d’une application pour l’installer. Vous voyez ce que cela fait avant que quoi que ce soit ne change.

# draft
applications_empty_detail_lists = Les applications que vous installez sont listées ici

# draft
applications_file_changed = { $name } a changé depuis son examen : relancez l’installation

# draft
applications_flatpak_gone = { $name } était déjà désinstallé

# draft
applications_flatpak_has = { $name } est déjà installée : flatpak la met à jour

# draft
applications_flatpak_install = installer { $name } ({ $id }) depuis { $file } avec flatpak

# draft
applications_flatpak_installed = { $name } installé

# draft
applications_flatpak_no_id = { $name } n’est pas le nom d’une application Flatpak

# draft
applications_flatpak_remove = désinstaller { $name } ({ $id }) avec flatpak

# draft
applications_flatpak_removed = { $name } désinstallé

# draft
applications_flatpak_there = { $name } était déjà installé

# draft
applications_flatpak_unread = { $name } ne dit pas ce qu’il installe : il est peut-être endommagé

# draft
applications_format_archive = Archive

# draft
applications_format_deb = Paquet Debian

# draft
applications_format_pacman = Paquet Arch Linux

# draft
applications_format_rpm = Paquet RPM

# draft
applications_gone = { $name } n’est plus là

# draft
applications_in_settings = { $name } se désinstalle dans les Paramètres de Windows, sous Applications

# draft
applications_install = Installer l’application

# draft
applications_install_description = Installer les applications que contiennent les fichiers sélectionnés (plan), sous Linux : une AppImage, une archive ou un Flatpak pour vous seul, un paquet du système pour tout le monde, avec le mot de passe d’un administrateur. Rien n’est exécuté pour les examiner

# draft
applications_install_into = installer { $application } dans { $into }

# draft
applications_install_plan = installer { $application }

# draft
applications_install_several = installer { $count ->
        [one] { $count } application
       *[other] { $count } applications
    }

# draft
applications_installed_into = { $application } installé

# draft
applications_installer_silent = { $name } a été confié au programme d’installation du bureau, qui n’a pas encore répondu

# draft
applications_kept_elsewhere = { $name } a des fichiers là où Skwir ne change rien ({ $path }) : utilisez pour cela le programme d’installation de votre bureau

# draft
applications_kind = Application

# draft
applications_left = { $name } est encore là ({ $path }) et reste inscrit parmi les applications installées

# draft
applications_list = inscrire { $name } parmi les applications installées

# draft
applications_list_all = Lister les applications

# draft
applications_list_all_description = Renvoyer les applications installées sur cet ordinateur : l’identifiant, le nom et le fichier de chacune, et si elle se désinstalle d’ici

# draft
applications_listed = { $name } inscrit parmi les applications installées

# draft
applications_menu = Le menu d’une application

# draft
applications_menu_description = Les éléments du menu contextuel pour les applications sélectionnées, et Installer pour un fichier qui en contient une. Répond de mémoire

# draft
applications_menu_file = Afficher le fichier dans son dossier

# draft
applications_menu_install = Installer…

# draft
applications_menu_open = Ouvrir

# draft
applications_needed = { $name } ne peut pas être désinstallé : { $count ->
        [one] { $packages } en a besoin
       *[other] { $packages } en ont besoin
    }

# draft
applications_no_agent = Rien n’a été modifié : aucun programme en cours d’exécution ne demande le mot de passe d’un administrateur. La plupart des bureaux en démarrent un avec la session ; sur Hyprland, Sway et d’autres comme eux, installez un agent polkit (hyprpolkitagent, lxqt-policykit…) et faites-le démarrer avec elle

# draft
applications_no_application = { $name } n’est pas une application que Skwir peut installer

# draft
applications_no_helper = { $name } est un paquet du système : pour l’installer d’ici, Skwir doit lui aussi être installé par le paquet de votre distribution, avec son assistant pour les paquets

# draft
applications_no_memory = Il n’y a pas assez de mémoire pour installer { $name } : il est sur un disque chiffré, donc aucune copie n’en est faite sur un disque

# draft
applications_no_room = Il n’y a plus de place sur le disque du système pour installer { $name }

# draft
applications_not_a_package = { $name } n’est pas un nom de paquet

# draft
applications_not_a_program = { $file }, dans { $name }, n’est pas un programme

# draft
applications_not_allowed = Rien n’a été modifié : aucun mot de passe d’administrateur n’a été donné, ou ce n’était pas le bon, ou cet utilisateur n’en a pas le droit

# draft
applications_not_beside = { $name } ne peut pas être installé avec { $packages }, que { $manager } devrait supprimer pour lui. Désinstallez d’abord ce dont vous ne voulez plus.

# draft
applications_not_from_here = { $name } ne peut pas encore être désinstallé d’ici : il est venu avec le système, ou a été placé là à la main

# draft
applications_not_yet = l’installation de { $name } d’ici n’est pas encore disponible sur { $system } : ouvrez plutôt le fichier

# draft
applications_note_adds = Dans vos applications, elle s’appellera : { $names }.

# draft
applications_note_arch = { $name } est conçu pour les processeurs { $arch } et celui de cet ordinateur est { $here } : il ne démarrera sans doute pas.

# draft
applications_note_brings = { $manager } télécharge et installe aussi, ou met à jour, { $packages }. Annuler les laisse en place.

# draft
applications_note_brings_unknown = { $manager } peut aussi télécharger et installer, ou mettre à jour, ce dont il a besoin. Il n’a pas dit quoi, ni si l’installation est possible : si elle ne l’est pas, rien n’est modifié. Annuler laisse en place ce qui est venu avec lui.

# draft
applications_note_brought = Le paquet { $package } a aussi apporté { $names }, désinstallés avec lui.

# draft
applications_note_brought_unknown = Tout ce que le paquet { $package } a apporté part avec lui, d’autres applications comprises s’il en contient.

# draft
applications_note_download = Le fichier dit seulement où se trouve l’application : flatpak la télécharge depuis { $host }.

# draft
applications_note_download_rest = Ce dont elle a besoin en plus, et ses mises à jour, flatpak le télécharge depuis { $host }.

# draft
applications_note_files = { $format }, { $size } une fois installé. Vous seul l’aurez, et aucun mot de passe n’est nécessaire. Annuler le retire.

# draft
applications_note_flatpak = Vous seul l’aurez, et aucun mot de passe n’est nécessaire. Skwir ne sait pas quels fichiers et quels liens elle ouvre, ni ce qu’elle peut utiliser de votre ordinateur : c’est son auteur qui l’a choisi.

# draft
applications_note_flatpak_undo = Annuler désinstalle l’application. Ce que flatpak installe pour qu’elle fonctionne reste.

# draft
applications_note_flatpak_unsigned = Le fichier ne donne aucune clé pour vérifier ce qui est téléchargé : ne continuez que si vous faites confiance à ces sites.

# draft
applications_note_flatpak_update = Elle est déjà installée : ceci met à sa place ce que contient le fichier, et Annuler ne ramène pas l’ancienne.

# draft
applications_note_from = Elle vient de { $file }.

# draft
applications_note_from_archive = Elle vient de { $file }, et y lance { $program }.

# draft
applications_note_given = Un script ou un agent a écrit ce plan. Une application s’exécute avec vos droits une fois lancée : ne continuez que si vous savez de quoi il s’agit.

# draft
applications_note_leaves = Le fichier est sur un disque chiffré : une fois installée, l’application est en dehors, et n’est plus protégée par lui.

# draft
applications_note_opens = Elle dit ouvrir { $kinds } : les fichiers et les liens de ces types s’ouvrent avec elle là où vous n’avez pas choisi d’autre application.

# draft
applications_note_package = Le système demande le mot de passe d’un administrateur. Les scripts d’un paquet s’exécutent en tant qu’administrateur.

# draft
applications_note_package_again = Cette version est déjà installée : elle est installée de nouveau, à partir de ce fichier. Annuler ne ramène pas les fichiers qui sont là.

# draft
applications_note_package_older = Il est plus ancien que { $before }, qui est installé et dont il prend la place. Annuler ne ramène pas celui-ci.

# draft
applications_note_package_remove = Le système demande le mot de passe d’un administrateur. Annuler ne le ramène pas.

# draft
applications_note_package_update = Il prend la place de { $before }, et Annuler ne ramène pas celui-ci.

# draft
applications_note_removes = { $manager } supprime { $packages } pour lui, et Annuler ne le ramène pas.

# draft
applications_note_signed = Ce paquet est signé par un auteur auquel cet ordinateur fait confiance.

# draft
applications_note_stranger = Ce paquet est signé par quelqu’un que cet ordinateur ne connaît pas : rien ici ne peut dire qui l’a fait. Ne continuez que si vous faites confiance à l’endroit d’où il vient.

# draft
applications_note_takes_over = Ceci prend la place de { $old }, qui porte un autre nom : ne continuez que si { $new } est le nouveau nom de { $old }.

# draft
applications_note_uninstall = Ce qu’elle garde dans votre dossier personnel, ses réglages et vos documents, reste.

# draft
applications_note_unread = Il ajoute aussi des applications qui n’ont pas pu être lues : on ne sait ni comment elles s’appellent, ni ce qu’elles ouvrent.

# draft
applications_note_unsigned = Ce paquet n’est pas signé : rien ici ne peut dire qui l’a fait, ni s’il a été modifié depuis. Ne continuez que si vous faites confiance à l’endroit d’où il vient.

# draft
applications_note_update = { $format }, { $size } une fois installé. Vous seul l’aurez, et aucun mot de passe n’est nécessaire. La version qu’il remplace va à la corbeille.

# draft
applications_open = Ouvrir l’application

# draft
applications_open_description = Démarrer les applications sélectionnées dans l’emplacement Applications, ou celle qui est nommée

# draft
applications_other_manager = { $name } ne peut pas être installé d’ici ({ $format }) : les paquets de ce système sont d’un autre type, ou d’un gestionnaire que Skwir ne prend pas encore en charge

# draft
applications_other_system = { $name } est pour { $system } : il ne peut pas être installé sur { $here }

# draft
applications_others = { $count ->
        [one] { $count } autre
       *[other] { $count } autres
    }

# draft
applications_package_install_from = installer { $application } depuis { $file } pour tout le monde, avec { $manager }

# draft
applications_package_installed = { $application } installé

# draft
applications_package_not_there = { $name } était déjà désinstallé

# draft
applications_package_there = { $application } était déjà installé

# draft
applications_package_unclear = { $name } ne dit pas clairement ce qu’il installe : il est peut-être endommagé, ou fait pour tromper

# draft
applications_package_uninstall = désinstaller { $name } (paquet { $package }) pour tout le monde, avec { $manager }

# draft
applications_package_uninstalled = { $name } désinstallé

# draft
applications_plugin_description = Liste les applications de cet ordinateur : ouvrez-en une, désinstallez-en une et, sous Linux, déposez là une AppImage, une archive, un Flatpak ou un paquet pour l’installer, après avoir vu ce que cela fait

# draft
applications_plugin_off = L’installation d’applications a besoin que l’extension Applications soit activée

# draft
applications_plugin_title = Applications

# draft
applications_read_only = { $name } ne peut pas être installé d’ici ({ $format }) : seules les mises à jour de ce système changent ses fichiers. Une AppImage ou un Flatpak de l’application peut être installé

# draft
applications_record_changed = Ce qui est installé a changé entre-temps : réessayez

# draft
applications_record_held = Un autre programme modifie la liste des applications installées et n’en finit pas : réessayez

# draft
applications_record_unread = La liste des applications installées ({ $name }) ne peut pas être lue

# draft
applications_release = { $name } { $version }

# draft
applications_release_shown = { $shown } ({ $name }) { $version }

# draft
applications_release_shown_unknown = { $shown } ({ $name })

# draft
applications_release_unknown = { $name }

# draft
applications_requirement = L’installation des applications livrées dans une archive

# draft
applications_requirement_packages = L’installation et la désinstallation des paquets du système

# draft
applications_says_other = { $name } n’est pas ce que dit ce plan : il contient { $application }

# draft
applications_show = Aller aux applications

# draft
applications_show_description = Afficher dans le panneau les applications installées sur cet ordinateur

# draft
applications_system_package = { $name } est un paquet du système, installé pour tout le monde : ce type ne peut pas encore être installé d’ici

# draft
applications_task_look = Examiner { $name }

# draft
applications_task_look_several = Examiner { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }

# draft
applications_task_uninstall = Examiner ce qui est installé

# draft
applications_title = Applications
    .gender = feminine
    .definite = Applications
    .de = d’Applications

# draft
applications_twice = { $name } est donné deux fois : installez-en un seul fichier à la fois

# draft
applications_uninstall = Désinstaller l’application

# draft
applications_uninstall_description = Désinstaller les applications sélectionnées dans l’emplacement Applications, ou celle qui est nommée (plan) : ce qui a été installé pour vous seul va à la corbeille, ou est retiré par Flatpak ; un paquet du système est retiré pour tout le monde par son gestionnaire, avec le mot de passe d’un administrateur

# draft
applications_uninstall_one = désinstaller { $name }

# draft
applications_uninstall_plan = désinstaller { $name }

# draft
applications_uninstall_several = désinstaller { $count ->
        [one] { $count } application
       *[other] { $count } applications
    }

# draft
applications_uninstall_verb = Désinstaller…

# draft
applications_uninstalled_one = { $name } désinstallé

# draft
applications_unknown = aucune application de ce nom n’est installée

# draft
applications_unlist = retirer { $name } des applications installées

# draft
applications_unlisted = { $name } retiré des applications installées

# draft
applications_update = remplacer { $before } par { $now } dans { $into }

# draft
applications_updated = { $before } remplacé par { $now }

# draft
applications_work_folder = Un dossier où copier le fichier

# draft
applications_would_remove = Rien n’a été installé : { $manager } supprimerait aussi { $packages }, ce que la revue ne disait pas
