# French catalog of skwir-platform, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
access_ace_group = groupe { $group } : { $how ->
        [deny] interdit : { $rights }
       *[allow] { $rights }
    }

# draft
access_ace_user = utilisateur { $user } : { $how ->
        [deny] interdit : { $rights }
       *[allow] { $rights }
    }

# draft
access_acl = Liste d’accès

# draft
access_acl_default = Par défaut pour les nouveaux éléments

# draft
access_acl_group = groupe { $group } : { $permissions }

# draft
access_acl_mask = au plus { $permissions }

# draft
access_acl_others = autres : { $permissions }

# draft
access_acl_owner = propriétaire : { $permissions }

# draft
access_acl_owning_group = groupe : { $permissions }

# draft
access_acl_user = utilisateur { $user } : { $permissions }

# draft
access_capabilities = Capacités

# draft
access_rights_full = contrôle total

# draft
access_rights_modify = modification

# draft
access_rights_read = lecture

# draft
access_rights_read_run = lecture et exécution

# draft
access_rights_special = autorisations spéciales

# draft
access_rights_write = écriture

# draft
apps_default_refused = le système n’a pas fait de { $app } l’application par défaut

# draft
apps_default_unanswered = le système n’a pas dit si { $app } est l’application par défaut

# draft
apps_ended = { $app } a échoué : { $why }

# draft
apps_launch_failed = lancer { $app } : { $error }

# draft
apps_list_read_only = la liste des applications par défaut est en lecture seule ; modifiez-la là où elle est gérée

# draft
apps_no_command = { $app } n’indique aucune commande à lancer

# draft
apps_no_config_dir = aucun dossier de configuration

# draft
apps_windows_dialog_open = la boîte de dialogue Ouvrir avec de Windows est déjà ouverte, en attente d’un choix

# draft
apps_windows_gone = { $app } n’a pas pu être lancé : Windows ne le liste plus

# draft
apps_windows_no_shell = le shell de Windows n’a pas répondu

# draft
archive_changed = L’archive a changé depuis qu’elle a été listée ; sélectionnez-la de nouveau

# draft
archive_gone = L’archive n’est plus là

# draft
archive_handing_failed = la transmission des fichiers a échoué

# draft
archive_helper_exited = le programme auxiliaire d’archives s’est arrêté de façon inattendue

# draft
archive_helper_failed = le programme auxiliaire d’archives a échoué ({ $status })

# draft
archive_helper_not_started = le programme auxiliaire d’archives n’a pas pu démarrer

# draft
archive_helper_timed_out = le programme auxiliaire d’archives a dépassé le délai imparti

# draft
archive_install = Installez { $program } pour ouvrir les archives

# draft
archive_member_missing = Fichier absent de l’archive

# draft
archive_member_nowhere = Aucun dossier où écrire ce fichier de l’archive

# draft
archive_member_too_large = Ce fichier de l’archive dépasse la limite d’aperçu de { $size }

# draft
archive_nowhere = Aucun dossier où écrire l’archive

# draft
archive_part_changed = { $name } a changé pendant sa lecture

# draft
archive_part_unread = { $name } n’a pas pu être lu

# draft
archive_password_zip_only = Seule une archive ZIP peut avoir un mot de passe

# draft
archive_quarantine_unheld = { $name } n’a pas pu être mis en quarantaine

# draft
archive_quarantine_unread = la quarantaine de l’archive n’a pas pu être lue

# draft
ark_not_asked = Ark n’a pas pu extraire dans { $folder } : { $error }

# draft
ark_not_yet = Extraire ce qui est glissé hors d’Ark n’est pas encore disponible sous { $system }

# draft
askpass_unsupported = la demande d’un mot de passe par ssh n’est pas encore disponible sur ce système

# draft
convert_calibre_empty = calibre a fait une copie vide

# draft
convert_calibre_none = calibre n’a fait aucune copie (le livre est peut-être protégé)

# draft
convert_copy_unread = la copie du programme auxiliaire n’a pas pu être lue

# draft
convert_empty_copy = le programme auxiliaire a écrit une copie vide

# draft
convert_failed = Aucune copie n’a pu être faite dans ce format ({ $status }) : { $said }

# draft
convert_install = Installez { $program } pour convertir des fichiers

# draft
convert_media_empty = ffmpeg a fait une copie vide

# draft
convert_media_cut_short = ffmpeg n’a pas pu tout lire : { $said }

# draft
convert_media_failed = ffmpeg n’a pas pu faire la copie ({ $status }) : { $said }

# draft
convert_media_none = ffmpeg n’a fait aucune copie

# draft
convert_media_unread = ffmpeg n’a pas pu le lire

# draft
convert_no_copy = le programme auxiliaire n’a écrit aucune copie

# draft
convert_no_pages = Aucune page n’a été dessinée

# draft
convert_no_sound = Il n’a pas de son

# draft
convert_office_empty = LibreOffice a fait une copie vide

# draft
convert_office_none = LibreOffice n’a fait aucune copie (le fichier est peut-être protégé par un mot de passe, ou endommagé)

# draft
convert_pages_empty = La copie faite est vide

# draft
convert_pages_none = Aucune copie n’a été faite

# draft
convert_pandoc_empty = Pandoc a fait une copie vide

# draft
convert_pandoc_none = Pandoc n’a fait aucune copie

# draft
convert_silent = le programme auxiliaire de conversion n’a rien dit

# draft
convert_system_none = Le système n’a fait aucune copie

# draft
convert_system_not_yet = Écrire { $format } par le système n’est pas encore disponible sur { $system }

# draft
convert_unwritten = { $path } n’a pas pu être écrit

# draft
desktop_dock_percent = { $percent } %

# draft
desktop_notice_show = Afficher

# draft
desktop_notice_stop = Tout arrêter

# draft
desktop_open = Ouvrir Skwir

# draft
desktop_style_portal = le portail

# draft
desktop_tray_go_on = Reprendre

# draft
desktop_tray_open = Ouvrir Skwir

# draft
desktop_tray_pause = Tout mettre en pause

# draft
desktop_tray_stop = Tout arrêter et quitter

# draft
diagram_failed = Le diagramme ne peut pas être dessiné : { $said }

# draft
diagram_install = Installez { $program } pour dessiner les diagrammes

# draft
diagram_install_nix = Activez { $flag } dans le paquet Nix de Skwir pour dessiner les diagrammes

# draft
diagram_too_long = Le diagramme est trop long pour être dessiné

# draft
document_changed = le document a changé ; rouvrez l’aperçu

# draft
document_compose_folder = un dossier où composer le document

# draft
document_compose_keep = garder le document composé

# draft
document_locate_too_long = le texte à trouver dépasse la longueur permise

# draft
document_reopen = le programme auxiliaire de documents a été relancé mais n’a pas ouvert le document

# draft
document_search_too_long = la recherche dépasse la longueur permise

# draft
document_worker_exited = le programme auxiliaire de documents s’est arrêté de façon inattendue

# draft
document_worker_stopped = le programme auxiliaire de documents s’est arrêté pendant son démarrage

# draft
document_worker_timed_out = le programme auxiliaire de documents a dépassé le délai imparti

# draft
exec_backslash = une barre oblique inverse hors des guillemets garde tel quel le caractère qui la suit : mettez entre guillemets un chemin qui contient des barres obliques inverses, ou écrivez chaque barre oblique inverse sous la forme \\

# draft
exec_code_alone = `{ $code }` représente plusieurs fichiers, il forme donc un argument à lui seul

# draft
exec_code_in_quotes = `{ $code }` n’est pas remplacé entre guillemets : sortez-le des guillemets

# draft
exec_empty = la ligne est vide : elle commence par le programme à lancer

# draft
exec_lone_percent = un signe de pourcentage s’écrit %%

# draft
exec_one_code = une ligne ne nomme ses fichiers qu’une fois, avec l’un de %f, %u, %F ou %U

# draft
exec_open_quote = un guillemet est ouvert et jamais fermé

# draft
exec_program_first = la ligne commence par le programme à lancer

# draft
exec_shell_character = `{ $character }` a un sens pour un shell, et aucun shell ne lit cette ligne : mettez-le entre guillemets, ou exécutez la ligne avec sh -c "…" sh %F

# draft
exec_unknown_code = `{ $code }` n’est pas un code de champ ici : %f, %u, %F et %U nomment les fichiers, et %% est un signe de pourcentage

# draft
exif_aperture = Ouverture

# draft
exif_aperture_value = f/{ $f }

# draft
exif_artist = Auteur

# draft
exif_camera = Appareil

# draft
exif_copyright = Droits d’auteur

# draft
exif_exposure = Temps de pose

# draft
exif_exposure_fraction = 1/{ $denominator } s

# draft
exif_exposure_seconds = { $seconds } s

# draft
exif_flash = Flash

# draft
exif_focal_length = Focale

# draft
exif_focal_length_value = { $mm } mm

# draft
exif_iso = ISO

# draft
exif_latitude_longitude = { $latitude } ; { $longitude }

# draft
exif_lens = Objectif

# draft
exif_orientation = Orientation

# draft
exif_position = Position

# draft
exif_software = Logiciel

# draft
exif_taken = Prise de vue

# draft
file_manager_not_yet = Répondre aux autres programmes n’est pas encore disponible sous { $system }

# draft
file_no_folder = { $path } n’est dans aucun dossier

# draft
git_bare = Un dépôt nu n’a aucun fichier extrait

# draft
git_history_failed = L’historique ne peut pas être lu : { $said }

# draft
git_install_history = Installez { $program } pour afficher l’historique des commits

# draft
git_install_status = Installez { $program } pour afficher l’état Git des fichiers

# draft
git_not_commit = Ce n’est pas un commit : { $id }

# draft
git_patch_not_written = Le patch n’a pas été écrit

# draft
git_status_failed = L’état Git des fichiers ne peut pas être lu : { $said }

# draft
grammars_config_invalid = sa configuration n’est pas du JSON valide ({ $error }), donc aucun des dossiers d’analyseurs qu’elle nomme n’est lu

# draft
grammars_config_unreadable = sa configuration ne peut pas être lue, donc aucun des dossiers d’analyseurs qu’elle nomme n’est lu

# draft
grammars_emacs_no_colors = Emacs ne garde aucune couleur avec ses grammaires : placez le dépôt de la grammaire dans le dossier des grammaires de Skwir (inutile de le compiler)

# draft
grammars_library_outside = sa bibliothèque { $library } se trouve hors de son dossier

# draft
grammars_library_refused = { $source ->
        [skwir] une bibliothèque du dossier de Skwir
        [tree-sitter] la bibliothèque de la CLI tree-sitter
        [zed] la bibliothèque de Zed
        [helix] la bibliothèque d’Helix
        [neovim] la bibliothèque de Neovim
        [emacs] la bibliothèque d’Emacs
       *[system] la bibliothèque du système
    } ne peut pas être utilisée ({ $why })

# draft
grammars_no_highlights = aucune requête highlights trouvée pour son langage : placez le dépôt de la grammaire dans le dossier des grammaires de Skwir (inutile de le compiler)

# draft
grammars_no_highlights_repository = aucune requête highlights dans son dépôt, ni dans celles du système

# draft
grammars_no_library = aucune bibliothèque : compilez la grammaire (`tree-sitter build`)

# draft
grammars_parser_dir_missing = sa configuration nomme ce dossier d’analyseurs, qui n’existe pas

# draft
grammars_queries_not_lent = aucune requête installée avec elle, et celles { $editor ->
        [zed] de Zed
        [helix] d’Helix
        [emacs] d’Emacs
       *[neovim] de Neovim
    } ne servent pas à la bibliothèque d’un autre : placez le dépôt de la grammaire dans le dossier des grammaires de Skwir (inutile de le compiler)

# draft
grammars_repository_queries_refused = les requêtes de son dépôt ne conviennent pas à { $source ->
        [skwir] une bibliothèque du dossier de Skwir
        [tree-sitter] la bibliothèque de la CLI tree-sitter
        [zed] la bibliothèque de Zed
        [helix] la bibliothèque d’Helix
        [neovim] la bibliothèque de Neovim
        [emacs] la bibliothèque d’Emacs
       *[system] la bibliothèque du système
    } ({ $why }) : ramenez le dépôt à la révision à partir de laquelle sa bibliothèque a été compilée

# draft
grammars_source_label = { $source ->
        [skwir] Skwir
        [tree-sitter] la CLI tree-sitter
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] le système
    }

# draft
grammars_source_short = { $source ->
        [skwir] Dossier de Skwir
        [tree-sitter] CLI tree-sitter
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] Système
    }

# draft
grammars_system_queries_refused = les requêtes du système ne conviennent pas à { $source ->
        [skwir] une bibliothèque du dossier de Skwir
        [tree-sitter] la bibliothèque de la CLI tree-sitter
        [zed] la bibliothèque de Zed
        [helix] la bibliothèque d’Helix
        [neovim] la bibliothèque de Neovim
        [emacs] la bibliothèque d’Emacs
       *[system] la bibliothèque du système
    } ({ $why }) : placez le dépôt de la grammaire, à la révision à partir de laquelle sa bibliothèque a été compilée, dans le dossier des grammaires de Skwir

# draft
grammars_too_deep_cli = un dossier trop profond : la CLI tree-sitter ne lit que les dossiers placés directement dans { $folder } ; ajoutez { $inner } à ses parser-directories, ou créez un lien vers le dépôt dans le dossier des grammaires de Skwir

# draft
grammars_too_deep_skwir = un dossier trop profond : Skwir ne lit que les dossiers placés directement dans le sien ({ $folder }) ; déplacez-y le dépôt ou créez-y un lien vers lui

# draft
highlight_bat_first = bat d’abord

# draft
highlight_block_too_long = un bloc de plus de { $size }

# draft
highlight_default = Par défaut

# draft
highlight_not_found = { $theme } (introuvable)

# draft
highlight_tree_sitter_first = Tree-sitter d’abord

# draft
http_bad_redirect = le serveur a redirigé la requête ailleurs, où elle n’est pas suivie

# draft
http_broke_off = la connexion au serveur a été interrompue

# draft
http_cancelled = le téléchargement a été arrêté

# draft
http_no_route = le réseau n’atteint pas le serveur

# draft
http_not_address = ce n’est pas une adresse

# draft
http_not_secure = aucune connexion sécurisée au serveur n’a pu être établie

# draft
http_proxy_unspoken = le proxy défini est joint en TLS, ce que Skwir ne prend pas en charge

# draft
http_refused = le serveur a refusé la connexion

# draft
http_stalled = le serveur a cessé d’envoyer

# draft
http_status = le serveur a répondu { $status }

# draft
http_stopped = les requêtes se sont arrêtées

# draft
http_timed_out = le serveur n’a pas répondu à temps

# draft
http_too_large = la réponse du serveur est plus grande que prévu

# draft
http_unreachable = le serveur n’a pas pu être joint

# draft
inspection_blocks_notice = { $count ->
        [1] Seul le premier bloc est affiché · Source affiche la suite
        [one] Seul le premier bloc est affiché · Source affiche la suite
       *[other] Seuls les { $count } premiers blocs sont affichés · Source affiche la suite
    }

# draft
inspection_count = { $count }

# draft
inspection_drawing_inflated = Le dessin est trop grand pour être lu

# draft
inspection_drawing_too_large = Le dessin dépasse la limite d’aperçu de { $size }

# draft
inspection_embedded_image_limit = Une image incorporée dépasse la limite d’aperçu de { $size }

# draft
inspection_hex_offset = Décalage

# draft
inspection_image_too_large = L’image incorporée dépasse { $size }

# draft
inspection_lines = { $count ->
        [one] { $count } ligne
       *[other] { $count } lignes
    }

# draft
inspection_not_regular = l’aperçu nécessite un fichier ordinaire

# draft
inspection_read_as = Lu en { $encoding }

# draft
inspection_show_on_map = Afficher sur la carte

# draft
inspection_svg_no_size = L’image SVG n’a pas de taille

# draft
inspection_text_too_large = Le texte dépasse la limite d’aperçu de { $size }

# draft
inspection_xml_doctype = sa déclaration de type de document n’est pas prise en charge

# draft
inspection_xml_entities = ses entités, une fois développées, dépassent { $size }

# draft
inspection_xml_too_deep = ses éléments s’imbriquent sur plus de { $count ->
        [one] { $count } niveau
       *[other] { $count } niveaux
    }

# draft
line_channel_closed = le programme auxiliaire a cessé de lire ses demandes

# draft
line_channel_not_reading = le programme auxiliaire ne lit pas ses demandes

# draft
line_channel_start = lancer { $program }

# draft
math_failed = Les formules ne peuvent pas être composées : { $said }

# draft
math_install = Installez { $program } pour composer les formules

# draft
math_install_nix = Activez { $flag } dans le paquet Nix de Skwir pour composer les formules

# draft
media_control_refused = Le lecteur n’a pas pu le faire : { $why }

# draft
media_controls_busy = commandes vidéo occupées, ou session fermée

# draft
media_frame_slot = réserver la mémoire des images de la vidéo

# draft
media_missing_plugin = Lire ceci demande un greffon GStreamer qui n’est pas installé : { $what }. Les jeux de greffons GStreamer « bad » et « ugly » apportent la plupart des formats.

# draft
media_missing_plugin_carried = Skwir ne peut pas lire ceci : il manque { $what } au GStreamer fourni avec Skwir.

# draft
media_missing_plugin_elsewhere = Lire ceci demande un greffon GStreamer qui n’est pas installé : { $what }. Aucun des jeux de greffons GStreamer installés ici ne l’a.

# draft
media_missing_plugin_full = Lire ceci demande un greffon GStreamer qui n’est pas installé : { $what }. Les jeux de greffons GStreamer « bad » et « ugly » apportent la plupart des formats ; { $package } les installe.

# draft
media_missing_plugin_nix = Lire ceci demande un greffon GStreamer qui n’est pas installé : { $what }. Les jeux de greffons GStreamer « bad » et « ugly » apportent la plupart des formats ; la variante full du paquet Nix de Skwir les contient, ou nommez-les dans gstPlugins.

# draft
media_worker_exited = le programme auxiliaire vidéo s’est arrêté

# draft
media_worker_stopped = le programme auxiliaire vidéo s’est arrêté pendant son démarrage

# draft
media_worker_timed_out = le programme auxiliaire vidéo a mis trop de temps à démarrer

# draft
mime_kind_archives = Archives

# draft
mime_kind_audio = Musique et audio

# draft
mime_kind_documents = Documents

# draft
mime_kind_folders = Dossiers

# draft
mime_kind_fonts = Polices

# draft
mime_kind_images = Images

# draft
mime_kind_presentations = Présentations

# draft
mime_kind_programs = Programmes

# draft
mime_kind_spreadsheets = Classeurs

# draft
mime_kind_text = Texte et code

# draft
mime_kind_videos = Vidéos

# draft
mime_own_age = Fichier chiffré (age)

# draft
mime_own_cryptomator = Coffre-fort Cryptomator

# draft
mime_own_gocryptfs = Coffre-fort gocryptfs

# draft
mime_own_veracrypt = Volume VeraCrypt

# draft
mime_unnamed = Fichier

# draft
mime_unnamed_extension = Fichier { $extension }

# draft
model_failed = Le modèle ne peut pas être dessiné : { $said }

# draft
model_install = Installez { $program } pour dessiner les modèles 3D

# draft
mp4_position = Position

# draft
open_launch_failed = lancer { $program } : { $error }

# draft
open_no_command = aucune commande à lancer

# draft
open_no_terminal = aucun émulateur de terminal trouvé (définissez $TERMINAL)

# draft
open_not_geo = ce n’est pas une position géographique

# draft
open_not_web_or_mail = seuls les liens web et de courriel s’ouvrent d’ici

# draft
open_opener_failed = { $opener } : { $ending }

# draft
open_path_failed = ouvrir { $path } : { $error }

# draft
open_with_package_failed = ouvrir avec { $app } : { $error }

# draft
open_with_package_not_an_application = { $app } n’est pas une application

# draft
open_with_package_not_yet = Ouvrir des fichiers avec un paquet d’application n’est pas encore disponible sous { $system }

# draft
packs_cancelled = le téléchargement du modèle a été arrêté

# draft
packs_fetch_removing = le modèle est en cours de suppression : téléchargez-le une fois sa suppression terminée

# draft
packs_fetch_under_way = le modèle est déjà en cours de téléchargement

# draft
packs_file_altered = { $file } n’est pas le fichier que nomme le modèle

# draft
packs_line_carried = { $task } · { $size } · fourni par le paquet de Skwir

# draft
packs_line_own = { $task } · { $size } · dans votre dossier de données

# draft
packs_line_system = { $task } · { $size } · installé pour tous les utilisateurs de cet ordinateur

# draft
packs_manifest_broken = la description du modèle n’est pas cohérente

# draft
packs_not_own = ce modèle a été installé par le système ou par un paquet, pas par vous

# draft
packs_original_not_static = Skwir ne sait pas réduire la matrice du modèle d’origine

# draft
packs_remove_fetching = le modèle est en cours de téléchargement : supprimez-le une fois son téléchargement terminé

# draft
packs_task_text_embedding = Lit le sens des textes

# draft
packs_task_unknown = Pour une tâche que cette version de Skwir ne connaît pas

# draft
open_terminal_never_ran = le terminal n’a pas exécuté la commande

# draft
places_bitlocker_asks = Windows demande lui-même le mot de passe d’un disque BitLocker : ouvrez le disque

# draft
places_bookmarks_read_only = le fichier des signets est en lecture seule ; modifiez-le là où il est géré

# draft
places_device_gone = { $device } n’est plus là

# draft
places_diskutil_no_mount_point = diskutil n’a pas indiqué où il a monté le volume

# draft
places_diskutil_unrun = diskutil n’a pas pu être lancé : { $error }

# draft
places_drive = { $label } ({ $letter })

# draft
places_image_partitions = Cette image contient des partitions, comme un disque entier : Skwir ne les ouvre pas encore

# draft
places_kept_by_finder = Le Finder garde { $name } dans sa barre latérale : modifiez-le dans le Finder

# draft
places_kept_by_quick_access = L’Explorateur de fichiers nomme et ordonne les dossiers de l’Accès rapide : modifiez { $name } là-bas

# draft
places_local_disk = Disque local ({ $letter })

# draft
places_mount_not_yet = Le montage d’un volume n’est pas encore disponible sous { $system }

# draft
places_no_config_dir = aucun dossier de configuration

# draft
places_no_filesystem = il ne contient aucun système de fichiers que ce système connaît

# draft
places_not_pinned = L’Accès rapide n’a pas épinglé { $name }

# draft
places_not_unpinned = L’Accès rapide n’a pas désépinglé { $name }

# draft
places_passphrase_refused = La phrase secrète n’a pas été acceptée

# draft
places_password_unasked = un mot de passe est nécessaire, et aucun programme n’est lancé pour le demander (un agent d’authentification polkit)

# draft
places_pin_unanswered = L’Accès rapide n’a pas encore répondu : { $name } sera dans les signets dès qu’il l’aura épinglé

# draft
places_root = Racine
    .gender = feminine
    .definite = la Racine
    .de = de la Racine

# draft
places_system_asks_not = Ce système ne demande pas lui-même la phrase secrète d’un volume

# draft
places_udisks_silent = udisks n’a pas répondu à temps

# draft
places_udisks_unreached = udisks n’a pas pu être joint : { $error }

# draft
places_unmount_not_yet = Le démontage d’un volume n’est pas encore disponible sous { $system }

# draft
places_unpin_unanswered = L’Accès rapide n’a pas encore répondu : { $name } quittera les signets dès qu’il l’aura désépinglé

# draft
portals_changed_since = le fichier a été modifié depuis que Skwir l’a écrit, et il est gardé tel quel

# draft
portals_linked = c’est un lien vers { $target }, qu’un autre programme tient : faites le choix là

# draft
portals_no_config_folder = Il n’y a aucun dossier de configuration où écrire ce choix

# draft
portals_not_utf8 = il n’est pas écrit en UTF-8

# draft
preview_changed = le fichier a changé pendant l’aperçu

# draft
preview_changed_converting = le fichier a changé pendant la conversion

# draft
preview_changed_opening = le fichier a changé pendant l’ouverture du document

# draft
preview_install_audio = Installez { $program } et les greffons de lecture de GStreamer pour lire ceci

# draft
preview_install_audio_nix = Activez { $flag } dans le paquet Nix de Skwir pour lire ceci

# draft
preview_install_audio_package = Installez { $package } pour lire ceci

# draft
preview_install_engine = Installez { $program } et sa bibliothèque pour lire les documents avec { $engine }

# draft
preview_install_engine_nix = Activez { $flag } dans le paquet Nix de Skwir pour lire les documents avec { $engine }

# draft
preview_install_engine_package = Installez { $package } pour lire les documents avec { $engine }

# draft
preview_install_video = Installez { $program } et les greffons de lecture de GStreamer pour lire ceci, ou choisissez Images fixes pour Moteur vidéo

# draft
preview_install_video_nix = Activez { $flag } dans le paquet Nix de Skwir pour lire ceci, ou choisissez Images fixes pour Moteur vidéo

# draft
preview_install_video_package = Installez { $package } pour lire ceci, ou choisissez Images fixes pour Moteur vidéo

# draft
preview_no_pages = Le PDF n’a aucune page lisible

# draft
preview_office_no_pdf = LibreOffice n’a produit aucun PDF (le fichier est peut-être chiffré, ou non pris en charge)

# draft
preview_office_not_pdf = la conversion n’a pas produit de PDF

# draft
preview_output_too_large = la sortie de l’aperçu est trop grande

# draft
preview_pdfium_library_missing = La bibliothèque de PDFium n’est pas à { $path }, où les paramètres l’indiquent (Paramètres › Lecture › Documents › Bibliothèque PDFium)

# draft
preview_too_wide = les dimensions de l’aperçu dépassent la limite

# draft
preview_unknown_backend = moteur PDF inconnu ; choisissez auto, pdfium, poppler ou mupdf

# draft
print_accept = Imprimer

# draft
print_dialog_ended = la boîte de dialogue d’impression s’est terminée ({ $code })

# draft
print_dialog_pages = les pages { $ranges } de la boîte de dialogue d’impression : { $refused }

# draft
print_dialog_stopped = la boîte de dialogue d’impression s’est arrêtée

# draft
print_job_empty_pdf = le programme auxiliaire d’impression a écrit un PDF vide

# draft
print_job_failed = Le PDF n’a pas pu être créé ({ $status }) : { $said }

# draft
print_job_install = Installez { $program } pour imprimer

# draft
print_job_lines_cut = { $count ->
        [1] Seule la première ligne est imprimée
        [one] Seule la première ligne est imprimée
       *[other] Seules les { $count } premières lignes sont imprimées
    }

# draft
print_job_no_pdf = le programme auxiliaire d’impression n’a écrit aucun PDF

# draft
print_job_silent = le programme auxiliaire d’impression n’a rien dit

# draft
print_job_unwritten = { $path } n’a pas pu être écrit

# draft
print_needs_pdfium = l’impression nécessite PDFium, qui est absent

# draft
print_no_dialog = ce bureau n’affiche aucune boîte de dialogue d’impression (son portail d’impression : { $error })

# draft
print_no_token = la boîte de dialogue d’impression n’a renvoyé aucun jeton

# draft
print_not_taken = le service d’impression du bureau ne l’a pas pris en charge ({ $code })

# draft
print_not_yet = L’impression n’est pas encore disponible sous { $system }

# draft
print_portal_silent = le portail d’impression ne répond plus

# draft
print_portal_stopped = le portail d’impression s’est arrêté

# draft
print_portal_unheard = le portail d’impression ne peut pas être écouté

# draft
print_refused = l’imprimante l’a refusé : { $error }

# draft
print_settings_short = les paramètres de l’imprimante sont incomplets

# draft
process_crashed = le programme a planté ({ $signal })

# draft
process_ended_by_signal = le programme a été arrêté par le signal { $signal }

# draft
process_ended_saying = { $ending } : { $errors }

# draft
process_ended_status = le programme s’est terminé avec le code de sortie { $status }

# draft
process_failed = { $program } a échoué ({ $status }) : { $said }

# draft
process_interpreter_cannot_start = sa première ligne désigne { $interpreter } pour l’exécuter, qui ne peut pas démarrer : { $why }

# draft
process_interpreter_missing = sa première ligne désigne { $interpreter } pour l’exécuter, qui est introuvable

# draft
process_interpreter_windows_lines = ses lignes se terminent comme sous Windows, si bien que le système cherche { $interpreter } suivi d’un retour chariot

# draft
process_loader_missing = il a été compilé pour un système qui a { $loader }, ce que celui-ci n’a pas

# draft
process_not_installed = { $program } n’est pas installé

# draft
process_older_build = { $error }. { $program } provient d’une version plus ancienne de Skwir, ce qui en est peut-être la cause : recompilez-le ou réinstallez-le

# draft
process_other_build = { $error }. { $program } provient d’une autre version de Skwir ({ $theirs } ; Skwir est en { $ours }), ce qui en est peut-être la cause : recompilez-le ou réinstallez-le

# draft
process_secret_descriptor_not_yet = Donner une phrase de passe à { $program } n’est pas encore disponible sous { $system }

# draft
process_stalled_minutes = { $program } a été arrêté : il n’a rien dit de sa progression pendant { $count ->
        [one] { $count } minute
       *[other] { $count } minutes
    }

# draft
process_stalled_seconds = { $program } a été arrêté : il n’a rien dit de sa progression pendant { $count ->
        [one] { $count } seconde
       *[other] { $count } secondes
    }

# draft
process_start = lancer { $program }

# draft
process_timed_out = { $program } a dépassé le délai imparti

# draft
process_too_much_input = { $program } : entrée trop grande

# draft
process_too_much_output = { $program } : sortie excessive

# draft
process_updated_build = { $error }. Skwir a été mis à jour en { $version } pendant qu’il était ouvert : redémarrez-le pour terminer la mise à jour

# draft
recent_read_only = La liste des fichiers récemment utilisés est en lecture seule ; modifiez-la là où elle est gérée

# draft
rich_preview_page_no_size = la page n’a pas de taille

# draft
rich_preview_stylesheet_limit = Une feuille de style dépasse la limite d’aperçu de { $size }

# draft
sandbox_converter_not_yet = Lancer un convertisseur à l’écart de vos fichiers n’est pas encore disponible sous { $system }

# draft
sandbox_needs_bubblewrap = Ceci nécessite bubblewrap, pour s’exécuter à l’écart de vos fichiers

# draft
sandbox_needs_sandbox = Ceci nécessite le bac à sable du système, pour s’exécuter à l’écart de vos fichiers

# draft
sandbox_plugin_not_yet = Lancer le programme d’un module à l’écart de vos fichiers n’est pas encore disponible sous { $system }

# draft
secrets_no_keyring = Aucun trousseau n’a répondu : { $error }

# draft
secrets_not_text = Le secret du trousseau n’est pas du texte

# draft
secrets_unsupported = Aucun trousseau n’est encore pris en charge sur ce système

# draft
shares_login_refused = le serveur a refusé l’identification

# draft
shares_netfs_not_yet = Le montage d’un partage par NetFS n’est pas encore disponible sous { $system }

# draft
shares_no_address = { $address } n’est pas une adresse que le système sait lire

# draft
shares_no_mount_point = NetFS n’a indiqué aucun point de montage

# draft
shares_windows_not_yet = Un partage Windows n’est pas encore disponible sous { $system }

# draft
shell_environment_failed = { $shell } s’est terminé avec { $status }

# draft
shrink_copy_unread = la copie du programme auxiliaire de réduction n’a pas pu être lue

# draft
shrink_empty_copy = le programme auxiliaire de réduction a écrit une copie vide

# draft
shrink_failed = Aucune copie allégée n’a pu être faite ({ $status }) : { $said }

# draft
shrink_gone = { $path } n’est plus là

# draft
shrink_install = Installez { $program } pour faire des copies allégées

# draft
shrink_no_copy = le programme auxiliaire de réduction n’a écrit aucune copie

# draft
shrink_no_smaller = le programme auxiliaire de réduction a écrit une copie qui n’est pas plus petite que le fichier

# draft
shrink_silent = le programme auxiliaire de réduction n’a rien dit

# draft
shrink_unread = { $path } n’a pas pu être lu

# draft
shrink_unwritten = { $path } n’a pas pu être écrit

# draft
tree_sitter_ended = le programme auxiliaire tree-sitter s’est arrêté

# draft
tree_sitter_ended_why = le programme auxiliaire tree-sitter s’est arrêté : { $why }

# draft
tree_sitter_exited = le programme auxiliaire tree-sitter s’est arrêté de façon inattendue

# draft
tree_sitter_install = Installez { $program } pour colorer le code avec les grammaires tree-sitter

# draft
tree_sitter_no_answer = le programme auxiliaire tree-sitter n’a pas répondu en { $count ->
        [one] { $count } seconde
       *[other] { $count } secondes
    }

# draft
tree_sitter_not_started = le programme auxiliaire tree-sitter n’a pas démarré en { $count ->
        [one] { $count } seconde
       *[other] { $count } secondes
    }

# draft
tree_sitter_timed_out = le programme auxiliaire tree-sitter a dépassé le délai imparti

# draft
tree_sitter_too_large = le texte dépasse { $size }

# draft
tree_sitter_too_many = les grammaires trouvées sont plus nombreuses que le programme auxiliaire tree-sitter n’en reçoit à la fois

# draft
windows_no_user = Windows n’indique pas qui est l’utilisateur

# draft
windows_unlock_silent = la boîte de dialogue de déverrouillage de Windows n’a pas répondu

# draft
windows_unlock_unopened = la boîte de dialogue de déverrouillage de Windows n’a pas pu s’ouvrir : { $error }

# draft
service_entry_not_text = { $part } n’est pas un texte que lit un gestionnaire de services

# draft
service_entry_control_character = { $part } contient un caractère qu’un gestionnaire de services ne lit pas

# draft
service_entry_no_config = il n’y a pas de dossier de configuration

# draft
service_entry_no_home = il n’y a pas de dossier personnel

# draft
service_entry_no_schtasks = schtasks, du Planificateur de tâches, est absent

# draft
service_entry_ended = il s’est terminé ({ $status })

# draft
service_entry_journal = { $error } (journalctl --user -u { $unit } dit pourquoi)

# draft
service_entry_no_user = Windows ne dit pas qui est l’utilisateur (USERNAME)

# draft
service_entry_no_systemd = systemd est absent (pas de systemctl)

# draft
service_entry_not_yet = Le lancement d’un programme par le gestionnaire de services du système n’est pas encore disponible sous { $system }

# draft
service_entry_read_only = { $file } est en lecture seule ; modifiez-le là où il est géré

# draft
recent_list_unread = La liste des fichiers récents du bureau n’a pas pu être lue : { $error }

# draft
recent_list_unreadable = La liste des fichiers récents du bureau n’est pas lisible par Skwir

# draft
recent_spotlight_refused = Spotlight a refusé de lister les fichiers récents

# draft
recent_spotlight_slow = Spotlight n’a pas répondu à temps : les fichiers récents n’ont pas pu être listés

# draft
recent_windows_no_folder = Windows n’a pas indiqué où se trouve son dossier des éléments récents

# draft
recent_windows_unread = Le dossier des éléments récents de Windows n’a pas pu être lu : { $error }

# draft
open_not_launcher = ce n’est pas l’adresse d’un lanceur de jeux
