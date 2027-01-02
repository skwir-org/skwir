# French catalog of skwir-ui, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
about_close = Fermer

# draft
about_copied = Version de Skwir et détails du système copiés

# draft
about_copy_details = Copier les détails

# draft
about_debug_build = { $version } (compilation de débogage)

# draft
about_detail = { $label } : { $value }

# draft
about_display = Affichage

# draft
about_display_forced = { $display }, échelle { $scale }, GPUI_X11_SCALE_FACTOR={ $forced }

# draft
about_display_is = { $display }, échelle { $scale }

# draft
about_graphics = Graphismes

# draft
about_graphics_software = { $graphics } (rendu par le processeur)

# draft
about_language = Langue

# draft
about_language_draft = { $languages } ({ $draft } : un brouillon, pas encore entièrement relu) ; nombres { $numbers }, dates { $dates }

# draft
about_language_is = { $languages } ; nombres { $numbers }, dates { $dates }

# draft
about_licences = Licences

# draft
about_named = À propos de Skwir

# draft
about_source = Code source

# draft
about_summary = Un gestionnaire de fichiers augmenté, pour les humains et les agents.

# draft
about_system = Système

# draft
about_text = { $font } { $px } px ({ $pt } pt) { $source } ; tailles : interface { $interface }, fichiers { $files }, lecture { $reading }, code { $code }

# draft
about_text_from = d’après { $desktop }

# draft
about_text_label = Texte

# draft
about_text_own_size = taille propre à Skwir

# draft
about_text_scaled = { $font } { $px } px ({ $pt } pt) { $source }, mise à l’échelle du texte { $scaling } ; tailles : interface { $interface }, fichiers { $files }, lecture { $reading }, code { $code }

# draft
about_version = Version { $version } · { $licence }

# draft
about_website = Site web

# draft
activity_actions = { $count ->
        [one] { $count } opération
       *[other] { $count } opérations
    }

# draft
activity_announced = { $title } · { $doing }

# draft
activity_announced_heard = Action démarrée : { $title }

# draft
activity_announced_waiting = { $what } · { $why }

# draft
activity_announced_waiting_heard = { $what } : { $why }

# draft
activity_announced_waits_turn = { $what } · attend son tour

# draft
activity_at_left = { $percent } · { $left }

# draft
activity_cancel = Annuler

# draft
activity_cancel_all = Tout annuler

# draft
activity_cancel_all_tip = { $count ->
        [1] Annuler l’opération
        [one] Annuler { $count } opération
       *[other] Annuler les { $count } opérations
    }

# draft
activity_cancel_waiting = Annuler ces actions

# draft
activity_card_getting_ready = Préparation, { $amount }

# draft
activity_card_going_on = Reprise, { $amount }

# draft
activity_card_paused = En pause à { $amount }

# draft
activity_card_sending = { $sending }, { $amount }

# draft
activity_card_stopping = S’arrête à { $amount }

# draft
activity_dismiss = Écarter

# draft
activity_earlier = Plus tôt

# draft
activity_earlier_count = Plus tôt ({ $count })

# draft
activity_fold = Replier dans la barre d’état

# draft
activity_fold_tip = Replier Activité dans la barre d’état

# draft
activity_getting_ready = préparation…

# draft
activity_getting_ready_opening = Préparation…

# draft
activity_how_waiting = { $how } · { $count } en attente

# draft
activity_into = Vers { $folders }

# draft
activity_into_more = { $count ->
        [one] { $count } autre dossier
       *[other] { $count } autres dossiers
    }

# draft
activity_left_waiting = { $left } · { $count } en attente

# draft
activity_name = Activité

# draft
activity_next = { $what } · { $why }

# draft
activity_nothing_under_way = Rien en cours. Ce qui a été fait se trouve dans l’historique des annulations.

# draft
activity_pause = Suspendre

# draft
activity_pause_all = Tout suspendre

# draft
activity_paused_at = en pause à { $percent }

# draft
activity_paused_at_opening = En pause à { $percent }

# draft
activity_percent = { $percent } %

# draft
activity_queue = { $at } sur { $of }

# draft
activity_queue_how = { $queue } · { $how }

# draft
activity_resume = Reprendre

# draft
activity_resume_all = Tout reprendre

# draft
activity_retry = Réessayer

# draft
activity_spell_at = { $at } sur { $of } · { $percent }

# draft
activity_spell_label = { $at ->
        [one] { $at } opération sur { $of }
       *[other] { $at } opérations sur { $of }
    }

# draft
activity_stopped = Arrêtée

# draft
activity_stopped_heading = Arrêtées

# draft
activity_stopped_title = { $title } : arrêté

# draft
activity_stopping = arrêt en cours…

# draft
activity_stopping_button = Arrêt…

# draft
activity_stopping_opening = Arrêt en cours…

# draft
activity_strip_label = Activité : { $said }

# draft
activity_waiting_count = { $count } en attente

# draft
activity_waiting_heading = En attente

# draft
activity_waiting_list = En attente

# draft
activity_waiting_not_counted = En attente · { $count ->
        [one] { $count } action rapide non comptée
       *[other] { $count } actions rapides non comptées
    }

# draft
activity_what_how = { $what } · { $how }

# draft
activity_what_queue_how = { $what } · { $queue } · { $how }

# draft
activity_working = en cours…

# draft
activity_working_opening = En cours…

# draft
address_a_to_z = De A à Z

# draft
address_a_to_z_said = de A à Z

# draft
address_about = À propos de Skwir

# draft
address_above = Au-dessus { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
address_at_the_bottom = En bas

# draft
address_auto = Auto

# draft
address_back_tip = Précédent · maintenez ou faites un clic droit pour l’historique

# draft
address_buttons = Boutons…

# draft
address_buttons_tip = Choisir les boutons à côté de l’adresse : quelles vues en ont un, et si Dossier parent suit Précédent et Suivant

# draft
address_caption_accessed = Afficher la date de consultation sous le nom de chaque case

# draft
address_caption_created = Afficher la date de création sous le nom de chaque case

# draft
address_caption_deleted = Afficher la date de suppression sous le nom de chaque case

# draft
address_caption_dimensions = Afficher les dimensions sous le nom de chaque case

# draft
address_caption_duration = Afficher la durée sous le nom de chaque case

# draft
address_caption_extension = Afficher l’extension sous le nom de chaque case

# draft
address_caption_folder = Afficher le dossier sous le nom de chaque case

# draft
address_caption_kind = Afficher le genre sous le nom de chaque case

# draft
address_caption_matched = Indique si chaque vignette dit sous son nom où les mots d’une recherche y ont été trouvés

# draft
address_caption_modified = Afficher la date de modification sous le nom de chaque case

# draft
address_caption_name = Afficher le nom de chaque case

# draft
address_caption_owner = Afficher le propriétaire sous le nom de chaque case

# draft
address_caption_rating = Afficher la note sous le nom de chaque case

# draft
address_caption_size = Afficher la taille sous le nom de chaque case

# draft
address_caption_tags = Afficher les étiquettes sous le nom de chaque case

# draft
address_caption_taken = Afficher la date de prise de vue sous le nom de chaque case

# draft
address_caption_type = Afficher le type sous le nom de chaque case

# draft
address_caption_vcs = Afficher l’état Git sous le nom de chaque case

# draft
address_changes_first = Modifications d’abord

# draft
address_changes_first_said = modifications d’abord

# draft
address_changes_last = Modifications en dernier

# draft
address_changes_last_said = modifications en dernier

# draft
address_collapse_all = Tout replier

# draft
address_collapse_all_tip = Refermer tous les dossiers ouverts sur place

# draft
address_companions = Fichiers annexes

# draft
address_companions_tip = Lister aussi les fichiers qui gardent les annotations d’un autre fichier à côté de lui (les fichiers ._ d’un Mac, les fichiers annexes)

# draft
address_default_buttons = Boutons par défaut

# draft
address_default_buttons_tip = Revenir aux boutons d’origine de Skwir

# draft
address_default_levels = Niveaux par défaut

# draft
address_default_size = Taille par défaut

# draft
address_direction = Sens

# draft
address_earliest_pages = premières pages

# draft
address_earliest_pages_first = Premières pages d’abord

# draft
address_edit_search = Modifier cette recherche

# draft
address_fewer_levels = Moins de niveaux (ou Ctrl et la molette)

# draft
address_folders_above = Dossiers au-dessus { GENDER($folder) ->
        [masculine] { FORM($folder, case: "de") }
        [feminine] { FORM($folder, case: "de") }
       *[other] de { $folder }
    }

# draft
address_folders_first = Dossiers en premier

# draft
address_folders_first_tip = Lister les dossiers avant les fichiers : dans ce dossier là où il mémorise son ordre, sinon dans chaque dossier ; désactivé, les trier ensemble

# draft
address_grid_pack_folders = Afficher côte à côte les petits groupes de dossiers

# draft
address_grid_pack_folders_tip = Laisser les petits groupes partager une rangée quand les fichiers sont groupés par dossier

# draft
address_hidden_go_tip = Où sont listés les fichiers et dossiers cachés, quel que soit le tri : dans ce dossier là où il mémorise son ordre, sinon dans chaque dossier

# draft
address_forward_tip = Suivant · maintenez ou faites un clic droit pour l’historique

# draft
address_grid_fill = Remplir les vignettes

# draft
address_grid_fill_tip = Recadrer les vignettes de la grille pour qu’elles remplissent leur case

# draft
address_group_by = Regrouper par { $key }

# draft
address_group_by_menu = Regrouper par

# draft
address_hidden_go_menu = Place des fichiers cachés

# draft
address_group_none = Aucun

# draft
address_group_none_tip = Ne pas regrouper

# draft
address_group_same = Comme le tri

# draft
address_group_same_tip = Regrouper selon le critère du tri, dans son sens

# draft
address_hidden = Fichiers cachés

# draft
address_hidden_tip = Afficher les fichiers cachés

# draft
address_highest = mieux notés

# draft
address_highest_first = Mieux notés d’abord

# draft
address_in = Dans { FORM($place, case: "definite") }

# draft
address_larger = Plus grand (ou Ctrl et la molette)

# draft
address_largest = plus grands

# draft
address_largest_first = Plus grands d’abord

# draft
address_latest_pages = dernières pages

# draft
address_latest_pages_first = Dernières pages d’abord

# draft
address_layout_member = Fichier d’une archive

# draft
address_layout_preview = Aperçu

# draft
address_layout_split = Vue divisée

# draft
address_least_relevant = moins pertinents

# draft
address_least_relevant_first = Moins pertinents d’abord

# draft
address_levels = Niveaux

# draft
address_longest = plus longs

# draft
address_longest_first = Plus longs d’abord

# draft
address_lowest = moins bien notés

# draft
address_lowest_first = Moins bien notés d’abord

# draft
address_member_auto = Automatique : sous les fichiers de l’archive tant que l’aperçu est à droite, à leur droite tant qu’il est en bas

# draft
address_more = Plus

# draft
address_more_levels = Plus de niveaux (ou Ctrl et la molette)

# draft
address_most_relevant = plus pertinents

# draft
address_most_relevant_first = Plus pertinents d’abord

# draft
address_navigation_buttons = Boutons de navigation

# draft
address_new_tab = Nouvel onglet

# draft
address_new_window = Nouvelle fenêtre

# draft
address_newest = plus récents

# draft
address_newest_first = Plus récents d’abord

# draft
address_oldest = plus anciens

# draft
address_oldest_first = Plus anciens d’abord

# draft
address_on_the_right = À droite

# draft
address_one_above = L’un au-dessus de l’autre

# draft
address_palette = Palette de commandes…

# draft
address_palette_tip = Palette de commandes

# draft
address_panel_pin = Ancrer le panneau à côté des fichiers

# draft
address_panes_auto = Automatique : l’un au-dessus de l’autre tant que la fenêtre est plus haute que large, sinon côte à côte

# draft
address_path = Chemin

# draft
address_preview = Aperçu

# draft
address_preview_auto = Automatique : en bas tant que la fenêtre est plus haute que large, sinon à droite

# draft
address_preview_floats = Aperçu par-dessus les fichiers

# draft
address_properties = Propriétés

# draft
address_quick_filters = Filtres rapides

# draft
address_quick_filters_tip = Proposer, au-dessus des fichiers de ce panneau, leurs genres, années et étiquettes, chacun avec son nombre de fichiers, pour n’afficher que ceux-là jusqu’à ce que vous retiriez le filtre

# draft
address_quit = Quitter

# draft
address_quit_tip = Quitter Skwir

# draft
address_redo = Rétablir

# draft
address_redo_plan = Rétablir : { $plan }

# draft
address_remember_folder = Mémoriser pour ce dossier

# draft
address_remember_folder_dialog_tip = Afficher ce dossier dans l’ordre réglé ci-dessus partout où une fenêtre qui répond à la boîte de dialogue d’un autre programme l’affiche, quoi que retiennent vos propres fenêtres (dans cette vue là où le panneau affiche la liste ou la grille), indépendamment du tri du panneau ; désactivé, il suit celui du panneau

# draft
address_remember_folder_tip = Afficher ce dossier dans l’ordre réglé ci-dessus partout où vos fenêtres l’affichent (dans cette vue là où le panneau affiche la liste ou la grille), indépendamment du tri du panneau ; désactivé, il suit celui du panneau

# draft
address_remember_place = Mémoriser pour cet emplacement

# draft
address_remember_place_dialog_tip = Afficher cet emplacement dans l’ordre réglé ci-dessus partout où une fenêtre qui répond à la boîte de dialogue d’un autre programme l’affiche, quoi que retiennent vos propres fenêtres (dans cette vue là où le panneau affiche la liste ou la grille), indépendamment du tri du panneau ; désactivé, il suit celui du panneau

# draft
address_remember_place_tip = Afficher cet emplacement dans l’ordre réglé ci-dessus partout où vos fenêtres l’affichent (dans cette vue là où le panneau affiche la liste ou la grille), indépendamment du tri du panneau ; désactivé, il suit celui du panneau

# draft
address_remember_search_tip = L’ordre d’une recherche n’est pas mémorisé : une recherche, ce sont ses termes

# draft
address_remove_kept = Retirer de la barre latérale

# draft
address_search_folder = Rechercher dans ce dossier et ses sous-dossiers

# draft
address_search_place = Rechercher dans { FORM($place, case: "definite") }

# draft
address_settings = Paramètres…

# draft
address_settings_tip = Paramètres

# draft
address_shortcuts = Raccourcis…

# draft
address_shortcuts_tip = Raccourcis disponibles ici

# draft
address_shortest = plus courts

# draft
address_shortest_first = Plus courts d’abord

# draft
address_side_by_side = Côte à côte

# draft
address_sidebar = Barre latérale

# draft
address_sidebar_floats = Barre latérale par-dessus les fichiers

# draft
address_sidebar_pin = Ancrer la barre latérale à côté des fichiers

# draft
address_size = Taille

# draft
address_smaller = Plus petit (ou Ctrl et la molette)

# draft
address_smallest = plus petits

# draft
address_smallest_first = Plus petits d’abord

# draft
address_sort_by = Trier par { $key }

# draft
address_sort_by_menu = Trier par

# draft
address_sort_said = { $key }, { $direction }

# draft
address_split = Diviser

# draft
address_terminal = Terminal

# draft
address_timeline = Chronologie

# draft
address_timeline_tip = Afficher sous les fichiers de ce panneau quand ils ont changé, une barre par jour, semaine, mois ou année ; une barre pressée n’affiche que ses fichiers

# draft
address_under_names_menu = Sous les noms

# draft
address_under_names_none = Rien

# draft
address_under_names_shown = { $captions }

# draft
address_undo = Annuler

# draft
address_undo_history = Historique des annulations…

# draft
address_undo_history_tip = Historique des annulations

# draft
address_undo_once_ended = Annuler : { $plan } (une fois l’action terminée)

# draft
address_undo_plan = Annuler : { $plan }

# draft
address_up_button = Dossier parent

# draft
address_up_button_tip = Placer Dossier parent après Précédent et Suivant : il mène au dossier qui contient celui-ci, comme Alt+Haut

# draft
address_up_tip = Remonter d’un niveau

# draft
address_view_button_tip = Donner un bouton à la vue { $view }

# draft
address_view_buttons = Boutons de vue

# draft
address_view_buttons_tip = Donner un bouton à chaque vue à côté de l’adresse ; désactivé, un seul bouton, celui de la vue affichée, ouvre le menu Affichage

# draft
address_view_menu = Tri, fichiers cachés et zoom

# draft
address_view_menu_of = Vue { $view }, tri, fichiers cachés et zoom

# draft
address_view_menu_views = Vues, tri, fichiers cachés et zoom

# draft
address_views = Vues

# draft
address_z_to_a = De Z à A

# draft
address_z_to_a_said = de Z à A

# draft
address_zoom_default = Par défaut

# draft
bytes_forward_only = La vue hexadécimale ne cherche que vers l’avant

# draft
bytes_no_view = aucune vue des octets

# draft
bytes_offset_refused = Saisissez un décalage décimal ou hexadécimal

# draft
choose_choices = Choix

# draft
choose_empty = Rien à choisir

# draft
choose_needs = { $command } a besoin de choix ou d’une source

# draft
choose_nothing = rien à choisir

# draft
choose_placeholder = Tapez pour filtrer

# draft
choose_unreadable = choix illisibles

# draft
chooser_accept_folder = Sélectionner

# draft
chooser_accept_folders = { $count ->
        [one] Sélectionner { $count } dossier
       *[other] Sélectionner { $count } dossiers
    }

# draft
chooser_accept_open = Ouvrir

# draft
chooser_accept_open_files = { $count ->
        [one] Ouvrir { $count } fichier
       *[other] Ouvrir { $count } fichiers
    }

# draft
chooser_accept_save = Enregistrer

# draft
chooser_accept_save_files = { $count ->
        [one] Enregistrer { $count } fichier
       *[other] Enregistrer { $count } fichiers
    }

# draft
chooser_all_files = Tous les fichiers

# draft
chooser_cancel = Annuler

# draft
chooser_choose_file = Choisissez d’abord un fichier

# draft
chooser_choose_folder = Choisissez d’abord un dossier

# draft
chooser_filter = Fichiers affichés

# draft
chooser_folder_forgotten = { $folder } retiré des Dossiers récents

# draft
chooser_folder_put_back = { $folder } remis dans les Dossiers récents

# draft
chooser_folder_taken = Il y a un dossier nommé { $name } dans { $folder } : choisissez un autre dossier où enregistrer

# draft
chooser_folders_cleared = Dossiers récents effacés

# draft
chooser_folders_put_back = Dossiers récents remis

# draft
chooser_name = Nom

# draft
chooser_name_placeholder = Nom du fichier

# draft
chooser_no_folder = Le dossier { $folder } n’existe pas

# draft
chooser_no_window_folder = Aucune de vos fenêtres n’affiche de dossier où aller

# draft
chooser_not_given = Impossible de choisir les fichiers { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
chooser_replace = Remplacer { $name } ? Un fichier de ce nom se trouve déjà dans { $folder }.

# draft
chooser_replace_several = { $count ->
        [one] Remplacer le fichier du même nom qui se trouve déjà dans { $folder } ?
       *[other] Remplacer les { $count } fichiers des mêmes noms qui se trouvent déjà dans { $folder } ?
    }

# draft
chooser_save_in_folder = Allez dans un dossier où enregistrer

# draft
chooser_title_folder = Choisir un dossier

# draft
chooser_title_open = Ouvrir

# draft
chooser_title_save = Enregistrer

# draft
chooser_type_name = Saisissez le nom sous lequel enregistrer

# draft
clashes_cancel = Annuler

# draft
clashes_copy = Copier

# draft
clashes_files_and_folders_for_all = Tous les fichiers et dossiers

# draft
clashes_files_for_all = Tous les fichiers

# draft
clashes_folders_for_all = Tous les dossiers

# draft
clashes_folders_onto_folders_for_all = Tous les dossiers sur des dossiers

# draft
clashes_for_good = { $folder } est dans un dossier réseau, qui n’a pas de corbeille : ce qui y est remplacé est supprimé définitivement.

# draft
clashes_keep_both = Garder les deux


# draft
clashes_kept_as = → { $name }

# draft
clashes_kept_as_field = →

# draft
clashes_keys_naming = ↑↓ une ligne, ←→ son choix, F2 le nom gardé · Entrée pour continuer, Échap pour annuler

# draft
clashes_link = Créer les liens

# draft
clashes_merge = Fusionner

# draft
clashes_more_waiting = { $count ->
        [one] { $count } autre en attente
       *[other] { $count } autres en attente
    }

# draft
clashes_move = Déplacer

# draft
clashes_name_label = Gardé sous le nom

# draft
clashes_name_taken = { $name } y est déjà pris

# draft
clashes_named = Noms déjà pris

# draft
clashes_nothing_copied = Rien n’est copié tant que vous n’avez pas choisi.

# draft
clashes_nothing_linked = Aucun lien n’est créé tant que vous n’avez pas choisi.

# draft
clashes_nothing_moved = Rien n’est déplacé tant que vous n’avez pas choisi.

# draft
clashes_replace = Remplacer

# draft
clashes_replace_if_newer = Remplacer si plus récent

# draft
clashes_side_file = fichier

# draft
clashes_side_file_at = fichier, { $time }

# draft
clashes_side_folder = dossier

# draft
clashes_side_folder_at = dossier, { $time }

# draft
clashes_side_size = { $size }

# draft
clashes_side_size_at = { $size }, { $time }

# draft
clashes_sides = Le vôtre : { $yours } — Déjà là : { $theirs }

# draft
clashes_sides_theirs_newer = Le vôtre : { $yours } — Déjà là : { $theirs } · plus récent

# draft
clashes_sides_yours_newer = Le vôtre : { $yours } · plus récent — Déjà là : { $theirs }

# draft
clashes_skip = Ignorer

# draft
clashes_title = { $count ->
        [one] { $count } nom déjà pris dans { $folder }
       *[other] { $count } noms déjà pris dans { $folder }
    }

# draft
clipboard_unread = Le presse-papiers n’a pas pu être lu : réessayez

# draft
clipboard_all_gone = Les éléments copiés n’existent plus

# draft
clipboard_nothing_to_paste = Rien à coller

# draft
clipboard_some_gone = { $count ->
        [one] { $count } élément copié n’existe plus
       *[other] { $count } éléments copiés n’existent plus
    }

# draft
clipboard_unreachable = { $count ->
        [one] Le presse-papiers contient { $count } élément { $scheme } que Skwir ne peut pas atteindre
       *[other] Le presse-papiers contient { $count } éléments { $scheme } que Skwir ne peut pas atteindre
    }

# draft
clipboard_unreachable_remote = { $count ->
        [one] Le presse-papiers contient { $count } élément distant que Skwir ne peut pas atteindre
       *[other] Le presse-papiers contient { $count } éléments distants que Skwir ne peut pas atteindre
    }

# draft
code_preview_folded = … { $count ->
        [one] { $count } ligne
       *[other] { $count } lignes
    }

# draft
commands_about = À propos de Skwir

# draft
commands_about_description = Afficher la version et la licence de Skwir, et ce sur quoi il fonctionne

# draft
commands_accept = Confirmer

# draft
commands_accept_description = Répondre oui à la question posée

# draft
commands_activity = Activité

# draft
commands_activity_cancel_all = Annuler toutes les opérations

# draft
commands_activity_cancel_all_description = Annuler chaque opération en cours et chacune de celles qui attendent leur tour : ce que chacune a fait reste en place, annulable, et ce qu’elle a laissé à moitié fait est défait

# draft
commands_activity_description = Ouvrir Activité au-dessus de son bandeau dans la barre d’état, en lui donnant le clavier, ou la replier une fois qu’elle a le clavier : ce qui s’exécute, avec Suspendre et Annuler, ce qui attend, et ce qui s’est terminé pendant cette session sans que l’historique des annulations le garde (ce qui a échoué, a été annulé ou ne peut pas être annulé, et les réponses qui ne viennent d’aucune opération), avec Réessayer ou Annuler. Elle reste ouverte jusqu’à ce que vous la repliiez, et s’ouvre d’elle-même dès qu’une opération demandée dans la fenêtre dure (Ouvrir Activité après, 1,5 s par défaut) (ADR-114)

# draft
commands_activity_earlier = Afficher Plus tôt dans Activité

# draft
commands_activity_earlier_description = Déplier Plus tôt au bas d’Activité, ou le replier : ce qui s’est terminé pendant cette session et que l’historique des annulations ne garde pas

# draft
commands_activity_pause_all = Suspendre toutes les opérations

# draft
commands_activity_pause_all_description = Suspendre chaque opération en cours, ou les reprendre toutes une fois qu’elles sont toutes suspendues ; ce qui attend continue d’attendre

# draft
commands_agent_copies = pour un agent, { $command } copie par ui.preview_copy, qui demande d’abord à l’utilisateur

# draft
commands_agent_follows_label = pour un agent, { $command } suit un lien par sa cible (`link`), pas par un repère tapé

# draft
commands_agent_opens_address = pour un agent, { $command } ouvre une adresse par ui.open_url, qui demande d’abord à l’utilisateur

# draft
commands_ask = Demander une ligne de texte

# draft
commands_ask_description = Demander une ligne de texte à l’utilisateur et exécuter une commande avec celle-ci

# draft
commands_choose = Demander un choix

# draft
commands_choose_description = Demander à l’utilisateur de choisir parmi des choix donnés, ou listés par une commande, et exécuter celui qui est choisi

# draft
commands_choose_option = Cocher ou décocher l’option

# draft
commands_choose_option_description = Cocher ou décocher l’option du choix (Toujours utiliser pour…)

# draft
commands_chooser_accept = Répondre à la boîte de dialogue

# draft
commands_chooser_accept_description = Dans une fenêtre qui répond à la boîte de dialogue Ouvrir ou Enregistrer d’un autre programme : choisir ce qui est sélectionné, ou le nom saisi dans le dossier affiché, comme le programme l’a demandé

# draft
commands_chooser_cancel = Annuler la boîte de dialogue

# draft
commands_chooser_cancel_description = Dans une fenêtre qui répond à la boîte de dialogue Ouvrir ou Enregistrer d’un autre programme : ne rien choisir, et fermer la fenêtre

# draft
commands_chooser_choice = Régler un choix de la boîte de dialogue

# draft
commands_chooser_choice_description = Dans une fenêtre qui répond à la boîte de dialogue d’un autre programme : régler son choix `id` sur `value`, true ou false pour un interrupteur, l’id d’une option pour une liste

# draft
commands_chooser_clear_folders = Effacer les Dossiers récents

# draft
commands_chooser_filter = Afficher les fichiers d’un filtre

# draft
commands_chooser_filter_description = Dans une fenêtre qui répond à la boîte de dialogue d’un autre programme : afficher les fichiers du filtre `index` du programme (à partir de 0), ou tous les fichiers sans lui

# draft
commands_chooser_forget_folders = Oublier où le programme a choisi

# draft
commands_chooser_forget_folders_description = Dans une fenêtre qui répond à la boîte de dialogue d’un autre programme : retirer `folder` des dossiers où ce programme a choisi en dernier, ou tous sans lui (s’il n’en reste aucun, sa prochaine boîte de dialogue s’ouvre comme celle d’un programme qui n’a choisi nulle part) ; avec `restore`, remettre les dossiers donnés, du plus récent au plus ancien, et le moment où il a choisi pour la dernière fois (`used`), comme le fait l’annulation du retrait de `folder` (ou de tous), Rétablir les retirant de nouveau ; `undo` indique qu’il s’agit d’une annulation, dont le message offre Rétablir

# draft
commands_chooser_last_window = Aller au dossier de la dernière fenêtre

# draft
commands_chooser_last_window_description = Dans une fenêtre qui répond à la boîte de dialogue Ouvrir ou Enregistrer d’un autre programme : aller au dossier de la fenêtre utilisée en dernier, le premier des Onglets de Skwir dans la barre latérale ; Précédent revient là où elle était

# draft
commands_close_window = Fermer la fenêtre

# draft
commands_close_window_description = Fermer cette fenêtre et ses onglets, que Rouvrir l’onglet fermé fait revenir ; la dernière fenêtre se ferme comme le fait son bouton de fermeture, ce qui est en cours se poursuivant sans elle

# draft
commands_columns = Afficher ou masquer une colonne

# draft
commands_columns_description = Afficher ou masquer l’une des colonnes de détails de la liste

# draft
commands_columns_reset = Réinitialiser la largeur des colonnes

# draft
commands_columns_reset_description = Rendre aux colonnes de détails de la liste, et à celles de la vue Colonnes, leur largeur par défaut

# draft
commands_compare_copied = Comparer au texte copié

# draft
commands_compare_copied_description = Dire si le presse-papiers contient un texte (une somme de contrôle que donne une page de téléchargement), comme l’un de ses mots ou en entier, sans tenir compte de la casse

# draft
commands_contents_pin = Aperçu : garder le sommaire ouvert

# draft
commands_contents_pin_description = Garder le sommaire ouvert à côté de ce qui est lu, le contenu rétréci, ou le laisser se fermer quand une partie est choisie

# draft
commands_context_menu = Ouvrir le menu

# draft
commands_context_menu_description = Ouvrir le menu de la sélection, ou du dossier affiché

# draft
commands_copy_other = Copier dans l’autre panneau

# draft
commands_copy_other_description = Copier la sélection dans ce qu’affiche l’autre panneau

# draft
commands_copy_text = Copier

# draft
commands_copy_text_description = Mettre un texte dans le presse-papiers

# draft
commands_create_here = Créer ici…

# draft
commands_create_here_description = Créer ce que crée l’emplacement (une étiquette dans le dossier d’une étiquette)

# draft
commands_cursor = Déplacer le curseur

# draft
commands_cursor_description = Déplacer le curseur de la liste des fichiers (`to`), et avec lui la sélection, comme le dit `step`

# draft
commands_cursor_extend_to = { $to ->
        [up] Étendre la sélection vers le haut
        [down] Étendre la sélection vers le bas
        [left] Étendre la sélection vers la gauche
        [right] Étendre la sélection vers la droite
        [page_up] Étendre la sélection d’une page vers le haut
        [page_down] Étendre la sélection d’une page vers le bas
        [half_page_up] Étendre la sélection d’une demi-page vers le haut
        [half_page_down] Étendre la sélection d’une demi-page vers le bas
        [home] Étendre la sélection jusqu’au premier élément
        [end] Étendre la sélection jusqu’au dernier élément
        [here] Étendre la sélection jusqu’à l’élément sous le curseur
        [previous] Étendre la sélection jusqu’à l’élément précédent
       *[next] Étendre la sélection jusqu’à l’élément suivant
    }

# draft
commands_cursor_family_extend = Étendre la sélection

# draft
commands_cursor_family_extend_paged = Étendre la sélection d’une page vers le haut ou le bas

# draft
commands_cursor_family_go = Aller

# draft
commands_cursor_family_go_paged = Aller d’une page vers le haut ou le bas

# draft
commands_cursor_family_move = Déplacer le curseur

# draft
commands_cursor_family_move_paged = Déplacer le curseur d’une page vers le haut ou le bas

# draft
commands_cursor_family_select = Sélectionner

# draft
commands_cursor_family_select_paged = Sélectionner d’une page vers le haut ou le bas

# draft
commands_cursor_go_to = { $to ->
        [up] Aller vers le haut
        [down] Aller vers le bas
        [left] Aller vers la gauche
        [right] Aller vers la droite
        [page_up] Aller d’une page vers le haut
        [page_down] Aller d’une page vers le bas
        [half_page_up] Aller d’une demi-page vers le haut
        [half_page_down] Aller d’une demi-page vers le bas
        [home] Aller au premier élément
        [end] Aller au dernier élément
        [here] Aller à l’élément sous le curseur
        [previous] Aller à l’élément précédent
       *[next] Aller à l’élément suivant
    }

# draft
commands_cursor_move_to = { $to ->
        [up] Déplacer le curseur vers le haut
        [down] Déplacer le curseur vers le bas
        [left] Déplacer le curseur vers la gauche
        [right] Déplacer le curseur vers la droite
        [page_up] Déplacer le curseur d’une page vers le haut
        [page_down] Déplacer le curseur d’une page vers le bas
        [half_page_up] Déplacer le curseur d’une demi-page vers le haut
        [half_page_down] Déplacer le curseur d’une demi-page vers le bas
        [home] Déplacer le curseur sur le premier élément
        [end] Déplacer le curseur sur le dernier élément
        [here] Déplacer le curseur sur l’élément sous le curseur
        [previous] Déplacer le curseur sur l’élément précédent
       *[next] Déplacer le curseur sur l’élément suivant
    }

# draft
commands_cursor_pick = Marquer ou démarquer

# draft
commands_cursor_pick_description = Marquer ou démarquer l’élément sous le curseur, comme la marque de yazi, puis passer au suivant

# draft
commands_cursor_select_to = { $to ->
        [up] Sélectionner vers le haut
        [down] Sélectionner vers le bas
        [left] Sélectionner vers la gauche
        [right] Sélectionner vers la droite
        [page_up] Sélectionner d’une page vers le haut
        [page_down] Sélectionner d’une page vers le bas
        [half_page_up] Sélectionner d’une demi-page vers le haut
        [half_page_down] Sélectionner d’une demi-page vers le bas
        [home] Sélectionner le premier élément
        [end] Sélectionner le dernier élément
        [here] Sélectionner seulement l’élément sous le curseur
        [previous] Sélectionner l’élément précédent
       *[next] Sélectionner l’élément suivant
    }

# draft
commands_cursor_toggle = Sélectionner ou désélectionner

# draft
commands_cursor_toggle_description = Sélectionner ou désélectionner l’élément sous le curseur

# draft
commands_dismiss = Annuler

# draft
commands_dismiss_description = Répondre non à la question posée

# draft
commands_dismiss_floating_panel = Fermer le panneau par-dessus les fichiers

# draft
commands_dismiss_floating_panel_description = Fermer la barre latérale, sinon le panneau de l’aperçu, quand ils s’affichent par-dessus les fichiers, et rendre le clavier au panneau actif

# draft
commands_family_preview_page = Aperçu : tourner la page

# draft
commands_family_preview_zoom = Aperçu : zoomer

# draft
commands_family_text_size = Taille du texte

# draft
commands_family_zoom = Zoom

# draft
commands_field_complete = Prendre la suggestion du champ

# draft
commands_field_complete_description = Parmi les suggestions que fait le champ en cours de saisie à mesure que vous tapez (une variable commencée, un signe), déplacer la surbrillance de `step`, prendre celle que nomment `group` et `item`, ou celle en surbrillance : elle remplace la partie tapée (ADR-137)

# draft
commands_field_edit = Modifier le texte du champ

# draft
commands_field_edit_description = Faire au texte du champ qui a le clavier ce que fait une ligne de son menu (`edit` : undo, redo, cut, copy, paste, delete, select_all), comme ses touches le font

# draft
commands_field_reference = Ce qu’accepte le champ

# draft
commands_field_reference_description = Afficher sous le champ en cours de saisie ce qu’il accepte : ses variables, ses termes ou ses signes, chacun avec ce qu’il signifie et ce qu’il donne ici, une ligne choisie s’écrivant au point d’insertion (ADR-137) ; tant que c’est affiché, F1 montre les touches de cet endroit. Le champ d’adresse le dit dans sa fiche ; `field` (son `?`) l’active et le désactive

# draft
commands_file_chooser_list = Ce qui répond aux boîtes de dialogue d’ouverture et d’enregistrement

# draft
commands_file_chooser_list_description = Ce qui répond aux boîtes de dialogue Ouvrir et Enregistrer des autres programmes, comme les Paramètres le présentent : les services du portail du bureau installés pour elles, chacun avec le `dialogs.choose` qui le choisit, et celui que sa configuration nomme. Répond de mémoire

# draft
commands_file_chooser_put_back = Rétablir ce qui répondait aux boîtes de dialogue d’ouverture et d’enregistrement

# draft
commands_file_chooser_put_back_description = Remettre la configuration du portail de l’utilisateur telle qu’elle était avant le choix `done` (ce qu’exécute l’annulation de `dialogs.choose`, depuis sa notification), seulement tant que le fichier contient ce que ce choix a écrit

# draft
commands_file_chooser_set = Choisir ce qui répond aux boîtes de dialogue d’ouverture et d’enregistrement

# draft
commands_file_chooser_set_description = Nommer `portal` (un service du portail du bureau, du nom de son fichier .portal ; vide pour aucun) pour les boîtes de dialogue Ouvrir et Enregistrer des autres programmes dans la configuration du portail de l’utilisateur, ses autres lignes conservées ; cela s’applique au prochain démarrage du portail. La notification propose Annuler

# draft
commands_filter = Filtrer…

# draft
commands_filter_description = Filtrer le dossier affiché depuis la barre d’adresse à mesure que vous tapez, sans ses sous-dossiers, en partant de `text` s’il est donné ; ce qui y est tapé est cherché dans ce seul dossier

# draft
commands_find = Rechercher un nom…

# draft
commands_find_description = Rechercher un nom dans le panneau à mesure qu’il est tapé, après le curseur ou avant lui

# draft
commands_find_next = Rechercher le nom suivant

# draft
commands_find_next_description = Rechercher à nouveau le dernier nom cherché, après le curseur (ou avant lui)

# draft
commands_focus_address = Aller à la barre d’adresse

# draft
commands_focus_address_description = Modifier le chemin du panneau actif

# draft
commands_focus_next_part = Aller à la partie suivante de la fenêtre

# draft
commands_focus_next_part_description = Donner le clavier à la partie suivante de la fenêtre, parmi celles qui sont affichées : la barre latérale, les fichiers, l’aperçu

# draft
commands_focus_other_pane = Aller à l’autre panneau

# draft
commands_focus_other_pane_description = Donner le clavier à l’autre panneau de la vue divisée

# draft
commands_focus_pane = Aller à la liste des fichiers

# draft
commands_focus_pane_description = Donner le clavier au panneau actif

# draft
commands_focus_player = Aller au lecteur

# draft
commands_focus_player_description = Donner le clavier au lecteur épinglé, sinon à celui de l’aperçu ; depuis le lecteur, revenir aux fichiers

# draft
commands_focus_preview = Aller à l’aperçu

# draft
commands_focus_preview_description = Donner le clavier à l’aperçu, activé s’il ne l’est pas ; depuis l’aperçu, revenir aux fichiers

# draft
commands_focus_sidebar = Aller à la barre latérale

# draft
commands_focus_sidebar_description = Donner le clavier à la barre latérale

# draft
commands_focus_timeline = Aller à la chronologie

# draft
commands_focus_timeline_description = Donner le clavier à la chronologie, ouverte si elle est fermée ; depuis la chronologie, revenir aux fichiers

# draft
commands_folders_hide = Masquer dans Dossiers

# draft
commands_form_complete = Compléter le dossier

# draft
commands_form_complete_description = Compléter le dossier tapé dans le champ Enregistrer sous d’une boîte de dialogue : par le dossier en surbrillance dans sa liste, sinon par le début que partagent les dossiers qui le complètent, sinon par le premier d’entre eux, en gardant le nom

# draft
commands_form_up = Dossier parent

# draft
commands_form_up_description = Dans le champ Enregistrer sous d’une boîte de dialogue, passer au dossier parent de celui tapé, en gardant le nom

# draft
commands_full_width = Activer ou désactiver la lecture pleine largeur

# draft
commands_full_width_description = Lire le texte sur toute la largeur du volet

# draft
commands_fullscreen_controls = Plein écran : contrôles

# draft
commands_fullscreen_controls_description = Afficher ou masquer la barre par-dessus l’aperçu en plein écran

# draft
commands_fullscreen_step = Plein écran : suivant

# draft
commands_fullscreen_step_description = En plein écran, afficher l’image suivante ou précédente du panneau, ou tourner la page

# draft
commands_give_other = Envoyer dans l’autre panneau…

# draft
commands_give_other_description = Demander ce que devient la sélection dans ce qu’affiche l’autre panneau, comme le demande un glisser-déposer : la déplacer, la copier ou y créer un lien, ou ce que propose un module (extraire une archive)

# draft
commands_grammar_choose = Choisir la grammaire d’un langage

# draft
commands_grammar_choose_description = Colorer `language` (son nom en minuscules) avec `grammar` : auto (comme le dit le paramètre Automatique utilise), bat, plain, ou l’endroit où sa grammaire tree-sitter a été trouvée (skwir, tree-sitter, zed, helix, neovim, system, emacs)

# draft
commands_grammar_folders = Où les grammaires ont été cherchées

# draft
commands_grammar_folders_description = Où les grammaires tree-sitter ont été cherchées lors de la dernière recherche : ce qui a failli être trouvé, chaque fois avec ce qu’il faut faire, puis chaque dossier lu et les langages qu’il contenait

# draft
commands_grid_caption = Afficher ou masquer une légende de la grille

# draft
commands_grid_caption_description = Afficher une légende sous chaque nom de la grille, ou ne plus l’afficher : ses étiquettes ou l’un des détails de la liste, selon son paramètre (ui.grid_caption_tags, ui.grid_caption_size…)

# draft
commands_grid_fill = Activer ou désactiver le recadrage des vignettes

# draft
commands_grid_fill_description = Recadrer les vignettes de la grille pour qu’elles remplissent leur case

# draft
commands_grid_pack_folders = Activer ou désactiver les groupes de dossiers côte à côte

# draft
commands_grid_pack_folders_description = Laisser les petits groupes de dossiers partager une rangée de la grille

# draft
commands_history_menu = Précédent : historique…

# draft
commands_history_menu_description = Lister l’historique derrière Précédent, ou devant Suivant

# draft
commands_inspect = Action de l’aperçu

# draft
commands_inspect_description = Agir dans un aperçu structuré (`action` : search, copy, outline, source, hex…)

# draft
commands_jump = Sauter vers…

# draft
commands_jump_description = Taper dans le champ d’adresse, en proposant d’abord les emplacements où vous allez

# draft
commands_key_about_close = Fermer À propos

# draft
commands_key_actions_down = Aller à l’action en dessous

# draft
commands_key_actions_first = Aller à la première action

# draft
commands_key_actions_last = Aller à la dernière action

# draft
commands_key_actions_left = Aller à la touche de gauche

# draft
commands_key_actions_open = Changer la touche, ou en ajouter une

# draft
commands_key_actions_page_down = Descendre d’une page dans les actions

# draft
commands_key_actions_page_up = Monter d’une page dans les actions

# draft
commands_key_actions_remove = Retirer la touche

# draft
commands_key_actions_right = Aller à la touche de droite

# draft
commands_key_actions_up = Aller à l’action au-dessus

# draft
commands_key_adjust_least = Le minimum

# draft
commands_key_adjust_less = Moins, ou le choix précédent

# draft
commands_key_adjust_more = Plus, ou le choix suivant

# draft
commands_key_adjust_most = Le maximum

# draft
commands_key_adjust_much_less = Beaucoup moins

# draft
commands_key_adjust_much_more = Beaucoup plus

# draft
commands_key_bar_first = Première barre

# draft
commands_key_bar_last = Dernière barre

# draft
commands_key_bar_next = Barre suivante

# draft
commands_key_bar_next_too = Choisir aussi la barre suivante

# draft
commands_key_bar_previous = Barre précédente

# draft
commands_key_bar_previous_too = Choisir aussi la barre précédente

# draft
commands_key_bars_earlier = Barres plus anciennes

# draft
commands_key_bars_later = Barres plus récentes

# draft
commands_key_bars_to_first = Choisir les barres jusqu’à la première

# draft
commands_key_bars_to_last = Choisir les barres jusqu’à la dernière

# draft
commands_key_case_next = Casse suivante

# draft
commands_key_case_previous = Casse précédente

# draft
commands_key_exclusions_down = Aller au dossier en dessous

# draft
commands_key_exclusions_first = Aller à la première catégorie

# draft
commands_key_exclusions_last = Aller au dernier dossier

# draft
commands_key_exclusions_left = Replier la catégorie, ou y aller

# draft
commands_key_exclusions_menu = Ouvrir le menu du dossier

# draft
commands_key_exclusions_open = Activer ou désactiver l’interrupteur ou la coche

# draft
commands_key_exclusions_page_down = Descendre d’une page dans les dossiers

# draft
commands_key_exclusions_page_up = Monter d’une page dans les dossiers

# draft
commands_key_exclusions_remove = Retirer le dossier que vous avez ajouté

# draft
commands_key_exclusions_right = Déplier la catégorie

# draft
commands_key_exclusions_up = Aller au dossier au-dessus

# draft
commands_key_fullscreen_next = Plein écran : image ou page suivante

# draft
commands_key_fullscreen_previous = Plein écran : image ou page précédente

# draft
commands_key_in_menu = Une touche dans un menu

# draft
commands_key_in_settings = Une touche dans les paramètres

# draft
commands_key_inspect_back = Fermer le fichier affiché

# draft
commands_key_inspect_end = Défiler jusqu’à la fin

# draft
commands_key_inspect_fold = Replier le dossier, ou y aller

# draft
commands_key_inspect_larger = Aperçu : agrandir le texte

# draft
commands_key_inspect_links_close = Retirer les repères des liens

# draft
commands_key_inspect_next = Fichier suivant

# draft
commands_key_inspect_page_down = Défiler d’une page vers le bas

# draft
commands_key_inspect_page_up = Défiler d’une page vers le haut

# draft
commands_key_inspect_previous = Fichier précédent

# draft
commands_key_inspect_reset = Aperçu : rétablir la taille du texte

# draft
commands_key_inspect_scroll_down = Défiler vers le bas

# draft
commands_key_inspect_scroll_up = Défiler vers le haut

# draft
commands_key_inspect_smaller = Aperçu : réduire le texte

# draft
commands_key_inspect_start = Défiler jusqu’au début

# draft
commands_key_inspect_unfold = Déplier le dossier

# draft
commands_key_list_left = Précédent dans la ligne

# draft
commands_key_list_next = Suivant dans la liste

# draft
commands_key_list_page_down = Une page plus bas dans la liste

# draft
commands_key_list_page_up = Une page plus haut dans la liste

# draft
commands_key_list_previous = Précédent dans la liste

# draft
commands_key_list_right = Suivant dans la ligne

# draft
commands_key_map_down = Carte : se déplacer vers le bas

# draft
commands_key_map_left = Carte : se déplacer vers la gauche

# draft
commands_key_map_next = Carte : lieu suivant

# draft
commands_key_map_previous = Carte : lieu précédent

# draft
commands_key_map_right = Carte : se déplacer vers la droite

# draft
commands_key_map_up = Carte : se déplacer vers le haut

# draft
commands_key_media_mute = Couper ou rétablir le son

# draft
commands_key_media_play = Lire ou mettre en pause

# draft
commands_key_media_volume_down = Baisser le volume

# draft
commands_key_media_volume_up = Augmenter le volume

# draft
commands_key_model_move_down = Modèle 3D : déplacer vers le bas

# draft
commands_key_model_move_left = Modèle 3D : déplacer vers la gauche

# draft
commands_key_model_move_right = Modèle 3D : déplacer vers la droite

# draft
commands_key_model_move_up = Modèle 3D : déplacer vers le haut

# draft
commands_key_model_turn_down = Modèle 3D : tourner vers le bas

# draft
commands_key_model_turn_left = Modèle 3D : tourner vers la gauche

# draft
commands_key_model_turn_right = Modèle 3D : tourner vers la droite

# draft
commands_key_model_turn_up = Modèle 3D : tourner vers le haut

# draft
commands_key_offer_next = Suggestion suivante du champ

# draft
commands_key_offer_previous = Suggestion précédente du champ

# draft
commands_key_open_named = Ouvrir le fichier nommé

# draft
commands_key_pick = Marquer ou démarquer

# draft
commands_key_pick_advance = Marquer ou démarquer, puis passer au suivant

# draft
commands_key_player_back = Lecteur : reculer de cinq secondes

# draft
commands_key_player_forward = Lecteur : avancer de cinq secondes

# draft
commands_key_player_fullscreen = Lecteur : plein écran

# draft
commands_key_player_mute = Lecteur : couper ou rétablir le son

# draft
commands_key_player_next = Lecteur : piste suivante

# draft
commands_key_player_previous = Lecteur : piste précédente

# draft
commands_key_player_volume_down = Lecteur : baisser le volume

# draft
commands_key_player_volume_up = Lecteur : augmenter le volume

# draft
commands_key_preview_down = Aperçu : défiler vers le bas

# draft
commands_key_preview_left = Aperçu : défiler vers la gauche, ou page ou image précédente

# draft
commands_key_preview_next_track = Aperçu : piste suivante

# draft
commands_key_preview_previous_track = Aperçu : piste précédente

# draft
commands_key_preview_right = Aperçu : défiler vers la droite, ou page ou image suivante

# draft
commands_key_preview_up = Aperçu : défiler vers le haut

# draft
commands_key_record_down = Descendre l’enregistrement

# draft
commands_key_record_up = Monter l’enregistrement

# draft
commands_key_review_next = Choix suivant

# draft
commands_key_review_previous = Choix précédent

# draft
commands_key_search_contents = Rechercher dans le contenu…

# draft
commands_key_search_everywhere = Rechercher partout

# draft
commands_key_settings_page_next = Page suivante

# draft
commands_key_settings_page_previous = Page précédente

# draft
commands_key_sidebar_down = Aller à l’emplacement en dessous

# draft
commands_key_sidebar_first = Aller au premier emplacement

# draft
commands_key_sidebar_last = Aller au dernier emplacement

# draft
commands_key_sidebar_left = Aller à son groupe, ou replier le groupe

# draft
commands_key_sidebar_menu = Ouvrir son menu

# draft
commands_key_sidebar_move_down = Le descendre

# draft
commands_key_sidebar_move_up = Le monter

# draft
commands_key_sidebar_open = Ouvrir l’emplacement, ou replier le groupe

# draft
commands_key_sidebar_remove = Le retirer ou le masquer

# draft
commands_key_sidebar_rename = Le renommer

# draft
commands_key_sidebar_right = Déplier le groupe, ou y entrer

# draft
commands_key_sidebar_tab = Ouvrir l’emplacement dans un nouvel onglet

# draft
commands_key_sidebar_up = Aller à l’emplacement au-dessus

# draft
commands_key_submenu_back = Revenir du sous-menu

# draft
commands_key_submenu_change_value = Changer la valeur dans le sous-menu

# draft
commands_key_submenu_first = Premier dans le sous-menu

# draft
commands_key_submenu_last = Dernier dans le sous-menu

# draft
commands_key_submenu_next = Suivant dans le sous-menu

# draft
commands_key_submenu_next_value = Valeur suivante dans le sous-menu

# draft
commands_key_submenu_open = Ouvrir le sous-menu

# draft
commands_key_submenu_previous = Précédent dans le sous-menu

# draft
commands_key_submenu_previous_value = Valeur précédente dans le sous-menu

# draft
commands_key_terminal_page_down = Terminal : descendre d’une page

# draft
commands_key_terminal_page_up = Terminal : monter d’une page

# draft
commands_key_terminal_paste_primary = Terminal : coller le dernier texte sélectionné

# draft
commands_key_view_buttons = Choisir les boutons de la barre : ceux des vues, Dossier parent

# draft
commands_key_viewer_next = Visionneuse : fichier suivant

# draft
commands_key_viewer_previous = Visionneuse : fichier précédent

# draft
commands_key_volume_down = Volume : baisser

# draft
commands_key_volume_highest = Volume : au maximum

# draft
commands_key_volume_lowest = Volume : au minimum

# draft
commands_key_volume_up = Volume : augmenter

# draft
commands_languages = Langages et leurs grammaires

# draft
commands_languages_description = Les langages pour lesquels une grammaire a été trouvée ou ajoutée, lors de la dernière recherche : les fichiers de chacun et ce qui le colore, Automatique ou choisi, avec ce qui peut être choisi ; les grammaires combinées de deux sources étant d’abord vérifiées

# draft
commands_layout = Agencer la fenêtre

# draft
commands_layout_description = Où vont les panneaux de la vue divisée, l’aperçu et un fichier d’une archive

# draft
commands_list_move = Suivant dans la liste

# draft
commands_list_move_description = Se déplacer dans la liste où vous tapez (la palette, un choix, Saut, l’éditeur d’étiquettes, les suggestions de l’adresse) ou à laquelle vous répondez (les noms qu’une copie a trouvés déjà pris) : de ligne en ligne, en repassant d’une extrémité à l’autre, d’une page, ou jusqu’à une extrémité

# draft
commands_map_open = Carte : ouvrir dans Cartes

# draft
commands_map_open_description = Ouvrir le lieu affiché dans l’application de cartes de l’environnement de bureau

# draft
commands_map_pan = Carte : déplacer

# draft
commands_map_pan_description = Déplacer la carte

# draft
commands_map_point = Carte : lieu suivant

# draft
commands_map_point_description = Aller au lieu suivant sur la carte (ou au précédent), la carte centrée sur lui

# draft
commands_map_view_fit = Carte : ajuster à ses fichiers

# draft
commands_map_view_fit_description = Ajuster la vue Carte à ses fichiers

# draft
commands_map_view_search_area = Carte : rechercher les images et vidéos de cette zone

# draft
commands_map_view_search_area_description = Rechercher les images et vidéos prises dans la zone affichée

# draft
commands_map_view_spread = Carte : répartir les fichiers d’un même lieu, ou les regrouper

# draft
commands_map_view_spread_description = Répartir les fichiers d’un même lieu autour de lui, ou les regrouper

# draft
commands_maximize_window = Maximiser la fenêtre

# draft
commands_maximize_window_description = Maximiser cette fenêtre, ou lui rendre la taille qu’elle avait si elle l’est déjà

# draft
commands_media_autoplay = Lecteur : lire dès la sélection

# draft
commands_media_autoplay_description = Lire aussitôt ce qui est sélectionné

# draft
commands_media_continue = Lecteur : à la fin d’une piste

# draft
commands_media_continue_description = Ce qui est lu à la fin d’une piste : rien, la suivante, ou une piste au hasard

# draft
commands_media_control = Lecteur : commander la lecture

# draft
commands_media_control_description = Lire, mettre en pause, déplacer la position de lecture ou régler le volume de ce que lit l’aperçu

# draft
commands_media_escape = Lecteur : quitter

# draft
commands_media_escape_files_description = Quitter le plein écran, sinon revenir aux fichiers

# draft
commands_media_keep_playing = Lecteur : continuer la lecture pendant la navigation

# draft
commands_media_keep_playing_description = Continuer la lecture quand la sélection change

# draft
commands_media_pin = Lecteur : épingler ou libérer cette piste

# draft
commands_media_pin_description = Continuer la lecture en cours quand la sélection change, ou libérer la piste

# draft
commands_media_play = Lecteur : lire la sélection

# draft
commands_media_play_description = Lire ce qui est sélectionné sans ouvrir l’aperçu : la musique dans le lecteur au pied du volet, les pistes sélectionnées dans leur ordre (les pistes d’une liste de lecture à la place de celle-ci, une piste seule avec celles du dossier qui l’entourent) ; un film dans l’aperçu rapide

# draft
commands_media_scrub = Lecteur : faire glisser la position

# draft
commands_media_scrub_description = Faire glisser la position de lecture

# draft
commands_media_step = Lecteur : piste suivante

# draft
commands_media_step_description = Sélectionner la piste suivante ou précédente

# draft
commands_menu_activate = Exécuter l’élément de menu

# draft
commands_menu_close = Fermer le menu

# draft
commands_menu_collapse = Quitter le sous-menu, ou passer à la valeur précédente

# draft
commands_menu_down = Élément de menu suivant

# draft
commands_menu_expand = Ouvrir le sous-menu, ou passer à la valeur suivante

# draft
commands_menu_first = Premier élément de menu

# draft
commands_menu_last = Dernier élément de menu

# draft
commands_menu_up = Élément de menu précédent

# draft
commands_minimize_window = Minimiser la fenêtre

# draft
commands_minimize_window_description = Masquer cette fenêtre jusqu’à ce que vous la choisissiez à nouveau

# draft
commands_mkdir_prompt = Nouveau dossier…

# draft
commands_mkdir_prompt_description = Demander un nom et créer un dossier dans le dossier affiché

# draft
commands_model_pan = Modèle 3D : déplacer

# draft
commands_model_pan_description = Déplacer la vue du modèle 3D affiché, par pas vers la droite (dx) et vers le bas (dy)

# draft
commands_model_perspective = Modèle 3D : perspective

# draft
commands_model_perspective_description = Dessiner les modèles 3D en perspective, les parties proches plus grandes, ou non

# draft
commands_model_smooth = Modèle 3D : ombrage lisse

# draft
commands_model_smooth_description = Ombrer les modèles 3D de façon lisse d’une face à l’autre, ou chaque face à plat

# draft
commands_model_turn = Modèle 3D : faire pivoter

# draft
commands_model_turn_description = Tourner autour du modèle 3D affiché, par pas vers la droite (dx) et vers le bas (dy)

# draft
commands_models_list = Modèles inutilisés

# draft
commands_models_list_description = Les modèles présents sur cet ordinateur qu’aucun module activé n’utilise, tels que les liste Paramètres › IA : l’identifiant de chacun, son nom, ce qu’il fait, sa taille en octets et à qui appartient le dossier où il se trouve (`place` : own, system ou package). Un modèle qu’utilise un module activé y figure sur la ligne propre à ce module

# draft
commands_models_remove = Supprimer un modèle

# draft
commands_models_remove_description = Supprimer un modèle du dossier de données de Skwir, par son identifiant tel que le liste `packs.list` ou la liste propre à un module dans Paramètres › IA ; le module qui l’utilise le libère d’abord. Jamais un modèle que le système ou un paquet a installé, ni un modèle en cours de téléchargement

# draft
commands_move_other = Déplacer vers l’autre panneau

# draft
commands_move_other_description = Déplacer la sélection vers ce qu’affiche l’autre panneau

# draft
commands_new_file_prompt = Nouveau fichier…

# draft
commands_new_file_prompt_description = Demander un nom et créer un fichier vide (un dossier pour un nom qui finit par /)

# draft
commands_note = Note de bas de page

# draft
commands_note_description = Fermer la note d’un livre, ou aller là où elle se trouve

# draft
commands_omnibox_complete = Compléter

# draft
commands_omnibox_complete_description = Compléter ce qui est tapé dans la barre d’adresse : par la partie commune aux noms qui y correspondent, sinon par la suggestion mise en évidence ; un dossier ainsi complété est ensuite listé

# draft
commands_omnibox_forget = Oublier la suggestion

# draft
commands_omnibox_forget_description = Oublier la recherche récente mise en évidence dans les suggestions de la barre d’adresse

# draft
commands_omnibox_scopes = Où chercher

# draft
commands_omnibox_scopes_description = Lister les endroits où les mots de la barre d’adresse pourraient chercher, ou fermer la liste

# draft
commands_omnibox_submit = Aller

# draft
commands_omnibox_submit_description = Exécuter la suggestion de la barre d’adresse, chercher dans le dossier personnel, ou ouvrir le fichier qu’elle nomme

# draft
commands_open_url = Ouvrir une adresse

# draft
commands_open_url_description = Ouvrir une adresse (http, https, mailto) avec l’application par défaut du bureau

# draft
commands_palette = Palette de commandes

# draft
commands_palette_description = Trouver une commande et l’exécuter

# draft
commands_parents_menu = Dossiers parents…

# draft
commands_parents_menu_description = Lister les dossiers au-dessus du premier du fil d’Ariane, de la racine vers le bas

# draft
commands_peek = Coup d’œil

# draft
commands_peek_close = Fermer le coup d’œil

# draft
commands_peek_close_description = Fermer le grand aperçu

# draft
commands_peek_description = Regarder le fichier sous le curseur dans un grand aperçu, qui se ferme quand cette commande est exécutée à nouveau, ou quand sa touche, maintenue, est relâchée

# draft
commands_peek_header = En-tête dans le coup d’œil et la visionneuse

# draft
commands_peek_header_description = Afficher ou masquer l’en-tête du coup d’œil et de la visionneuse, avec les boutons qu’il contient

# draft
commands_plan_cancel = Arrêter la préparation

# draft
commands_plan_cancel_description = Abandonner le plan en préparation pour ce qui a été demandé (Échap pendant sa préparation) : sa réponse est oubliée, et ce qui l’attendait se poursuit

# draft
commands_player = Lecteur

# draft
commands_player_description = Demander à ce qui joue, le lecteur épinglé sinon celui de l’aperçu, ce que dit `request` : `play`, `pause`, `play_pause`, `next`, `previous`, `stop`, `seek_by` quelques secondes…

# draft
commands_player_volume = Lecteur : volume

# draft
commands_player_volume_description = Changer le volume du lecteur épinglé

# draft
commands_preview_close = Aperçu : fermer

# draft
commands_preview_close_description = Fermer le coup d’œil, ou masquer l’aperçu dans le volet latéral

# draft
commands_preview_contents = Aperçu : sommaire

# draft
commands_preview_contents_description = Afficher ou masquer le sommaire : celui d’un document, les titres d’un aperçu structuré

# draft
commands_preview_copy = Aperçu : copier

# draft
commands_preview_copy_description = Copier le texte sélectionné, sinon ce qui est sélectionné (un bloc), sinon tout ce qu’affiche l’aperçu

# draft
commands_preview_copy_path = Aperçu : copier le chemin

# draft
commands_preview_copy_path_description = Copier le chemin du fichier affiché

# draft
commands_preview_find = Aperçu : rechercher du texte

# draft
commands_preview_find_close = Aperçu : fermer la recherche

# draft
commands_preview_find_close_description = Fermer le champ de recherche de l’aperçu

# draft
commands_preview_find_description = Rechercher du texte dans ce qu’affiche l’aperçu

# draft
commands_preview_fullscreen = Aperçu : plein écran

# draft
commands_preview_fullscreen_description = Afficher l’aperçu en plein écran (une image, des pages, du texte, un film), ou en sortir

# draft
commands_preview_goto = Aperçu : aller à la page ou au chapitre…

# draft
commands_preview_goto_description = Taper la page à afficher, ou le chapitre d’un livre

# draft
commands_preview_header = En-tête au-dessus de l’aperçu

# draft
commands_preview_header_description = Afficher ou masquer l’icône, le nom, le type, la taille, la date, la note et les étiquettes du fichier au-dessus du panneau d’aperçu

# draft
commands_preview_invoke = Aperçu : exécuter avec ce qui est affiché

# draft
commands_preview_invoke_description = Exécuter `command` en ajoutant à ses `args` le fichier qu’affiche l’aperçu, la page où il en est (`page`) et ce qui y est sélectionné (`selection`) : ce qu’exécutent les éléments de menu d’un module dans le menu de l’aperçu, et ses touches dans l’aperçu

# draft
commands_preview_match = Aperçu : occurrence suivante

# draft
commands_preview_match_description = Aller à l’occurrence suivante ou précédente de ce que cherche le champ de recherche

# draft
commands_preview_menu = Menu de l’aperçu

# draft
commands_preview_menu_description = Ouvrir ou fermer l’un des menus de l’aperçu

# draft
commands_preview_open_external = Aperçu : ouvrir dans l’application par défaut

# draft
commands_preview_open_external_description = Ouvrir le fichier affiché avec l’application par défaut

# draft
commands_preview_page = Aperçu : page suivante

# draft
commands_preview_page_description = Avancer ou reculer d’une page, d’une section ou d’un chapitre

# draft
commands_preview_scroll = Aperçu : faire défiler

# draft
commands_preview_scroll_description = Déplacer d’un pas vers le haut, le bas ou le côté ce qu’affiche l’aperçu ; là où il tient en largeur, les flèches gauche et droite vont à la page ou à la section précédente ou suivante, et, en plein écran, à l’image précédente ou suivante

# draft
commands_preview_seek = Aperçu : avancer ou reculer

# draft
commands_preview_seek_description = Avancer ou reculer de quelques secondes dans ce qui est lu

# draft
commands_preview_select_all = Aperçu : tout sélectionner

# draft
commands_preview_select_all_description = Sélectionner tout le texte qu’affiche l’aperçu

# draft
commands_preview_zoom = Aperçu : zoomer

# draft
commands_preview_zoom_description = Zoomer ou dézoomer ce qu’affiche l’aperçu (une image, une page, une carte, un modèle), ou agrandir ou réduire le texte de ce qu’il donne à lire (un livre, un document)

# draft
commands_printed_pages = Numéros de page imprimés

# draft
commands_printed_pages_description = Numéroter les pages d’un livre comme dans son édition imprimée, là où il les indique

# draft
commands_properties = Propriétés

# draft
commands_properties_count = Propriétés : compter le contenu des dossiers

# draft
commands_properties_count_description = Compter la taille, la place occupée, les fichiers et les dossiers de ce qu’affiche le volet Propriétés (la sélection, quand plusieurs éléments sont sélectionnés), ou arrêter de compter avec `stop`

# draft
commands_properties_description = Afficher ou masquer les propriétés de la sélection (ou du dossier affiché) dans le volet latéral, au-dessus de l’aperçu ou seules ; le volet reste tant que l’aperçu est affiché

# draft
commands_properties_fold = Propriétés : replier un groupe

# draft
commands_properties_fold_description = Replier l’un des groupes des Propriétés, par sa clé (`Checksums`, `Volume`…), ou le déplier, pour chaque élément désormais

# draft
commands_quick_filters = Afficher ou masquer les filtres rapides

# draft
commands_quick_filters_description = Afficher les filtres rapides au-dessus des fichiers du panneau actif, où qu’il aille : leurs genres, leurs années et leurs étiquettes, chacun avec son nombre de fichiers, un choix filtrant le panneau jusqu’à ce qu’on le retire

# draft
commands_quit = Quitter

# draft
commands_quit_description = Quitter, en laissant ce qui s’exécute se terminer sans la fenêtre, ou en l’arrêtant

# draft
commands_reader_continuous = Document : activer ou désactiver le défilement continu

# draft
commands_reader_continuous_description = Faire défiler les pages d’un document d’un seul tenant, ou une à une

# draft
commands_reader_drag = Document : activer ou désactiver le glisser pour déplacer la page

# draft
commands_reader_drag_description = Faire glisser sur le texte d’une page pour déplacer la page, ou pour sélectionner le texte

# draft
commands_reader_link = Document : suivre un lien

# draft
commands_reader_link_description = Suivre l’un des liens d’une page

# draft
commands_reader_page = Document : aller à la page

# draft
commands_reader_page_cancel = Document : quitter le champ de page

# draft
commands_reader_page_cancel_description = Quitter le champ de page sans le changer

# draft
commands_reader_page_description = Afficher une page d’un document

# draft
commands_reader_page_submit = Document : afficher la page tapée

# draft
commands_reader_page_submit_description = Afficher la page tapée

# draft
commands_reader_pointer = Document : pointeur

# draft
commands_reader_pointer_description = Un appui, un glissement ou un relâchement sur une page d’un document

# draft
commands_reader_search = Document : rechercher

# draft
commands_reader_search_description = Chercher dans un document ce que contient le champ de recherche

# draft
commands_rename_bulk_case = Changer la casse

# draft
commands_rename_bulk_case_description = Choisir la casse suivante que le renommage en lot donne aux noms, la première revenant après la dernière ; avec un `delta`, avancer d’autant de casses, en s’arrêtant à la première ou à la dernière

# draft
commands_rename_bulk_next = Champ suivant

# draft
commands_rename_bulk_next_description = Aller au champ suivant du renommage en lot

# draft
commands_rename_bulk_prev = Champ précédent

# draft
commands_rename_bulk_prev_description = Aller au champ précédent du renommage en lot

# draft
commands_rename_bulk_prompt = Renommer en lot…

# draft
commands_rename_bulk_prompt_description = Renommer ensemble les éléments sélectionnés

# draft
commands_rename_prompt = Renommer…

# draft
commands_rename_prompt_description = Renommer l’élément sélectionné, ou un emplacement de la barre latérale, de la façon que prévoit ce qu’il ouvre

# draft
commands_restart = Redémarrer

# draft
commands_restart_description = Quitter et relancer Skwir, ses fenêtres et ses onglets tels qu’ils sont : après une mise à jour, ce qui la termine. Pas pendant que des opérations sont en cours

# draft
commands_reveal = Afficher dans le dossier

# draft
commands_reveal_description = Afficher un fichier dans son dossier, à une ligne de son aperçu

# draft
commands_review_apply = Appliquer le plan

# draft
commands_review_apply_description = Appliquer le plan en cours de revue

# draft
commands_review_cancel = Écarter le plan

# draft
commands_review_cancel_description = Écarter le plan en cours de revue

# draft
commands_review_choose = Choix suivant

# draft
commands_review_choose_description = Parmi les noms qu’une copie, un déplacement ou un lien a trouvés déjà pris : le choix suivant de la ligne qui a le focus clavier, ou le précédent avec un delta négatif

# draft
commands_review_name = Nommer ce qui est gardé

# draft
commands_review_name_description = Parmi les noms qu’une copie, un déplacement ou un lien a trouvés déjà pris : saisir le nom sous lequel la ligne qui a le focus clavier garde ce qui arrive, à côté de ce qui est déjà là

# draft
commands_review_toggle = Garder ou laisser de côté l’étape

# draft
commands_review_toggle_description = Dans la revue d’un plan dont les étapes portent des marques : garder ou laisser de côté l’étape qui a le focus clavier ; Appliquer applique les étapes gardées

# draft
commands_review_unsure_toggle = Garder ou laisser de côté les incertaines

# draft
commands_review_unsure_toggle_description = Dans la revue d’un plan dont les étapes portent des marques : laisser de côté chaque étape dont l’auteur est moins sûr que le seuil du plan, ou les garder toutes une fois qu’aucune n’est gardée ; le bouton de la revue dit lequel des deux il fait

# draft
commands_search = Rechercher…

# draft
commands_search_chip = Menu d’une pastille de recherche

# draft
commands_search_chip_description = Ouvrir ou fermer le menu d’une pastille de recherche

# draft
commands_search_description = Chercher dans le dossier affiché et ses sous-dossiers depuis la barre d’adresse, en partant de `text` s’il est donné ; ce qui y est tapé est cherché sous le dossier

# draft
commands_select_group = Sélectionner le groupe

# draft
commands_select_group_description = Sélectionner les éléments d’un groupe que le panneau dessine sous son titre (ADR-130) : le groupe `group`, compté à partir de 0 depuis le premier titre, sinon celui du curseur ; avec `add`, en plus de ce qui est sélectionné. Un clic sur un titre et l’élément de menu Sélectionner ceux-ci de son menu l’exécutent

# draft
commands_settings = Paramètres…

# draft
commands_settings_adjust = Changer la valeur

# draft
commands_settings_close = Fermer les paramètres

# draft
commands_settings_description = Ouvrir les paramètres, à un paramètre ou à une page

# draft
commands_settings_enter = Entrer dans la page

# draft
commands_settings_exclusion = Touche de la page Exclusions

# draft
commands_settings_exclusion_description = Une touche dans la liste de la page Exclusions : parcourir les catégories et leurs dossiers, en replier une, actionner un interrupteur ou une case à cocher, retirer un dossier que vous avez ajouté, ouvrir le menu d’un dossier

# draft
commands_settings_exclusion_item = Entrée de menu de la page Exclusions

# draft
commands_settings_exclusion_item_description = Ce que fait le menu d’une ligne de la page Exclusions : dupliquer, modifier, déplacer, réinitialiser ou retirer un dossier ; renommer ou supprimer l’une de vos catégories, ou y ajouter un dossier

# draft
commands_settings_key = Touche de la page Clavier

# draft
commands_settings_key_description = Une touche dans la liste des actions de la page Clavier : parcourir les actions et leurs raccourcis, en modifier, en ajouter ou en retirer un

# draft
commands_settings_move = Déplacer l’enregistrement

# draft
commands_settings_next = Contrôle suivant

# draft
commands_settings_page = Page suivante

# draft
commands_settings_prev = Contrôle précédent

# draft
commands_settings_search = Rechercher dans les paramètres

# draft
commands_shortcuts = Raccourcis

# draft
commands_shortcuts_description = Lister les raccourcis de l’endroit qui a le focus clavier

# draft
commands_sidebar_key = Touche de la barre latérale

# draft
commands_sidebar_key_description = Une touche dans la barre latérale : parcourir, ouvrir, déplacer, renommer ou retirer ses emplacements

# draft
commands_sidebar_place = Organiser un emplacement de la barre latérale

# draft
commands_sidebar_place_description = Déplacer, renommer, afficher ou masquer un emplacement que propose la barre latérale

# draft
commands_sidebar_section = Organiser un groupe de la barre latérale

# draft
commands_sidebar_section_description = Déplacer, afficher, masquer ou réinitialiser les groupes de la barre latérale

# draft
commands_slideshow = Aperçu : diaporama

# draft
commands_slideshow_description = Faire défiler en plein écran les images du panneau l’une après l’autre, à partir de celle affichée, ou mettre en pause

# draft
commands_slideshow_pace = Diaporama : rythme

# draft
commands_slideshow_pace_description = Durée d’affichage de chaque image d’un diaporama, en secondes

# draft
commands_split = Diviser la vue

# draft
commands_split_description = Diviser la fenêtre en deux panneaux, ou les réunir

# draft
commands_subfolder_menu = Sous-dossiers…

# draft
commands_subfolder_menu_description = Lister les dossiers ou les emplacements contenus dans l’un de ceux du fil d’Ariane

# draft
commands_suggest = Suggestions de la barre d’adresse

# draft
commands_suggest_description = Ce que propose la barre d’adresse pour `text` : ses lignes, chacune avec sa section, son titre, son détail et l’invocation qu’exécute Entrée, et les segments avec lesquels le texte est dessiné

# draft
commands_tag_editor_apply = Appliquer les étiquettes

# draft
commands_tag_editor_apply_description = Appliquer ce que l’éditeur d’étiquettes a changé

# draft
commands_tags_prompt = Étiquettes…

# draft
commands_tags_prompt_description = Modifier les étiquettes de la sélection, ou des fichiers nommés

# draft
commands_terminal = Afficher ou masquer le terminal

# draft
commands_terminal_clear = Terminal : effacer l’historique

# draft
commands_terminal_clear_description = Oublier les lignes qui ont défilé au-dessus de l’écran du terminal

# draft
commands_terminal_copy = Terminal : copier

# draft
commands_terminal_copy_description = Copier la sélection du terminal

# draft
commands_terminal_description = Afficher ou masquer le terminal

# draft
commands_terminal_escape = Terminal : Échap

# draft
commands_terminal_escape_description = Retirer les repères des liens du terminal, ou envoyer Échap au programme qui y tourne

# draft
commands_terminal_links = Terminal : suivre un lien…

# draft
commands_terminal_links_description = Poser des repères sur les liens du terminal pour les suivre au clavier

# draft
commands_terminal_menu = Terminal : menu

# draft
commands_terminal_menu_description = Ouvrir le menu du terminal : copier, coller, ses liens

# draft
commands_terminal_page = Terminal : faire défiler

# draft
commands_terminal_page_description = Faire défiler le terminal page par page

# draft
commands_terminal_paste = Terminal : coller

# draft
commands_terminal_paste_description = Coller dans le terminal

# draft
commands_terminal_paths = Terminal : saisir les chemins de la sélection

# draft
commands_terminal_paths_description = Taper les chemins des fichiers sélectionnés à l’invite du terminal, protégés pour son shell

# draft
commands_terminal_select_all = Terminal : tout sélectionner

# draft
commands_terminal_select_all_description = Sélectionner tout ce que le terminal affiche et a gardé

# draft
commands_text_continuous = Défilement continu du texte

# draft
commands_text_continuous_description = Lire un livre, un document ou un message en une seule colonne qui défile, ou un écran à la fois

# draft
commands_text_size = Taille du texte

# draft
commands_text_size_description = Agrandir ou réduire le texte d’une partie de la fenêtre, d’un cran à la fois, ou le ramener à 100 % : par défaut celui des vues de fichiers, sinon celui de l’interface, de la lecture ou du code, comme le fait son paramètre

# draft
commands_timeline = Chronologie

# draft
commands_timeline_bucket = Barres de la chronologie

# draft
commands_timeline_bucket_description = Ce que compte chaque barre de la chronologie, un jour, une semaine, un mois ou une année, tant que le panneau affiche ce qu’il affiche : par défaut la période la plus fine qui montre toutes les dates

# draft
commands_timeline_cursor = Chronologie : aller à une barre

# draft
commands_timeline_cursor_description = Déplacer le curseur de la chronologie d’une barre à l’autre, ou étendre les barres choisies

# draft
commands_timeline_date = Chronologie : quelle date

# draft
commands_timeline_date_description = Compter les fichiers de la chronologie selon leur date de modification, de création, de dernière ouverture ou de prise de vue (l’horloge d’une photo ou d’une vidéo)

# draft
commands_timeline_description = Afficher ou masquer la chronologie sous les fichiers du panneau actif, où qu’il aille : quand ils ont changé, une barre par période ; appuyer sur une barre n’affiche que ses fichiers

# draft
commands_timeline_list = Chronologie : lister les barres choisies

# draft
commands_timeline_list_description = Afficher les fichiers des barres choisies dans la chronologie

# draft
commands_timeline_measure = Chronologie : fichiers ou taille

# draft
commands_timeline_measure_description = Donner aux barres de la chronologie une hauteur selon leur nombre de fichiers, ou selon leur taille

# draft
commands_timeline_pan = Chronologie : se déplacer

# draft
commands_timeline_pan_description = Afficher les barres plus anciennes ou plus récentes de la chronologie, quand elles sont trop nombreuses pour s’afficher toutes à la fois

# draft
commands_timeline_subtree = Chronologie : avec les sous-dossiers

# draft
commands_timeline_subtree_description = Compter aussi les fichiers des sous-dossiers

# draft
commands_toggle_folders = Afficher ou masquer l’arborescence

# draft
commands_toggle_folders_description = Afficher ou masquer l’arborescence dans la barre latérale, ou choisir où elle se déplie : sous chaque emplacement ou dans sa propre section

# draft
commands_toggle_preview = Afficher ou masquer l’aperçu

# draft
commands_toggle_preview_description = Afficher ou masquer l’aperçu dans le volet latéral ; le volet reste tant que les propriétés sont affichées

# draft
commands_toggle_sidebar = Afficher ou masquer la barre latérale

# draft
commands_toggle_sidebar_description = Afficher ou masquer la barre latérale

# draft
commands_toolbar_activate = Appuyer sur le bouton

# draft
commands_toolbar_activate_description = Appuyer sur le bouton qui a le focus clavier

# draft
commands_toolbar_close = Fermer le menu

# draft
commands_toolbar_close_description = Fermer le menu ouvert de la barre d’outils

# draft
commands_toolbar_first = Première ligne

# draft
commands_toolbar_first_description = Placer le focus clavier sur la première ligne du menu ouvert

# draft
commands_toolbar_last = Dernière ligne

# draft
commands_toolbar_last_description = Placer le focus clavier sur la dernière ligne du menu ouvert

# draft
commands_toolbar_menu = Menu de la barre d’outils

# draft
commands_toolbar_menu_description = Ouvrir ou fermer Plus, le menu Affichage, le choix des boutons de vue, les fonds de carte de la vue Carte, l’ordre de la vue Jeux ou le menu Plus du lecteur épinglé (kind : more, view_options, view_buttons, map_backgrounds, games_sort, player)

# draft
commands_toolbar_next = Bouton suivant

# draft
commands_toolbar_next_description = Placer le focus clavier sur le bouton suivant

# draft
commands_toolbar_prev = Bouton précédent

# draft
commands_toolbar_prev_description = Placer le focus clavier sur le bouton précédent

# draft
commands_toolbar_submenu = Menu de l’aperçu : sous-menu

# draft
commands_toolbar_submenu_description = Ouvrir un sous-menu du menu Plus de l’aperçu ou du menu Affichage à côté de sa ligne (`open`, ou `here` : celui dont la ligne a le focus clavier), revenir à sa ligne (`back`), déplacer le focus clavier dans ses lignes (`step`, `end`), ou choisir sur la ligne d’un paramètre la valeur précédente (`value` -1), la suivante (1) ou la suivante en reprenant au début après la dernière (0)

# draft
commands_type_end = Arrêter de taper pour trouver

# draft
commands_type_end_description = Abandonner ce qui a été tapé dans la liste des fichiers pour atteindre un fichier par son nom : son étiquette s’en va, et le caractère suivant commence un nouveau nom

# draft
commands_undo_history = Historique des annulations

# draft
commands_undo_history_description = Ouvrir ou fermer l’historique de ce qu’Annuler peut défaire, au-dessus du bouton Annuler de la barre d’état. Chaque action y a son propre Annuler, une action annulée son propre Rétablir, qui n’agit que sur elle quand rien de ce qui a été fait après elle n’a touché à ce qu’elle a fait ; sinon, l’historique nomme l’action qui y a touché, et propose de l’annuler avec celles qui l’ont suivie (ADR-079, 13)

# draft
commands_up_button = Afficher le bouton Dossier parent

# draft
commands_up_button_description = Afficher Dossier parent après Précédent et Suivant sur la ligne de chaque panneau, ou le laisser au fil d’Ariane et à Alt+Haut

# draft
commands_usage_mode = Occupation : ce que montre la carte

# draft
commands_usage_mode_description = Dimensionner les blocs de la carte d’Occupation selon la place qu’ils occupent ou les fichiers qu’ils contiennent, ou les colorer selon la date de leur modification ou le genre de leurs fichiers

# draft
commands_usage_refresh = Mesurer à nouveau

# draft
commands_usage_refresh_description = Mesurer à nouveau ce qu’affiche la vue Occupation

# draft
commands_view = Afficher une vue

# draft
commands_view_button = Afficher ou masquer le bouton d’une vue

# draft
commands_view_button_description = Donner à une vue un bouton à côté de l’adresse, ou le lui retirer ; la vue affichée garde son bouton tant qu’elle est affichée

# draft
commands_view_buttons_reset = Boutons de vue par défaut

# draft
commands_view_buttons_reset_description = Donner un bouton aux vues qui montrent les fichiers tels que listés (liste, grille, colonnes), et à aucune autre

# draft
commands_view_buttons_shown = Afficher les boutons de vue

# draft
commands_view_buttons_shown_description = Afficher les boutons des vues à côté de l’adresse, ou un seul bouton pour toutes, celui de la vue affichée, qui ouvre le menu Affichage

# draft
commands_view_description = Afficher les fichiers du panneau dans une vue

# draft
commands_viewer_reveal = Afficher dans Skwir

# draft
commands_viewer_reveal_description = Ouvrir dans Skwir le dossier du fichier qu’affiche une fenêtre de visionneuse, avec ce fichier sélectionné

# draft
commands_viewer_step = Visionneuse : fichier suivant

# draft
commands_viewer_step_description = Dans une fenêtre de visionneuse, afficher le fichier suivant ou précédent de son dossier, ou des fichiers qui lui ont été donnés

# draft
commands_volume_step = Volume : changer d’un cran

# draft
commands_volume_step_description = Changer d’un cran le volume du lecteur dont le réglage du volume est ouvert

# draft
commands_wrap_lines = Retour à la ligne automatique

# draft
commands_wrap_lines_description = Renvoyer à la ligne les longues lignes d’un texte selon la largeur du volet, ou les laisser se prolonger sur le côté

# draft
commands_zoom = Zoom

# draft
commands_zoom_description = Changer la taille de ce que la vue dimensionne (cases, lignes, échelle d’une carte) : zoomer, dézoomer ou revenir à la taille par défaut

# draft
count_files = { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }

# draft
count_folders = { $count ->
        [one] { $count } dossier
       *[other] { $count } dossiers
    }

# draft
count_items = { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
deleting_already_gone = N’existe déjà plus

# draft
deleting_at_least_empty_folders = Au moins { $folders ->
        [one] { $folders } dossier vide
       *[other] { $folders } dossiers vides
    }

# draft
deleting_at_least_files = Au moins { $size } dans { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }

# draft
deleting_at_least_files_folders = Au moins { $size } dans { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    } et { $folders ->
        [one] { $folders } dossier
       *[other] { $folders } dossiers
    }

# draft
deleting_counting = Décompte…

# draft
deleting_counting_so_far = Décompte… { $size } pour l’instant

# draft
deleting_deleted_with = { $count ->
        [one] Fichier annexe supprimé avec lui :
       *[other] Fichiers annexes supprimés avec lui :
    }
    { $paths }

# draft
deleting_empty_folders = { $folders ->
        [one] { $folders } dossier vide
       *[other] { $folders } dossiers vides
    }

# draft
deleting_files = { $size } dans { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }

# draft
deleting_files_folders = { $size } dans { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    } et { $folders ->
        [one] { $folders } dossier
       *[other] { $folders } dossiers
    }

# draft
deleting_folder = dossier

# draft
deleting_folder_at_least = au moins { $size } · { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }

# draft
deleting_folder_counting = { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }…

# draft
deleting_folder_empty = vide

# draft
deleting_folder_holds = { $size } · { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }

# draft
deleting_from_trash = { $count ->
        [one] Supprimer définitivement { $count } élément de la corbeille ? Cette action est irréversible.
       *[other] Supprimer définitivement { $count } éléments de la corbeille ? Cette action est irréversible.
    }

# draft
deleting_in_folder = Dans { $folder }

# draft
deleting_in_trash = Dans la corbeille

# draft
deleting_in_trash_from = Dans la corbeille, provenant de { $folder }

# draft
deleting_items = { $count ->
        [one] Supprimer définitivement { $count } élément ? Cette action est irréversible.
       *[other] Supprimer définitivement { $count } éléments ? Cette action est irréversible.
    }

# draft
deleting_kept = { $count ->
        [one] Supprimer { $count } élément ? Il ira dans { $trash } ; Skwir ne pourra pas le restaurer.
       *[other] Supprimer { $count } éléments ? Ils iront dans { $trash } ; Skwir ne pourra pas les restaurer.
    }

# draft
deleting_kept_one = Supprimer { $name } ? Il ira dans { $trash } ; Skwir ne pourra pas le restaurer.

# draft
deleting_link = lien

# draft
deleting_list = Éléments à supprimer

# draft
deleting_not_there = n’existe plus

# draft
deleting_noted = { $asked } { $then }.

# draft
deleting_one = Supprimer définitivement { $name } ? Cette action est irréversible.

# draft
deleting_said_and = { $said }, { $fact }

# draft
deleting_said_with = { $count ->
        [one] supprimé avec lui : { $names }
       *[other] supprimés avec lui : { $names }
    }

# draft
deleting_size = { $size }

# draft
deleting_summary = { $place } · { $held }

# draft
deleting_with_metadata = + métadonnées

# draft
dnd_cancel = Annuler

# draft
dnd_cannot_drop_here = Impossible de déposer des fichiers ici

# draft
dnd_copy_dragged = { $count ->
        [1] Copier { $name }
        [one] Copier { $count } élément
       *[other] Copier { $count } éléments
    }

# draft
dnd_copy_here = Copier ici

# draft
dnd_dropped_gone = Les éléments déposés n’existent plus

# draft
dnd_link_dragged = { $count ->
        [1] Lier { $name }
        [one] Lier { $count } élément
       *[other] Lier { $count } éléments
    }

# draft
dnd_link_here = Lier ici

# draft
dnd_move_dragged = { $count ->
        [1] Déplacer { $name }
        [one] Déplacer { $count } élément
       *[other] Déplacer { $count } éléments
    }

# draft
dnd_move_here = Déplacer ici

# draft
dnd_no_other_pane = Il n’y a pas d’autre panneau : divisez d’abord la vue

# draft
dnd_not_copied_to_trash = Impossible de copier des fichiers dans la corbeille : mettez-les plutôt à la corbeille

# draft
dnd_promise_not_written = Ce qui a été déposé n’a pas été écrit dans { $folder } : { $error }

# draft
dock_fullscreen = Plein écran

# draft
dock_more = Plus

# draft
dock_mute = Couper le son

# draft
dock_next = Piste suivante

# draft
dock_play_pause = Lecture / pause

# draft
dock_play_pause_space = Lecture / pause · Espace

# draft
dock_player_said = Lecteur épinglé : { $track }

# draft
dock_position = { $position } / { $duration }

# draft
dock_previous = Piste précédente

# draft
dock_reveal = Afficher cette piste dans son dossier

# draft
dock_stop = Arrêter et fermer

# draft
dock_unmute = Rétablir le son

# draft
drafts_notice = Cette traduction est un brouillon, pas encore entièrement relue.

# draft
drafts_use_english = Utiliser l’anglais

# draft
exclusions_add = Ajouter…

# draft
exclusions_add_answer = Ajouter

# draft
exclusions_add_title = Ajouter une exclusion

# draft
exclusions_added = { $folder } ajouté à { $category }

# draft
exclusions_already = Déjà dans la liste, dans { $category } : choisissez Afficher plutôt que d’en ajouter une deuxième.

# draft
exclusions_asking_title = Laisser les agents lire ces fichiers et dossiers ?

# draft
exclusions_asking_why = Un agent qui pilote Skwir, un module externe à Skwir et un modèle d’IA pourraient alors les lister et lire ce qu’ils contiennent.

# draft
exclusions_badge_absent = Absent de cet ordinateur

# draft
exclusions_badge_changed = Modifiée

# draft
exclusions_badge_moved = Déplacée ici

# draft
exclusions_badge_yours = Ajoutée par vous

# draft
exclusions_beside_placeholder = Cargo.toml, *.csproj

# draft
exclusions_cancel = Annuler

# draft
exclusions_category_about = Ses exclusions valent pour chaque rôle pour lequel vous les cochez ; ses interrupteurs les désactivent toutes d’un coup.

# draft
exclusions_category_deleted = Catégorie { $category } supprimée : ses exclusions sont revenues à leur place

# draft
exclusions_category_made = Catégorie { $category } créée

# draft
exclusions_category_name = Nom

# draft
exclusions_category_placeholder = Travail, Machines virtuelles

# draft
exclusions_category_renamed = Catégorie { $old } renommée en { $new }

# draft
exclusions_category_taken = Une catégorie { $category } existe déjà

# draft
exclusions_category_unnamed = Une catégorie doit avoir un nom

# draft
exclusions_changed_only = Modifiées

# draft
exclusions_choose = Choisir

# draft
exclusions_choose_folder = Choisir un dossier…

# draft
exclusions_copied = { $folder } dupliqué

# draft
exclusions_copied_builtin = { $folder } dupliqué : vous pouvez modifier la copie, celle de Skwir est décochée

# draft
exclusions_create = Créer

# draft
exclusions_draft_beside = Indiquez à côté de quel fichier ou dossier il se trouve : Cargo.toml, *.csproj

# draft
exclusions_draft_beside_path = À côté d’un fichier, donnez un nom (target), pas un chemin

# draft
exclusions_draft_holding = Indiquez le fichier que contient le dossier : .nosearch, CACHEDIR.TAG

# draft
exclusions_draft_pattern = Indiquez ce qu’elle désigne : un nom, un chemin depuis ~ ou /, un glob ou regex:…

# draft
exclusions_edit_title = Modifier l’exclusion

# draft
exclusions_edited = { $folder } modifié

# draft
exclusions_empty_category = Rien encore : Ajouter… place une exclusion ici, tout comme Déplacer vers dans le menu d’une ligne

# draft
exclusions_empty_found = Aucune de ses exclusions n’est affichée

# draft
exclusions_empty_here = Rien de ce qu’elle désigne n’est sur cet ordinateur

# draft
exclusions_excluded_from = Exclus de

# draft
exclusions_exposure_more = Les agents pourront lire { $first }, { $second } et { $more } de plus.

# draft
exclusions_exposure_one = Les agents pourront lire { $folder }.

# draft
exclusions_exposure_two = Les agents pourront lire { $first } et { $second }.

# draft
exclusions_field_beside = Seulement à côté de

# draft
exclusions_field_category = Catégorie

# draft
exclusions_field_holding = Contenant

# draft
exclusions_field_name = Nom

# draft
exclusions_field_pattern = Nom ou chemin

# draft
exclusions_field_what = Ce que c’est

# draft
exclusions_filter_label = Filtrer les exclusions

# draft
exclusions_filter_placeholder = Filtrer par nom, par chemin ou par ce que c’est

# draft
exclusions_fold = Replier

# draft
exclusions_found = { $count ->
        [1] Une exclusion correspond à { $query }
        [one] { $count } exclusion correspond à { $query }
       *[other] { $count } exclusions correspondent à { $query }
    }

# draft
exclusions_heading_count = { $kept ->
        [one] { $kept } exclu sur { $total }
       *[other] { $kept } exclus sur { $total }
    }

# draft
exclusions_heading_count_found = { $shown ->
        [one] { $shown } trouvé
       *[other] { $shown } trouvés
    } sur { $total } · { $kept ->
        [one] { $kept } exclu
       *[other] { $kept } exclus
    }

# draft
exclusions_heading_count_here = { $shown } ici sur { $total } · { $kept ->
        [one] { $kept } exclu
       *[other] { $kept } exclus
    }

# draft
exclusions_heading_said = { $name }, { $kept ->
        [one] { $kept } sur { $total } { $role ->
            [searches] exclu des recherches et des étiquettes
            [agents] tenu à l’écart des agents
           *[index] exclu de l’index
        }
       *[other] { $kept } sur { $total } { $role ->
            [searches] exclus des recherches et des étiquettes
            [agents] tenus à l’écart des agents
           *[index] exclus de l’index
        }
    }{ $narrowed ->
        [here] , { $shown } ici
        [found] , { $shown ->
            [one] { $shown } trouvé
           *[other] { $shown } trouvés
        }
       *[all] {""}
    }{ $folded ->
        [yes] , repliée
       *[no] {""}
    }

# draft
exclusions_hint_add = Entrée l’ajoute pour { $role ->
        [searches] les recherches et les étiquettes
        [agents] les agents
       *[index] l’index
    }

# draft
exclusions_hint_save = Entrée l’enregistre

# draft
exclusions_hint_show = Entrée l’affiche dans la liste

# draft
exclusions_holding = contenant { $file }

# draft
exclusions_holding_placeholder = .nosearch, CACHEDIR.TAG

# draft
exclusions_index = Ce que les recherches laissent de côté, qu’un index leur réponde ou non : { $count ->
        [one] { $count } exclusion
       *[other] { $count } exclusions
    }. Vos Secrets sont tenus hors des index auxquels Skwir peut les signaler.

# draft
exclusions_index_open = Exclusions…

# draft
exclusions_keep_private = Garder privés

# draft
exclusions_kind_beside = Nom à côté d’un fichier

# draft
exclusions_kind_holding = Dossiers contenant un fichier

# draft
exclusions_kind_pattern = Nom ou chemin

# draft
exclusions_kinds_named = Ce qu’elle désigne

# draft
exclusions_let_agents_read = Laisser les agents lire

# draft
exclusions_line_off = { $role ->
        [searches] Pas exclu des recherches et des étiquettes : sa catégorie est désactivée
        [agents] Pas tenu à l’écart des agents : sa catégorie est désactivée
       *[index] Pas exclu de l’index : sa catégorie est désactivée
    }

# draft
exclusions_line_off_under = { $off } · { $under }

# draft
exclusions_line_under = { $what } · { $meaning }

# draft
exclusions_list_named = { $role ->
        [searches] Exclusions des recherches et des étiquettes
        [agents] Exclusions pour les agents
       *[index] Exclusions de l’index
    }

# draft
exclusions_looking = Recherche de ces fichiers et dossiers sur cet ordinateur…

# draft
exclusions_means = Désigne { $means }.

# draft
exclusions_means_here = Désigne { $means }, sur cet ordinateur.

# draft
exclusions_means_not_here = Désigne { $means }, mais pas sur cet ordinateur.

# draft
exclusions_menu_add_here = Ajouter une exclusion ici…

# draft
exclusions_menu_delete = Supprimer

# draft
exclusions_menu_duplicate = Dupliquer

# draft
exclusions_menu_edit = Modifier…

# draft
exclusions_menu_remove = Retirer

# draft
exclusions_menu_rename = Renommer…

# draft
exclusions_menu_reset = Rétablir

# draft
exclusions_more = Plus

# draft
exclusions_more_tooltip = Plus (touche Menu)

# draft
exclusions_mounted_kernel = les systèmes de fichiers du noyau

# draft
exclusions_move_to = Déplacer vers

# draft
exclusions_moved = { $folder } déplacé vers { $category }

# draft
exclusions_names_both = Fichiers et dossiers

# draft
exclusions_names_files = Fichiers

# draft
exclusions_names_folders = Dossiers

# draft
exclusions_names_named = Exclut

# draft
exclusions_never_removed = Les exclusions de Skwir se décochent, elles ne sont jamais retirées

# draft
exclusions_new_category = Nouvelle catégorie…

# draft
exclusions_new_category_title = Nouvelle catégorie

# draft
exclusions_none_changed = Vous n’avez encore modifié aucune des exclusions de Skwir, ni ajouté aucune exclusion.

# draft
exclusions_none_here = Aucune exclusion ici.

# draft
exclusions_none_match = Aucune exclusion ne correspond à { $filter }.

# draft
exclusions_only_here = Seulement sur cet ordinateur

# draft
exclusions_page = Exclusions

# draft
exclusions_path_and_all = { $path } et tout ce qu’il contient

# draft
exclusions_pattern_placeholder = ~/VMs, node_modules, cmake-build-*, regex:…

# draft
exclusions_privacy = Ce que les agents, les modules externes à Skwir et les modèles d’IA ne voient jamais : { $count ->
        [one] { $count } exclusion
       *[other] { $count } exclusions
    }, les secrets de Skwir et les vôtres.

# draft
exclusions_privacy_open = Exclusions…

# draft
exclusions_removed = { $folder } retiré

# draft
exclusions_rename = Renommer

# draft
exclusions_rename_category_title = Renommer la catégorie

# draft
exclusions_reset = { $folder } est rétabli tel que Skwir le fournit

# draft
exclusions_reset_tooltip = Rétablir : tel que Skwir le fournit

# draft
exclusions_role_agents = Agents

# draft
exclusions_role_index = L’index

# draft
exclusions_role_searches = Recherches et étiquettes

# draft
exclusions_save = Enregistrer

# draft
exclusions_show_it = Afficher

# draft
exclusions_show_them = Les afficher

# draft
exclusions_switch_named = { $category } : { $role ->
        [searches] exclure des recherches et des étiquettes
        [agents] tenir à l’écart des agents
       *[index] exclure de l’index
    }

# draft
exclusions_switched_off = { $category } : { $role ->
        [searches] exclusion des recherches et des étiquettes désactivée
        [agents] mise à l’écart des agents désactivée
       *[index] exclusion de l’index désactivée
    }

# draft
exclusions_switched_on = { $category } : { $role ->
        [searches] exclusion des recherches et des étiquettes activée
        [agents] mise à l’écart des agents activée
       *[index] exclusion de l’index activée
    }

# draft
exclusions_ticked = { $folder } est { $role ->
        [searches] exclu des recherches et des étiquettes
        [agents] tenu à l’écart des agents
       *[index] exclu de l’index
    }

# draft
exclusions_ticked_off = { $folder } coché ; sa catégorie est désactivée pour { $role ->
        [searches] les recherches et les étiquettes
        [agents] les agents
       *[index] l’index
    }

# draft
exclusions_unfold = Déplier

# draft
exclusions_unreadable = { $count ->
        [one] Impossible à lire, donc sans effet : { $problems }
       *[other] Impossibles à lire, donc sans effet : { $problems }
    }

# draft
exclusions_unreadable_others = { $count ->
        [one] { $count } autre
       *[other] { $count } autres
    }

# draft
exclusions_unticked = { $folder } n’est plus { $role ->
        [searches] exclu des recherches et des étiquettes
        [agents] tenu à l’écart des agents
       *[index] exclu de l’index
    }

# draft
exclusions_unticked_off = { $folder } décoché ; sa catégorie est désactivée pour { $role ->
        [searches] les recherches et les étiquettes
        [agents] les agents
       *[index] l’index
    }

# draft
exclusions_what_placeholder = Machines virtuelles

# draft
finishing_about = Fin du travail en cours

# draft
finishing_about_asks = Ouvrez Skwir pour répondre

# draft
finishing_about_paused = { $what } : en pause

# draft
finishing_about_stopped = { $title } : arrêté

# draft
finishing_about_waiting = En attente de son tour

# draft
finishing_about_waits_for_server = En attente de son serveur

# draft
finishing_actions = { $count ->
        [one] { $count } opération
       *[other] { $count } opérations
    }

# draft
finishing_title = Fin du travail en cours

# draft
finishing_title_asks = Une opération attend une réponse

# draft
finishing_title_count = { $count ->
        [one] { $count } opération à terminer
       *[other] { $count } opérations à terminer
    }

# draft
finishing_title_stopped = Une opération s’est arrêtée

# draft
finishing_title_waits_for_server = En attente du serveur

# draft
fonts_system = la police du système

# draft
form_back = Précédent

# draft
form_cancel = Annuler

# draft
form_choices = Choix

# draft
form_choose = Choisir…

# draft
form_fewer_options = Moins d’options

# draft
form_folders = Dossiers

# draft
form_icon_archive = Archive

# draft
form_icon_bookmark = Signet

# draft
form_icon_calendar = Calendrier

# draft
form_icon_code = Code

# draft
form_icon_comment = Commentaire

# draft
form_icon_copy = Copier

# draft
form_icon_crop = Recadrer

# draft
form_icon_cube = Modèle 3D

# draft
form_icon_cut = Couper

# draft
form_icon_document = Document

# draft
form_icon_external = Ouvrir ailleurs

# draft
form_icon_eye = Voir

# draft
form_icon_file_plus = Nouveau fichier

# draft
form_icon_filter = Filtrer

# draft
form_icon_folder = Dossier

# draft
form_icon_folder_plus = Nouveau dossier

# draft
form_icon_globe = Web

# draft
form_icon_grid = Grille

# draft
form_icon_history = Historique

# draft
form_icon_home = Dossier personnel

# draft
form_icon_image = Image

# draft
form_icon_info = Informations

# draft
form_icon_keyboard = Clavier

# draft
form_icon_layers = Calques

# draft
form_icon_link = Lien

# draft
form_icon_lock = Verrou

# draft
form_icon_mail = Courriel

# draft
form_icon_map = Carte

# draft
form_icon_move = Déplacer

# draft
form_icon_music = Musique

# draft
form_icon_network = Réseau

# draft
form_icon_none = Aucune icône

# draft
form_icon_open = Ouvrir

# draft
form_icon_paste = Coller

# draft
form_icon_pin = Épingler

# draft
form_icon_play = Lire

# draft
form_icon_plugin = Module

# draft
form_icon_power = Alimentation

# draft
form_icon_printer = Imprimante

# draft
form_icon_reading = Lecture

# draft
form_icon_refresh = Actualiser

# draft
form_icon_rename = Renommer

# draft
form_icon_search = Rechercher

# draft
form_icon_settings = Paramètres

# draft
form_icon_shelf = Étagère

# draft
form_icon_shuffle = Lecture aléatoire

# draft
form_icon_sliders = Régler

# draft
form_icon_sort = Trier

# draft
form_icon_star = Étoile

# draft
form_icon_tag = Étiquette

# draft
form_icon_terminal = Terminal

# draft
form_icon_trash = Corbeille

# draft
form_icon_usage = Occupation du disque

# draft
form_icon_video = Vidéo

# draft
form_icon_volume = Son

# draft
form_icon_warning = Avertissement

# draft
form_icons = Icônes

# draft
form_icons_filter = Filtrer les icônes

# draft
form_icons_filter_label = Filtrer les icônes

# draft
form_icons_own = De Skwir

# draft
form_icons_theme = Du bureau

# draft
form_keys = Entrée pour confirmer, Échap pour annuler

# draft
form_more_options = Plus d’options ({ $count })

# draft
form_nothing_matches = Aucune correspondance

# draft
form_pair_add = Ajouter

# draft
form_pair_name = Nom

# draft
form_pair_name_of = { $field } : nom

# draft
form_pair_remove = Retirer

# draft
form_pair_value = Valeur

# draft
form_pair_value_of = { $field } : valeur

# draft
form_required = { $field } *

# draft
form_rows_shown = { $first }–{ $last } sur { $count } : les flèches font défiler la suite

# draft
form_save_in_folder = Enregistré dans le dossier { $folder }, sous le nom { $name }

# draft
form_save_named = Sous le nom { $name }

# draft
form_save_no_folder = Il n’y a pas de dossier { $path }

# draft
form_save_refused = { $name } ne peut pas être enregistré : { $why }

# draft
form_save_there_already = { $name } existe déjà ici : à l’enregistrement, il vous sera demandé s’il faut le remplacer

# draft
form_save_whole_path = Tapez le chemin complet du dossier, depuis la racine ou depuis ~

# draft
form_secret_forget = Oublier

# draft
form_secret_kept = Déjà enregistré : tapez-en un autre pour le remplacer

# draft
form_secret_not_set = Non défini

# draft
form_suggestions = Suggestions

# draft
form_type_to_filter = Tapez pour filtrer

# draft
form_unfold_folders = Dossiers

# draft
form_waiting_keys = Échap pour annuler

# draft
format_dimensions = { $width } × { $height }

# draft
format_facts = { $first } · { $then }

# draft
format_left_few_seconds = encore quelques secondes

# draft
format_left_hours = encore environ { $hours } h

# draft
format_left_hours_minutes = encore environ { $hours } h { $minutes } min

# draft
format_left_minutes = encore environ { $minutes } min

# draft
format_left_more_than_a_day = encore plus d’un jour

# draft
format_left_seconds = encore environ { $seconds } s

# draft
format_number = { $count }

# draft
format_speed = { $size }/s

# draft
format_today = Aujourd’hui à { $time }

# draft
format_took_hours = { $hours } h

# draft
format_took_hours_minutes = { $hours } h { $minutes } min

# draft
format_took_minutes = { $minutes } min

# draft
format_took_minutes_seconds = { $minutes } min { $seconds } s

# draft
format_took_seconds = { $seconds } s

# draft
format_weekday_time = { $weekday } à { $time }

# draft
format_yesterday = Hier à { $time }

# draft
fullscreen_controls = Commandes

# draft
fullscreen_kept_on = Affichage d’un film ou d’un diaporama

# draft
fullscreen_slideshow_ended = Le diaporama s’est arrêté à la dernière image

# draft
fullscreen_slideshow_pictures = Un diaporama ne montre que des images

# draft
glyphs_missing = Aucune police installée n’a les lettres d’un texte affiché ici : elles s’affichent comme des carrés. Installez { $font } pour les lire : le guide de Skwir indique son paquet sur chaque système.

# draft
glyphs_missing_letter = Aucune police installée n’a les lettres d’un texte affiché ici (la première est { $letter }) : elles s’affichent comme des carrés. Installez une police qui les a : le guide de Skwir indique les paquets Noto sur chaque système.

# draft
grid_caption_accessed_description = Sous chaque nom de la grille, la date du dernier accès à l’élément, telle que le système la garde.

# draft
grid_caption_accessed_title = Dernier accès sous les noms

# draft
grid_caption_created_description = Sous chaque nom de la grille, la date de création de l’élément, là où le système la garde.

# draft
grid_caption_created_title = Création sous les noms

# draft
grid_caption_deleted_description = Sous chaque nom de la grille, la date de mise à la corbeille du fichier, là où sont listés les fichiers de la corbeille.

# draft
grid_caption_deleted_title = Suppression sous les noms

# draft
grid_caption_dimensions_description = Sous chaque nom de la grille, la taille d’une image en pixels, là où un module la lit.

# draft
grid_caption_dimensions_title = Dimensions sous les noms

# draft
grid_caption_duration_description = Sous chaque nom de la grille, la durée d’un son ou d’un film, là où un module la lit.

# draft
grid_caption_duration_title = Durée sous les noms

# draft
grid_caption_folder_description = Sous chaque nom de la grille, le dossier qui contient l’élément, là où sont listés des fichiers de nombreux dossiers : une recherche, une étiquette, l’Étagère, Récents.

# draft
grid_caption_folder_title = Dossier sous les noms

# draft
grid_caption_kind_description = Sous chaque nom de la grille, le genre du fichier, comme Image ou Document.

# draft
grid_caption_kind_title = Genre sous les noms

# draft
grid_caption_matched_description = Sous chaque nom de la grille, dans une recherche de mots dans les fichiers, où ils ont été trouvés dans le document : la première page, diapositive ou le premier chapitre qui les contient.

# draft
grid_caption_matched_title = Correspondance sous les noms

# draft
grid_caption_modified_description = Sous chaque nom de la grille, la date de dernière modification de l’élément.

# draft
grid_caption_modified_title = Modification sous les noms

# draft
grid_caption_owner_description = Sous chaque nom de la grille, le propriétaire de l’élément.

# draft
grid_caption_owner_title = Propriétaire sous les noms

# draft
grid_caption_rating_description = Sous chaque nom de la grille, les étoiles données à l’élément, là où ses annotations sont gardées.

# draft
grid_caption_rating_title = Note sous les noms

# draft
grid_caption_size_description = Sous chaque nom de la grille, la taille du fichier, ou le nombre de fichiers que contient un emplacement.

# draft
grid_caption_size_title = Taille sous les noms

# draft
grid_caption_tags_description = Sous chaque nom de la grille, une ligne des étiquettes de l’élément, autant qu’il en tient, puis des points de suspension.

# draft
grid_caption_tags_more = Les étiquettes ne sont alors plus dessinées sur l’image.

# draft
grid_caption_tags_title = Étiquettes sous les noms

# draft
grid_caption_taken_description = Sous chaque nom de la grille, la date de prise de vue d’une photo ou d’un film, selon l’horloge de son appareil, là où un module la lit.

# draft
grid_caption_taken_title = Prise de vue sous les noms

# draft
grid_caption_type_description = Sous chaque nom de la grille, le type du fichier, comme Document PDF.

# draft
grid_caption_type_title = Type sous les noms

# draft
grid_caption_vcs_description = Sous chaque nom de la grille, ce que Git dit de l’élément dans un dépôt : modifié, indexé, nouveau, en conflit ou ignoré.

# draft
grid_caption_vcs_title = État Git sous les noms

# draft
history_being_put_back = Rétablissement en cours…

# draft
history_being_undone = Annulation en cours…

# draft
history_empty = Rien à annuler pour l’instant

# draft
history_go_to = Aller à : { $title }

# draft
history_held_done = Annulez d’abord { $title } : cette action a touché à ce que celle-ci a fait

# draft
history_held_for_good = { $title } a supprimé définitivement ce que celle-ci a fait

# draft
history_held_running = { $title } est en cours et touche à ce que celle-ci a fait

# draft
history_held_undone = Rétablissez d’abord { $title } : cette action a touché à ce que celle-ci a fait

# draft
history_held_waiting = { $title } attend son tour et touche à ce que celle-ci a fait

# draft
history_name = Historique des annulations

# draft
history_never = Impossible à annuler

# draft
history_no_longer = N’est plus dans l’historique

# draft
history_nothing_to_undo = Rien à annuler

# draft
history_once_ended = Sera annulée une fois terminée

# draft
history_redo = Rétablir

# draft
history_row_heard_state = { $title }, { $state }

# draft
history_row_heard_state_why = { $title }, { $state }, { $why }

# draft
history_row_heard_why = { $title }, { $why }

# draft
history_state_running = en cours

# draft
history_state_undone = annulée

# draft
history_state_waiting = en attente

# draft
history_undo = Annuler

# draft
history_undo_footer = Annuler

# draft
history_undo_tip = Annuler : { $title }

# draft
history_undo_tip_once = Annuler : { $title } (une fois l’action terminée)

# draft
history_undo_with = { $count ->
        [1] Annuler les deux
        [one] Annuler avec { $count } suivante
       *[other] Annuler avec les { $count } suivantes
    }

# draft
history_undone_already = Déjà annulé

# draft
history_view_copy_hash = Copier l’empreinte

# draft
history_view_copy_short_hash = Copier l’empreinte courte

# draft
history_view_copy_summary = Copier le résumé

# draft
history_view_ref_current = { $name } (branche actuelle)

# draft
history_view_ref_remote = { $name } (distante)

# draft
history_view_ref_tag = étiquette { $name }

# draft
history_view_refs = { $names }

# draft
history_view_the_hash = l’empreinte du commit

# draft
history_view_the_short_hash = l’empreinte courte du commit

# draft
history_view_the_summary = le résumé du commit

# draft
history_with_keys = { $tip } ({ $keys })

# draft
icons_badge_pause = Mettre en pause

# draft
icons_badge_paused_tip = En pause · cliquez pour lire

# draft
icons_badge_play = Lire

# draft
icons_badge_playing_tip = Lecture en cours · cliquez pour mettre en pause

# draft
icons_plays_paused = en pause

# draft
icons_plays_playing = en lecture

# draft
icons_too_large = L’icône dépasse la limite de { $size } des aperçus

# draft
inspector_cell_said = { $column } : { $cell }

# draft
inspector_chapter_refused = Saisissez un numéro de chapitre de 1 à { $last }

# draft
inspector_collapse_all = Tout replier

# draft
inspector_expand_all = Tout déplier

# draft
inspector_find = Rechercher…

# draft
inspector_find_hex = Texte, ou hexadécimal : 00 ff 7a

# draft
inspector_find_hint = Entrée pour l’occurrence suivante

# draft
inspector_full_width = Pleine largeur

# draft
inspector_go_to_chapter = Aller au chapitre

# draft
inspector_hex_row = { $cells }

# draft
inspector_history_heading = { $names } · { $day }

# draft
inspector_history_names = { $names }

# draft
inspector_jump = Aller à l’octet

# draft
inspector_lines = { $count ->
        [one] { $count } ligne
       *[other] { $count } lignes
    }

# draft
inspector_lines_so_far = { $count ->
        [one] { $count } ligne
       *[other] { $count } lignes
    }…

# draft
inspector_next_page = Page suivante · ]

# draft
inspector_next_page_name = Page suivante

# draft
inspector_next_section = Section suivante · ]

# draft
inspector_next_section_name = Section suivante

# draft
inspector_no_earlier_match = Aucune occurrence précédente dans ce chapitre

# draft
inspector_no_label = Aucun lien ne porte ce repère

# draft
inspector_no_link = Aucun lien visible

# draft
inspector_no_match = Aucune occurrence dans cette section

# draft
inspector_page_printed_refused = Saisissez un numéro de page imprimé dans le livre, de { $first } à { $last }

# draft
inspector_previous_page = Page précédente · [

# draft
inspector_previous_page_name = Page précédente

# draft
inspector_previous_section = Section précédente · [

# draft
inspector_previous_section_name = Section précédente

# draft
inspector_text_size = Taille du texte

# draft
inspector_text_size_default = Comme dans Paramètres

# draft
inspector_too_deep = Ouvrez ce fichier lui-même pour aller plus loin

# draft
inspector_unit_chapters = Chapitres

# draft
inspector_unpacked = { $size } une fois décompressé

# draft
inspector_wrap_lines = Retour à la ligne automatique

# draft
keep_tabs_asked_setting = Si Skwir a demandé, la première fois que vous avez quitté avec plusieurs onglets ouverts, de les rouvrir la fois suivante

# draft
keep_tabs_close = Fermer

# draft
keep_tabs_close_keys = Entrée pour garder et fermer

# draft
keep_tabs_detail = Skwir ouvrira les fenêtres et les onglets que vous laissez ouverts à chaque démarrage. Vous pouvez changer cela dans Paramètres › Général › Démarrage.

# draft
keep_tabs_keep_and_close = Garder et fermer

# draft
keep_tabs_keep_and_quit = Garder et quitter

# draft
keep_tabs_question = { $count ->
        [one] Garder votre onglet pour la prochaine fois ?
       *[other] Garder vos { $count } onglets pour la prochaine fois ?
    }

# draft
keep_tabs_quit = Quitter

# draft
keep_tabs_quit_keys = Entrée pour garder et quitter

# draft
keymap_anywhere = Partout

# draft
keymap_choose = { $title }…

# draft
keymap_conditions = { $conditions }

# draft
keymap_flag_choosing = pendant que la fenêtre répond à la boîte de dialogue d’un autre programme

# draft
keymap_flag_completes = quand la saisie peut être complétée

# draft
keymap_flag_creates = là où de nouveaux emplacements peuvent être créés

# draft
keymap_flag_dir = sur un dossier

# draft
keymap_flag_drops = là où des fichiers peuvent être déposés

# draft
keymap_flag_empty = sans sélection

# draft
keymap_flag_file = sur un fichier

# draft
keymap_flag_filtered = filtré par nom

# draft
keymap_flag_floats = quand un panneau s’affiche par-dessus les fichiers

# draft
keymap_flag_folder = dans un dossier

# draft
keymap_flag_folders = dans l’arborescence

# draft
keymap_flag_labelling = quand les liens portent des repères

# draft
keymap_flag_lists = quand sa liste est affichée

# draft
keymap_flag_offers = quand un champ propose une suggestion

# draft
keymap_flag_opens = là où Entrée a un effet propre à l’emplacement

# draft
keymap_flag_package = sur un paquet

# draft
keymap_flag_place = sur une étiquette ou un autre emplacement

# draft
keymap_flag_planning = pendant l’élaboration d’un plan

# draft
keymap_flag_plays = pendant qu’une vidéo ou un son parmi eux est affiché

# draft
keymap_flag_reference = dans un champ qui dit ce qu’il accepte

# draft
keymap_flag_refs = là où retirer laisse les fichiers en place

# draft
keymap_flag_restores = dans la corbeille

# draft
keymap_flag_search = dans une recherche

# draft
keymap_flag_selection = avec une sélection

# draft
keymap_flag_single = un seul élément sélectionné

# draft
keymap_flag_split = vue divisée

# draft
keymap_flag_sweep = quand la sélection suit le curseur

# draft
keymap_flag_typing = pendant qu’un nom est tapé pour trouver un fichier

# draft
keymap_flag_unplayed = dans le coup d’œil ou la visionneuse avant la lecture

# draft
keymap_flag_walks = dans le coup d’œil ou la visionneuse

# draft
keymap_go_home = Aller au dossier personnel

# draft
keymap_go_to = Aller à { $folder }

# draft
keymap_key_alt = Alt

# draft
keymap_key_backspace = Retour arrière

# draft
keymap_key_ctrl = Ctrl

# draft
keymap_key_delete = Suppr

# draft
keymap_key_end = Fin

# draft
keymap_key_enter = Entrée

# draft
keymap_key_escape = Échap

# draft
keymap_key_fn = Fn

# draft
keymap_key_function = F{ $number }

# draft
keymap_key_home = Début

# draft
keymap_key_insert = Inser

# draft
keymap_key_menu = Menu

# draft
keymap_key_page_down = Page suiv.

# draft
keymap_key_page_up = Page préc.

# draft
keymap_key_shift = Maj

# draft
keymap_key_space = Espace

# draft
keymap_key_super = Super

# draft
keymap_key_tab = Tab

# draft
keymap_not = sauf { $condition }

# draft
keymap_place_about = À propos de Skwir

# draft
keymap_place_activity = Activité

# draft
keymap_place_address = Barre d’adresse

# draft
keymap_place_bulk = Renommage en lot

# draft
keymap_place_bulk_case = Casse du renommage en lot

# draft
keymap_place_choose = Choix dans une liste

# draft
keymap_place_chooser = Boîte de dialogue d’un autre programme

# draft
keymap_place_confirm = Dialogues de confirmation

# draft
keymap_place_form = Formulaires

# draft
keymap_place_fullscreen = Aperçu en plein écran

# draft
keymap_place_image = Aperçu d’image

# draft
keymap_place_inspector = Aperçus structurés

# draft
keymap_place_map = Aperçu de carte

# draft
keymap_place_media = Lecteur multimédia

# draft
keymap_place_member = Fichier affiché depuis une archive ou un message

# draft
keymap_place_members = Fichiers d’une archive ou d’un message

# draft
keymap_place_menu = Menu contextuel

# draft
keymap_place_modal = Dialogues

# draft
keymap_place_model = Aperçu de modèle 3D

# draft
keymap_place_palette = Palette de commandes

# draft
keymap_place_pane = Liste des fichiers

# draft
keymap_place_peek = Coup d’œil

# draft
keymap_place_player = Lecteur épinglé

# draft
keymap_place_preview = Documents et aperçus structurés

# draft
keymap_place_preview_find = Recherche dans l’aperçu

# draft
keymap_place_reader = Lecteur de documents

# draft
keymap_place_review = Revue du plan

# draft
keymap_place_settings = Paramètres

# draft
keymap_place_shortcuts = Aperçu des raccourcis

# draft
keymap_place_sidebar = Barre latérale

# draft
keymap_place_slideshow = Image en plein écran

# draft
keymap_place_tag_editor = Éditeur d’étiquettes

# draft
keymap_place_terminal = Terminal

# draft
keymap_place_text = Texte dans l’aperçu

# draft
keymap_place_timeline = Chronologie

# draft
keymap_place_toolbars = Barres d’outils

# draft
keymap_place_view_buttons = Boutons de vue

# draft
keymap_place_viewer = Visionneuse de fichiers

# draft
keymap_place_volume = Volume

# draft
keymap_place_with_conditions = { $place } ({ $conditions })

# draft
keymap_places = { $places }

# draft
keymap_view = Vue { $view }

# draft
keymap_views = Vues

# draft
keys_add_anywhere = Partout dans la fenêtre

# draft
keys_add_tip = Ajouter un raccourci

# draft
keys_anywhere = Partout

# draft
keys_arg_is_a_number = { $argument } doit être un nombre

# draft
keys_arg_needed = { $argument } est nécessaire

# draft
keys_arg_unreadable = { $argument } : { $error }

# draft
keys_back_to_list = Revenir à la liste

# draft
keys_cancel = Annuler

# draft
keys_chip_conditions = { $conditions }. { $tip }

# draft
keys_chip_default = Cliquez pour le modifier ou le retirer.

# draft
keys_chip_hidden = Ne l’exécute plus : votre raccourci a pris ces touches. Cliquez pour le restaurer.

# draft
keys_chip_yours = Le vôtre. Cliquez pour le modifier ou le retirer.

# draft
keys_choose_first = Choisissez d’abord ce que les touches exécutent

# draft
keys_edit_as_records = Modifier les enregistrements

# draft
keys_esc_is_a_key = Ici, Échap est aussi une touche : pour annuler, cliquez sur Annuler.

# draft
keys_filter = Filtrer par action ou par touches

# draft
keys_find = Rechercher par touches

# draft
keys_find_clear = Effacer

# draft
keys_found_place = Clavier : { $place }

# draft
keys_free = Libérer ces touches

# draft
keys_heading_add = Nouveau raccourci pour { $action } · { $place }

# draft
keys_heading_change = { $keys } pour { $action } · { $place }

# draft
keys_heading_find = Trouver les actions d’une touche

# draft
keys_heading_reset = Retour aux touches de Skwir pour { $action } · { $place }

# draft
keys_heading_restore = { $keys } n’exécute plus { $action } · { $place }

# draft
keys_inside = Touches des boîtes de dialogue et des menus ({ $count })

# draft
keys_needs_a_key = { $action } a besoin d’un raccourci : donnez-lui-en d’abord un autre

# draft
keys_needs_a_key_in = { $action } a besoin d’un raccourci dans { $place } : donnez-lui-en d’abord un autre

# draft
keys_new_another = Autre commande

# draft
keys_new_arguments = Ses arguments

# draft
keys_new_cancel = Annuler

# draft
keys_new_keys = Les touches

# draft
keys_new_optional = facultatif

# draft
keys_new_press = Appuyer sur les touches…

# draft
keys_new_runs = Ce que les touches exécutent

# draft
keys_new_save = Enregistrer

# draft
keys_new_shortcut = Nouveau raccourci…

# draft
keys_new_where = Où elles fonctionnent

# draft
keys_no_action_matches = Aucune action ne correspond à { $filter }.

# draft
keys_no_changed_matches = Aucun raccourci que vous avez modifié ne correspond à { $filter }.

# draft
keys_no_shortcut_matches = Aucun raccourci ne correspond à { $filter }.

# draft
keys_none_changed = Vous n’avez encore modifié aucun raccourci.

# draft
keys_none_has_keys = Aucune action n’a ces touches.

# draft
keys_not_kept = Ces touches ne peuvent pas être enregistrées

# draft
keys_note_besides = { $keys } exécute toujours { $action } dans { $place }.

# draft
keys_note_deeper = Dans { $place }, { $keys } exécute toujours { $action } : les touches propres à un endroit passent en premier.

# draft
keys_note_deeper_many = { $count ->
       *[other] { $keys } garde son action dans { $count } endroits qui lui en donnent une ({ $some }) : les touches propres à un endroit passent en premier.
    }

# draft
keys_note_deeper_more = { $count ->
        [one] { $count } autre
       *[other] { $count } autres
    }

# draft
keys_note_elsewhere = Ailleurs, { $keys } exécute toujours { $action }.

# draft
keys_note_fields = Dans un champ de texte, { $keys } saisit toujours son caractère : un champ garde ses caractères.

# draft
keys_note_has = Cette action a déjà { $keys } ici.

# draft
keys_note_lost = { $keys } cesse aussi d’exécuter { $action } ({ $place }).

# draft
keys_note_replaces = { $keys } exécute actuellement { $action } ({ $place }) : le vôtre le remplace à cet endroit.

# draft
keys_note_typing = Une lettre attribuée dans la liste des fichiers n’y sert plus à taper un nom pour l’atteindre ; / trouve alors un nom.

# draft
keys_note_waiting = Votre raccourci pour { $action } attend son module sur { $keys } : quand celui-ci reviendra, le plus récent des deux s’exécutera.

# draft
keys_note_waiting_goes = Votre raccourci pour { $action }, qui attend son module sur { $keys }, disparaît : le vôtre prend ces touches à cet endroit.

# draft
keys_press_again = Appuyer de nouveau

# draft
keys_press_first = Appuyez d’abord sur les touches

# draft
keys_press_next = puis la touche suivante…

# draft
keys_press_prompt = Appuyez sur les touches…

# draft
keys_press_to_find = Appuyez sur les touches à chercher…

# draft
keys_remove = Retirer ces touches

# draft
keys_reset_detail = Ses touches redeviennent celles de Skwir, et vos raccourcis qui les avaient prises disparaissent.

# draft
keys_reset_save = Revenir aux touches de Skwir

# draft
keys_reset_tip = Revenir aux touches de Skwir

# draft
keys_restore = Restaurer

# draft
keys_restore_freed = Vous avez libéré ces touches. Les restaurer les rend à leur action.

# draft
keys_restore_hider = Votre raccourci pour { $action } a pris ces touches. Les restaurer le supprime.

# draft
keys_save = Enregistrer

# draft
keys_search_commands = Rechercher une commande

# draft
keys_show_all = Toutes les actions

# draft
keys_show_changed = Modifiées par vous

# draft
keys_show_changed_count = Modifiées par vous ({ $count })

# draft
keys_show_keyed = Avec raccourci

# draft
keys_then_another = Puis une autre touche

# draft
keys_type_placeholder = ctrl-shift-n, ou g h pour une touche après l’autre

# draft
keys_type_them = Les saisir

# draft
keys_waiting = { $count ->
        [1] Un de vos raccourcis attend un module désactivé : il reviendra avec lui.
        [one] { $count } de vos raccourcis attend un module désactivé : il reviendra avec lui.
       *[other] { $count } de vos raccourcis attendent des modules désactivés : ils reviendront avec eux.
    }

# draft
keys_without_keys = Sans raccourci

# draft
layout_close_left = Fermer le panneau de gauche

# draft
layout_close_lower = Fermer le panneau du bas

# draft
layout_close_right = Fermer le panneau de droite

# draft
layout_close_upper = Fermer le panneau du haut

# draft
layout_not_member = { $value } n’est pas une position possible pour l’aperçu d’un fichier d’une archive

# draft
layout_not_panes = { $value } n’est pas une disposition possible des panneaux

# draft
layout_not_preview = { $value } n’est pas une position possible pour l’aperçu

# draft
layout_split_rows = Diviser en panneaux superposés

# draft
layout_split_side = Diviser en panneaux côte à côte

# draft
leaving_editing_close = Terminer la modification et fermer

# draft
leaving_editing_detail = Skwir ne chiffre ce que vous y enregistrez que tant qu’il est ouvert. Enregistrez vos modifications et fermez d’abord l’application : tout ce qui y serait enregistré ensuite est perdu.

# draft
leaving_editing_keys = Entrée pour terminer la modification

# draft
leaving_editing_question = Encore en cours de modification : { $files }

# draft
leaving_editing_quit = Terminer la modification et quitter

# draft
links_inside_folder = { $path } est un dossier de { $container }

# draft
links_inside_missing = { $container } ne contient pas { $path }

# draft
links_inside_out = Ce lien mène hors de { $container }

# draft
links_inside_unlisted = Ce lien désigne un fichier à l’intérieur de { $container }, dont les fichiers ne sont pas listés ici pour qu’il puisse être suivi

# draft
links_no_anchor = { $file } ne contient pas de { $anchor }

# draft
links_no_file = Ce lien ne désigne pas de fichier

# draft
links_not_there = { $name } est introuvable

# draft
links_nowhere = Ce lien ne mène à rien qui puisse être ouvert

# draft
links_only_addresses = Seuls les liens web et de courriel s’ouvrent d’ici

# draft
links_open_failed = Impossible d’ouvrir le lien : { $error }

# draft
links_to_page = Page { $page }

# draft
list_column_accessed_description = Afficher la date du dernier accès à chaque élément, telle que le système la garde.

# draft
list_column_created_description = Afficher la date de création de chaque élément, là où le système la garde.

# draft
list_column_deleted_description = Afficher la date de mise à la corbeille de chaque fichier, là où sont listés les fichiers de la corbeille.

# draft
list_column_dimensions_description = Afficher la taille des images en pixels, là où un module la lit.

# draft
list_column_duration_description = Afficher la durée des sons et des films, là où un module la lit.

# draft
list_column_folder_description = Afficher le dossier où se trouve chaque fichier, là où sont listés des fichiers de nombreux dossiers : une recherche, une étiquette, l’Étagère, Récents.

# draft
list_column_folder_more = C’est la dernière colonne à céder la place.

# draft
list_column_kind_description = Afficher le genre de chaque fichier, comme Image ou Document.

# draft
list_column_matched_description = Dans une recherche de mots dans les fichiers, afficher où ils ont été trouvés dans chaque document : la première page, diapositive ou le premier chapitre qui les contient, et combien d’autres aussi.

# draft
list_column_modified_description = Afficher la date de dernière modification de chaque élément.

# draft
list_column_owner_description = Afficher le propriétaire de chaque élément.

# draft
list_column_rating_description = Afficher les étoiles données à chaque fichier, là où ses annotations sont gardées.

# draft
list_column_rating_more = C’est la première colonne à céder la place dans un panneau étroit.

# draft
list_column_size_description = Afficher la taille des fichiers.

# draft
list_column_taken_description = Afficher la date de prise de vue des photos et des films, selon l’horloge de leur appareil, là où un module la lit.

# draft
list_column_type_description = Afficher le type de chaque fichier, comme Document PDF.

# draft
list_column_vcs_description = Afficher ce que Git dit de chaque fichier dans un dépôt : modifié, indexé, nouveau, en conflit ou ignoré, et pour un dossier, ce qu’il contient.

# draft
list_header_ascending = { $label } ▲

# draft
list_header_descending = { $label } ▼

# draft
list_type_place = Emplacement

# draft
loading_cancel = Annuler

# draft
loading_cancel_back = Arrêter l’ouverture et revenir en arrière

# draft
loading_cancel_home = Arrêter l’ouverture et aller au dossier personnel

# draft
loading_disconnect = Se déconnecter

# draft
loading_disconnect_tip = Libérer le serveur, comme le fait Éjecter dans la barre latérale

# draft
loading_go_back = Revenir

# draft
loading_go_back_tip = Précédent

# draft
loading_go_home = Dossier personnel

# draft
loading_go_home_tip = Aller au dossier personnel

# draft
loading_location = Chargement de l’emplacement…

# draft
loading_location_read = Chargement de l’emplacement… { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
loading_not_answering = { $name } ne répond pas…

# draft
loading_opening = Ouverture { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }…

# draft
loading_partly_failed = Une partie de cet emplacement n’a pas pu être lue : { $error }

# draft
loading_searching = Recherche en cours…

# draft
map_background = Fond de carte

# draft
map_file_tiles_failed = Les tuiles de carte de ce fichier n’ont pas pu être lues : { $error }

# draft
map_holds = { $holds }

# draft
map_holds_areas = { $count ->
        [one] { $count } zone
       *[other] { $count } zones
    }

# draft
map_holds_lines = { $count ->
        [one] { $count } ligne
       *[other] { $count } lignes
    }

# draft
map_holds_nothing = Rien n’a de position

# draft
map_holds_places = { $count ->
        [one] { $count } lieu
       *[other] { $count } lieux
    }

# draft
map_manage_backgrounds = Gérer les fonds de carte…

# draft
map_manage_backgrounds_tip = Gérer les fonds de carte

# draft
map_no_streets = Ce fond de carte ne dessine pas les rues ; un autre peut les montrer

# draft
map_open_external = Ouvrir dans Cartes

# draft
map_open_failed = Aucune application n’ouvre les positions géographiques : { $error }

# draft
map_point_end = Arrivée

# draft
map_point_of = { $name }, { $index } sur { $count }

# draft
map_point_picture = Photo

# draft
map_point_place = Lieu

# draft
map_point_said = { $point }, { $at }

# draft
map_point_start = Départ

# draft
map_point_stop = Arrêt

# draft
map_point_track = Trace

# draft
map_said = Carte : { $name }

# draft
map_said_holds = { $holds }. Page suiv. et Page préc. passent d’un lieu à l’autre, les flèches déplacent la carte, les touches de zoom changent son échelle, Ctrl+0 l’ajuste de nouveau

# draft
map_tiles_failed = Les tuiles de la carte n’ont pas pu être chargées : { $error }

# draft
map_tiles_not_a_picture = la tuile n’est pas une image

# draft
map_view_area = Cette zone

# draft
map_view_area_tip = Rechercher les photos et vidéos de ce dossier et de ses sous-dossiers prises dans la zone affichée

# draft
map_view_figure = Carte

# draft
map_view_figure_said = { $said }. Page suiv. et Page préc. passent d’un lieu à l’autre

# draft
map_view_fit = Ajuster la carte à ses fichiers · Début

# draft
map_view_gather = Regrouper de nouveau en un nombre les fichiers d’un même lieu

# draft
map_view_nothing = Rien ici n’indique où il se trouve

# draft
map_view_nothing_detail = Aucune photo ni trace de cet emplacement n’a de position. Les photos en gardent une quand l’appareil savait où il se trouvait.

# draft
map_view_placed = { $placed ->
        [one] { $placed } fichier placé
       *[other] { $placed } fichiers placés
    }

# draft
map_view_placed_without = { $placed ->
        [one] { $placed } fichier placé
       *[other] { $placed } fichiers placés
    } · { $without } sans position

# draft
map_view_placing = Placement… { $placed ->
        [one] { $placed } fichier placé
       *[other] { $placed } fichiers placés
    } · { $looked ->
        [one] { $looked } examiné sur { $candidates }
       *[other] { $looked } examinés sur { $candidates }
    }

# draft
map_view_search_subfolders = Rechercher dans les sous-dossiers

# draft
map_view_spread = Répartir autour de leur lieu les fichiers d’un même lieu, dans l’ordre de prise de vue

# draft
map_view_subfolders = Sous-dossiers

# draft
map_view_subfolders_tip = Afficher aussi les photos et traces des sous-dossiers

# draft
media_audio_tracks = Audio

# draft
media_autoplay = Lire dès la sélection

# draft
media_continue_tip = À la fin d’une piste : { $mode }

# draft
media_continue_title = À la fin d’une piste

# draft
media_keep_playing = Continuer la lecture pendant la navigation

# draft
media_mute = Couper le son

# draft
media_muted = Son coupé

# draft
media_next_track = Piste suivante

# draft
media_play_pause = Lecture / pause

# draft
media_position = Position

# draft
media_position_of = { $position } sur { $duration }

# draft
media_previous_track = Piste précédente

# draft
media_speed = Vitesse de lecture

# draft
media_speed_value = { $speed }×

# draft
media_subtitles = Sous-titres

# draft
media_subtitles_off = Aucun

# draft
media_unmute = Rétablir le son

# draft
media_volume = Volume

# draft
media_volume_level = Volume · { $percent } %

# draft
media_volume_muted = Volume · coupé

# draft
media_volume_percent = { $percent } %

# draft
menu_check_unknown = Pas encore connu

# draft
menu_close_tab = Fermer l’onglet

# draft
menu_copied_link = l’adresse du lien

# draft
menu_copied_path = le chemin

# draft
menu_copy_link = Copier l’adresse du lien

# draft
menu_copy_path = Copier le chemin

# draft
menu_field_copy = Copier

# draft
menu_field_cut = Couper

# draft
menu_field_delete = Supprimer

# draft
menu_field_paste = Coller

# draft
menu_field_redo = Rétablir

# draft
menu_field_select_all = Tout sélectionner

# draft
menu_field_undo = Annuler

# draft
menu_follow_link = Suivre le lien

# draft
menu_follow_link_tab = Suivre le lien dans un nouvel onglet

# draft
menu_follow_link_to = Suivre le lien vers { $target }

# draft
menu_group_fold = Replier

# draft
menu_group_fold_others = Replier les autres

# draft
menu_group_only = N’afficher que ceux-ci

# draft
menu_group_select = Sélectionner ceux-ci

# draft
menu_group_unfold = Déplier

# draft
menu_group_unfold_all = Tout déplier

# draft
menu_hide_properties = Masquer les propriétés

# draft
menu_name = Menu contextuel

# draft
menu_new_tab = Nouvel onglet

# draft
menu_place_down = Descendre

# draft
menu_place_eject = Éjecter

# draft
menu_place_hide = Masquer de la barre latérale

# draft
menu_place_open = Ouvrir

# draft
menu_place_open_tab = Ouvrir dans un nouvel onglet

# draft
menu_place_open_window = Ouvrir dans une nouvelle fenêtre

# draft
menu_place_remove = Retirer de la barre latérale

# draft
menu_place_rename = Renommer…

# draft
menu_place_up = Monter

# draft
menu_preview_copy = Copier

# draft
menu_preview_find = Rechercher…

# draft
menu_preview_select_all = Tout sélectionner

# draft
menu_properties = Propriétés

# draft
menu_reopen_tab = Rouvrir l’onglet fermé

# draft
menu_reset_widths = Réinitialiser les largeurs

# draft
menu_restore = Restaurer

# draft
menu_tab_to_window = Déplacer dans une nouvelle fenêtre

# draft
menu_tag_add = Ajouter l’étiquette { $tag }

# draft
menu_tag_remove = Retirer l’étiquette { $tag }

# draft
menu_terminal_clear = Effacer l’historique

# draft
menu_terminal_copy = Copier

# draft
menu_terminal_paste = Coller

# draft
menu_terminal_select_all = Tout sélectionner

# draft
model_loading = Chargement…

# draft
model_perspective = Perspective

# draft
model_said = Modèle 3D : { $name }

# draft
model_said_holds = { $count ->
        [one] { $count } triangle
       *[other] { $count } triangles
    }. Les flèches le font tourner, Maj et les flèches le déplacent, les touches de zoom l’agrandissent ou le réduisent, Ctrl+0 le remet comme à l’ouverture

# draft
model_smooth = Ombrage lisse

# draft
model_too_large = Trop grand pour être dessiné par ce GPU

# draft
model_unreadable = Le modèle n’a pas pu être lu

# draft
nav_menu_more = { $count ->
        [one] { $count } autre : ouvrir l’emplacement
       *[other] { $count } autres : ouvrir l’emplacement
    }

# draft
nav_menu_nothing_inside = Rien à l’intérieur

# draft
nav_menu_unreadable = Impossible de lire { $name } : { $error }

# draft
note_popover_go = Aller à la note

# draft
omnibox_as_you_type = À la saisie

# draft
omnibox_as_you_type_of = À la saisie : { $shown } sur { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
omnibox_depth_below = Ce dossier et ses sous-dossiers

# draft
omnibox_depth_below_label = Avec sous-dossiers

# draft
omnibox_depth_chosen = { $depth }, choisi

# draft
omnibox_depth_here = Ce dossier seulement

# draft
omnibox_depth_here_label = Ce dossier

# draft
omnibox_enter_searches = Entrée lance la recherche

# draft
omnibox_footer_nothing = Un chemin (/ ou ~), un emplacement ou des mots pour filtrer ; > pour une commande.

# draft
omnibox_footer_nothing_keys = Un chemin (/ ou ~), un emplacement ou des mots pour filtrer ; { $keys } cherche en dessous ; > pour une commande.

# draft
omnibox_footer_scope = Entrée lance la recherche à cet endroit.

# draft
omnibox_footer_scoped_below = Les mots cherchent là et en dessous ; Retour arrière retire la portée, @ liste les autres ; > pour une commande.

# draft
omnibox_footer_scoped_depths = Les mots filtrent ce qui est affiché ; Retour arrière retire la portée, @ liste les autres ; > pour une commande.

# draft
omnibox_footer_scoped_here = Les mots filtrent ce dossier ; Retour arrière retire la portée, @ liste les autres ; > pour une commande.

# draft
omnibox_footer_scopes = Entrée lance la recherche à cet endroit ; Échap garde la portée.

# draft
omnibox_footer_waits = { $waits } { $hints }

# draft
omnibox_found = { $count ->
        [one] { $count } trouvé
       *[other] { $count } trouvés
    }

# draft
omnibox_go_to = Aller à { $text }

# draft
omnibox_help_command = Une commande, par son nom, dans la palette

# draft
omnibox_help_path = Un chemin ; Tab complète ses noms

# draft
omnibox_help_place = Un emplacement, par son adresse

# draft
omnibox_help_scope = Où cherchent les mots : le dossier parent, le dossier personnel, une étiquette…

# draft
omnibox_help_words = Cherchent là où le dit la portée, et filtrent aussitôt le dossier

# draft
omnibox_help_words_label = mots

# draft
omnibox_hint_completes = { $keys } complète

# draft
omnibox_hint_escape = Échap revient en arrière

# draft
omnibox_hint_files = Entrée va aux fichiers

# draft
omnibox_hint_home = { $keys } cherche dans le dossier personnel

# draft
omnibox_hint_opens = { $keys } ouvre un fichier

# draft
omnibox_hint_searches = Entrée lance la recherche

# draft
omnibox_hint_searches_folder = { $keys } sur un dossier y cherche

# draft
omnibox_hint_writes = Entrée l’écrit

# draft
omnibox_hint_writes_or = Entrée ou { $keys } l’écrit

# draft
omnibox_hints = { $hints }.

# draft
omnibox_keys_completes = Entrée · { $keys }

# draft
omnibox_keys_enter = Entrée

# draft
omnibox_keys_forgets = Entrée · { $keys } l’oublie

# draft
omnibox_keys_opens = Entrée · { $keys } ouvre

# draft
omnibox_keys_searches = Entrée · { $keys } y cherche

# draft
omnibox_keys_waits = Entrée attend

# draft
omnibox_keys_writes = Entrée · { $keys } l’écrit

# draft
omnibox_no_folder = { $path } part du dossier affiché, et aucun dossier n’est affiché

# draft
omnibox_no_home = Le dossier personnel est inconnu

# draft
omnibox_not_there = { $name } est introuvable

# draft
omnibox_placeholder_filter = Filtrer { $scope } ou saisir un chemin

# draft
omnibox_placeholder_filter_any = Un chemin, un emplacement ou des mots pour filtrer

# draft
omnibox_placeholder_search = Rechercher dans { $scope } et en dessous, ou saisir un chemin

# draft
omnibox_placeholder_search_any = Un chemin, un emplacement ou des mots à rechercher

# draft
omnibox_reading = Lecture de { $folder }…

# draft
omnibox_row_named = { $title }, { $detail }

# draft
omnibox_scope_above = Le dossier parent

# draft
omnibox_scope_disk = Tous les dossiers, par l’index du système s’il en a un

# draft
omnibox_scope_shown = Le dossier affiché

# draft
omnibox_suggestions = Suggestions

# draft
omnibox_token_filtering = Filtrage de { $scope }

# draft
omnibox_token_searching = Recherche dans { $scope } et en dessous

# draft
omnibox_waits = Seule une recherche peut dire { $what }.

# draft
omnibox_waits_keys = Seule une recherche peut dire { $what } : { $keys }.

# draft
omnibox_whole_disk = Disque entier

# draft
outline_close = Fermer le sommaire

# draft
outline_empty = Aucun sommaire

# draft
outline_pin = Garder le sommaire ouvert

# draft
palette_about = À propos de Skwir

# draft
palette_asks = { $command } · { $argument }

# draft
palette_columns_reset = Réinitialiser la largeur des colonnes

# draft
palette_command_palette = Palette de commandes

# draft
palette_commands = Commandes

# draft
palette_contents_pin = Aperçu : garder le sommaire ouvert

# draft
palette_filter = Filtrer…

# draft
palette_find = Rechercher un nom…

# draft
palette_find_backward = Rechercher un nom avant le curseur…

# draft
palette_find_next = Rechercher le nom suivant

# draft
palette_find_previous = Rechercher le nom précédent

# draft
palette_focus_address = Aller à la barre d’adresse

# draft
palette_focus_next_part = Aller à la partie suivante de la fenêtre

# draft
palette_focus_other_pane = Aller à l’autre panneau

# draft
palette_focus_pane = Aller à la liste des fichiers

# draft
palette_focus_player = Aller au lecteur

# draft
palette_focus_preview = Aller à l’aperçu

# draft
palette_focus_sidebar = Aller à la barre latérale

# draft
palette_focus_timeline = Aller à la chronologie

# draft
palette_full_width = Activer ou désactiver la lecture pleine largeur

# draft
palette_grid_fill = Activer ou désactiver le recadrage des vignettes

# draft
palette_grid_pack_folders = Activer ou désactiver les groupes de dossiers côte à côte

# draft
palette_history_menu = Précédent : historique…

# draft
palette_history_menu_forward = Suivant : historique…

# draft
palette_in_submenu = { $submenu } › { $item }

# draft
palette_inspect_auto = Aperçu : présentation par défaut

# draft
palette_inspect_hex = Aperçu : hexadécimal

# draft
palette_inspect_links = Aperçu : suivre un lien…

# draft
palette_inspect_source = Aperçu : source / rendu

# draft
palette_inspect_turn = Aperçu : 3D / image

# draft
palette_inspect_whole = Aperçu : aperçu complet

# draft
palette_jump = Sauter vers…

# draft
palette_label = Commande

# draft
palette_layout_member_auto = Fichier d’une archive : placer automatiquement

# draft
palette_layout_member_bottom = Fichier d’une archive : en bas

# draft
palette_layout_member_right = Fichier d’une archive : à droite

# draft
palette_layout_panes_auto = Panneaux : disposer automatiquement

# draft
palette_layout_panes_column = Panneaux : l’un au-dessus de l’autre

# draft
palette_layout_panes_row = Panneaux : côte à côte

# draft
palette_layout_preview_auto = Aperçu : placer automatiquement

# draft
palette_layout_preview_bottom = Aperçu : en bas

# draft
palette_layout_preview_right = Aperçu : à droite

# draft
palette_map_open = Carte : ouvrir dans Cartes

# draft
palette_map_view_fit = Carte : ajuster à ses fichiers

# draft
palette_map_view_search_area = Carte : rechercher les images et vidéos de cette zone

# draft
palette_map_view_spread = Carte : répartir les fichiers d’un même lieu, ou les regrouper

# draft
palette_media_autoplay = Lecteur : lire dès la sélection

# draft
palette_media_continue_next = Lecteur : à la fin d’une piste, lire la suivante

# draft
palette_media_continue_off = Lecteur : à la fin d’une piste, s’arrêter

# draft
palette_media_continue_shuffle = Lecteur : lecture aléatoire

# draft
palette_media_keep_playing = Lecteur : continuer la lecture pendant la navigation

# draft
palette_media_next = Lecteur : piste suivante

# draft
palette_media_pin = Lecteur : épingler ou libérer cette piste

# draft
palette_media_play = Lecteur : lire la sélection

# draft
palette_media_previous = Lecteur : piste précédente

# draft
palette_mkdir_prompt = Nouveau dossier…

# draft
palette_model_perspective = Modèle 3D : perspective

# draft
palette_model_smooth = Modèle 3D : ombrage lisse

# draft
palette_name = Palette de commandes

# draft
palette_new_file_prompt = Nouveau fichier…

# draft
palette_none = Aucune commande ne correspond

# draft
palette_peek = Coup d’œil

# draft
palette_placeholder = Saisissez une commande

# draft
palette_player_play_pause = Lecteur : lire ou mettre en pause

# draft
palette_player_stop = Lecteur : arrêter et libérer

# draft
palette_preview_close = Aperçu : fermer

# draft
palette_preview_contents = Aperçu : sommaire

# draft
palette_preview_copy = Aperçu : copier

# draft
palette_preview_copy_path = Aperçu : copier le chemin

# draft
palette_preview_find = Aperçu : rechercher du texte

# draft
palette_preview_fullscreen = Aperçu : plein écran

# draft
palette_preview_goto = Aperçu : aller à la page ou au chapitre…

# draft
palette_preview_match_next = Aperçu : occurrence suivante

# draft
palette_preview_match_previous = Aperçu : occurrence précédente

# draft
palette_preview_open_external = Aperçu : ouvrir dans l’application par défaut

# draft
palette_preview_page_next = Aperçu : page suivante

# draft
palette_preview_page_previous = Aperçu : page précédente

# draft
palette_preview_seek_back = Aperçu : reculer de cinq secondes

# draft
palette_preview_seek_forward = Aperçu : avancer de cinq secondes

# draft
palette_preview_select_all = Aperçu : tout sélectionner

# draft
palette_preview_zoom_actual = Aperçu : taille réelle (100 %)

# draft
palette_preview_zoom_in = Aperçu : zoomer

# draft
palette_preview_zoom_out = Aperçu : dézoomer

# draft
palette_preview_zoom_reset = Aperçu : ajuster

# draft
palette_preview_zoom_width = Aperçu : ajuster à la largeur

# draft
palette_properties = Afficher ou masquer les propriétés

# draft
palette_quick_filters = Afficher ou masquer les filtres rapides

# draft
palette_quit = Quitter

# draft
palette_reader_continuous = Document : activer ou désactiver le défilement continu

# draft
palette_reader_drag = Document : activer ou désactiver le glisser pour déplacer la page

# draft
palette_rename_bulk_prompt = Renommer en lot…

# draft
palette_rename_prompt = Renommer…

# draft
palette_restart = Redémarrer Skwir

# draft
palette_search = Rechercher…

# draft
palette_setting = Paramètres : { $page } › { $setting }

# draft
palette_setting_in_section = Paramètres : { $page } › { $section } › { $setting }

# draft
palette_settings = Paramètres…

# draft
palette_settings_keyboard = Paramètres : Raccourcis clavier

# draft
palette_settings_plugins = Paramètres : Modules

# draft
palette_sidebar_section_reset = Barre latérale : afficher chaque groupe à sa place

# draft
palette_slideshow = Aperçu : diaporama

# draft
palette_split = Diviser la vue

# draft
palette_split_other = Diviser la vue dans l’autre sens

# draft
palette_tags_prompt = Étiquettes…

# draft
palette_terminal = Afficher ou masquer le terminal

# draft
palette_terminal_clear = Terminal : effacer l’historique

# draft
palette_terminal_copy = Terminal : copier

# draft
palette_terminal_links = Terminal : suivre un lien…

# draft
palette_terminal_paste = Terminal : coller

# draft
palette_terminal_paths = Terminal : saisir les chemins de la sélection

# draft
palette_terminal_select_all = Terminal : tout sélectionner

# draft
palette_text_continuous = Aperçu : activer ou désactiver le défilement continu du texte

# draft
palette_text_size_files_in = Texte des fichiers : plus grand

# draft
palette_text_size_files_out = Texte des fichiers : plus petit

# draft
palette_text_size_files_reset = Texte des fichiers : 100 %

# draft
palette_timeline = Chronologie

# draft
palette_toggle_folders = Afficher ou masquer l’arborescence

# draft
palette_toggle_preview = Afficher ou masquer l’aperçu

# draft
palette_toggle_sidebar = Afficher ou masquer la barre latérale

# draft
palette_up_button = Afficher ou masquer le bouton Dossier parent

# draft
palette_usage_mode_age = Occupation : couleur selon l’âge

# draft
palette_usage_mode_files = Occupation : blocs selon le nombre de fichiers

# draft
palette_usage_mode_size = Occupation : blocs selon la taille

# draft
palette_usage_mode_types = Occupation : couleur selon le genre

# draft
palette_view_buttons_shown = Afficher ou masquer les boutons de vue

# draft
palette_wrap_lines = Aperçu : retour à la ligne automatique

# draft
palette_zoom_in = Zoomer

# draft
palette_zoom_out = Dézoomer

# draft
palette_zoom_reset = Réinitialiser le zoom

# draft
palettes_black = Noir

# draft
palettes_paper = Papier

# draft
palettes_skwir = Skwir

# draft
palettes_slate = Ardoise

# draft
pane_cursor_cannot_go = ui.cursor ne peut pas aller vers { $to }

# draft
pane_no_match = Aucune correspondance

# draft
pane_typed_no_match = { $sought } : aucune correspondance

# draft
placeholder_companions = Rien que des fichiers annexes ici

# draft
placeholder_companions_detail = Ils gardent les annotations d’autres fichiers : le dossier .ts de TagSpaces, les fichiers ._ d’un Mac, les fichiers XMP. Les afficher active le paramètre Afficher les fichiers annexes (Paramètres › Étiquettes et annotations), pour tous les dossiers.

# draft
placeholder_denied = Vous n’avez pas l’autorisation d’ouvrir ce dossier

# draft
placeholder_drop = Déposez des fichiers ici.

# draft
placeholder_drop_or_make = Déposez des fichiers ici, ou appuyez sur { $keys } pour créer un dossier.

# draft
placeholder_empty = Ce dossier est vide

# draft
placeholder_failed = Cet emplacement n’a pas pu être ouvert

# draft
placeholder_filter_empty = Rien ici ne correspond à { $filter }. Appuyez sur Entrée dans le champ d’adresse pour chercher aussi dans les sous-dossiers.

# draft
placeholder_filtered = Tout est masqué par les filtres

# draft
placeholder_go_home = Dossier personnel

# draft
placeholder_gone = Ce dossier n’existe plus

# draft
placeholder_hidden = Rien que des fichiers cachés ici

# draft
placeholder_hidden_show = Affichez les fichiers cachés pour les voir.

# draft
placeholder_hidden_show_keys = Affichez les fichiers cachés pour les voir ({ $keys }).

# draft
placeholder_left = Ce dossier n’est plus disponible

# draft
placeholder_lens_empty = Rien ici ne correspond à { $filter }. Les filtres restent appliqués quand vous allez dans d’autres dossiers et recherches, jusqu’à ce que vous les retiriez dans la barre d’adresse.

# draft
placeholder_looking = Recherche dans les sous-dossiers…

# draft
placeholder_looking_detail = Les dossiers qui mènent à { $filter } apparaissent à mesure qu’ils sont trouvés.

# draft
placeholder_name_empty = Aucun nom ici ne contient { $filter }. Appuyez sur Entrée dans le champ d’adresse pour chercher aussi dans les sous-dossiers.

# draft
placeholder_nothing = Rien ici

# draft
placeholder_program_filtered = Aucun fichier pour { $filter } ici

# draft
placeholder_program_filtered_all_detail = Le programme demande { $filter }. Choisissez { $all } dans la barre pour voir tous les fichiers.

# draft
placeholder_program_filtered_detail = Le programme demande { $filter }. Choisissez Tous les fichiers dans la barre pour voir tous les fichiers.

# draft
placeholder_reading = Lecture des détails des fichiers…

# draft
placeholder_reading_detail = Les fichiers que retient { $filter } apparaissent à mesure qu’ils sont lus.

# draft
placeholder_reading_files = Lecture des détails de { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }…

# draft
placeholder_reopen_detail = Ce dossier s’y trouve, et s’affichera de nouveau ici dès son retour.

# draft
placeholder_retry = Réessayer

# draft
placeholder_show_all_files = Afficher tous les fichiers

# draft
placeholder_show_companions = Afficher les fichiers cachés et annexes

# draft
placeholder_show_everything = Tout afficher

# draft
placeholder_show_hidden = Afficher les fichiers cachés

# draft
placeholder_up = Aller au dossier parent

# draft
planning_cancel = Annuler

# draft
planning_working_out = { $command } : calcul des changements…

# draft
player_cannot_play = Cette piste ne peut pas être lue ici

# draft
player_continue_next = Lire le suivant

# draft
player_continue_shuffle = Lecture aléatoire

# draft
player_continue_stop = Arrêter

# draft
player_no_file = { $path } n’est pas un fichier à lire

# draft
player_nothing_selected = Rien dans la sélection ne peut être lu

# draft
player_playlists_empty = Ces listes de lecture ne contiennent aucune piste qui puisse être lue ici

# draft
player_stop = Arrêter et fermer

# draft
player_title_artist = { $title } · { $artist }

# draft
preview_back_five = Reculer de cinq secondes

# draft
preview_broken_link = La cible du lien n’existe plus

# draft
preview_close = Fermer l’aperçu

# draft
preview_close_find = Fermer la recherche

# draft
preview_close_member = Fermer

# draft
preview_contents = Sommaire

# draft
preview_continuous = Défilement continu

# draft
preview_converted_gone = Le fichier converti a disparu

# draft
preview_copied_path = Chemin copié

# draft
preview_copy_path = Copier le chemin

# draft
preview_count_by = Compter par

# draft
preview_drag_moves = Glisser pour déplacer la page

# draft
preview_each_picture_for = Durée de chaque image

# draft
preview_facts = { $type_name } · { $size } · { $date }

# draft
preview_facts_size_date = { $size } · { $date }

# draft
preview_facts_type_date = { $type_name } · { $date }

# draft
preview_facts_type_size = { $type_name } · { $size }

# draft
preview_find = Rechercher

# draft
preview_fit = Ajuster

# draft
preview_fit_width = Ajuster à la largeur

# draft
preview_forward_five = Avancer de cinq secondes

# draft
preview_fullscreen = Plein écran

# draft
preview_go_to_page = Aller à la page

# draft
preview_hex = Afficher en hexadécimal

# draft
preview_hide_header = Masquer l’en-tête

# draft
preview_invalid_image = Image d’aperçu non valide

# draft
preview_invalid_picture = image non valide

# draft
preview_large_file = Fichier volumineux

# draft
preview_larger_text = Texte plus grand

# draft
preview_loading = Chargement…

# draft
preview_loading_content = Chargement…

# draft
preview_member_missing = Le fichier extrait de l’archive a disparu

# draft
preview_member_outside = Un fichier de l’archive a été écrit hors de son dossier

# draft
preview_more = Plus

# draft
preview_next_match = Occurrence suivante

# draft
preview_next_picture = Image suivante

# draft
preview_none = Aucun aperçu

# draft
preview_nothing_shown = Rien n’est affiché

# draft
preview_nothing_shows = Aucun programme installé n’affiche ce fichier

# draft
preview_nothing_to_peek = rien sous le curseur pour un coup d’œil

# draft
preview_number = { $number }

# draft
preview_of_total = / { $total }

# draft
preview_open_external = Ouvrir avec l’application par défaut

# draft
preview_page_field = Page

# draft
preview_panel = Aperçu

# draft
preview_panel_said = { $name }, { $facts }

# draft
preview_peek_fullscreen_keys = Espace ou Échap pour fermer · flèches pour changer de fichier · F pour le plein écran

# draft
preview_peek_keys = Espace ou Échap pour fermer · flèches pour changer de fichier

# draft
preview_peek_player_keys = Espace pour lire ou suspendre · flèches pour avancer ou reculer · M pour couper le son · F pour le plein écran · Échap pour quitter

# draft
preview_peek_player_seek_keys = Espace pour lire ou suspendre · Gauche et Droite pour avancer ou reculer · Haut et Bas pour changer de fichier · M pour couper le son · F pour le plein écran · Échap pour quitter

# draft
preview_peek_player_walk_keys = Espace pour lire ou suspendre · flèches pour changer de fichier · M pour couper le son · F pour le plein écran · Échap pour quitter

# draft
preview_peek_said = { $facts }. { $hint }

# draft
preview_picture_reader_failed = la lecture de l’image a échoué

# draft
preview_pixels_said = { $width } × { $height } pixels

# draft
preview_player_said = Lecteur : { $name }

# draft
preview_previous_match = Occurrence précédente

# draft
preview_previous_picture = Image précédente

# draft
preview_printed_pages = Numéros imprimés

# draft
preview_properties = Propriétés

# draft
preview_results = { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }

# draft
preview_shown_as_written = Affiché tel qu’il est écrit : { $error }

# draft
preview_slideshow = Diaporama

# draft
preview_slideshow_pace = { $seconds } s

# draft
preview_slideshow_pause = Suspendre le diaporama

# draft
preview_slideshow_play = Lancer le diaporama

# draft
preview_smaller_text = Texte plus petit

# draft
preview_source = Source

# draft
preview_source_tip = Le texte même du fichier, tel qu’il est écrit

# draft
preview_stand_in_every = { $name } trouverait tous les fichiers : indiquez une partie de son nom

# draft
preview_stand_in_gone = Le fichier qui représente le dossier a disparu

# draft
preview_stand_in_path = { $name } est un chemin : indiquez un nom de fichier

# draft
preview_stand_in_twice = { $name } figure deux fois dans la liste

# draft
preview_stand_ins = Fichiers affichés pour les dossiers…

# draft
preview_too_many_pixels = Image trop grande pour l’aperçu ({ $width } × { $height } pixels, plus de { $megapixels ->
        [one] { $megapixels } mégapixel
       *[other] { $megapixels } mégapixels
    })

# draft
preview_turn = 3D

# draft
preview_turn_tip = Le modèle à faire tourner en 3D, ou son image

# draft
preview_unavailable = Aperçu indisponible

# draft
preview_video_at = { $seconds } s

# draft
preview_video_at_of = { $seconds } s / { $total } s

# draft
preview_video_still = Image fixe de la vidéo · { $width } × { $height }

# draft
preview_viewer_reveal = Afficher dans Skwir

# draft
preview_volume_device = Périphérique

# draft
preview_volume_filesystem = Système de fichiers

# draft
preview_volume_free = Libre

# draft
preview_volume_free_gist = { $free } libres

# draft
preview_volume_free_of = { $free } sur { $total }

# draft
preview_volume_mounted_at = Point de montage

# draft
preview_volume_name = Volume

# draft
preview_volume_read_only = Lecture seule

# draft
preview_volume_read_only_value = Rien ne peut y être modifié

# draft
preview_whole = Aperçu complet

# draft
preview_whole_tip = Tout ce fichier, au-delà de la taille à laquelle un aperçu se limite

# draft
preview_zoom = Zoom et ajustement

# draft
preview_zoom_fit = Ajusté

# draft
preview_zoom_in = Zoomer

# draft
preview_zoom_out = Dézoomer

# draft
preview_zoom_percent = { $percent } %

# draft
preview_zoom_width = Largeur

# draft
profile_distance_kilometres = { $kilometres } km

# draft
profile_distance_metres = { $metres } m

# draft
profile_length_planned = Prévu : { $length }

# draft
profile_metres = { $metres } m

# draft
profile_readout = { $along } · { $altitude }

# draft
profile_readout_ground = { $along } · { $altitude } au-dessus du sol

# draft
profile_readout_takeoff = { $along } · { $altitude } au-dessus du point de décollage

# draft
prompt_ask_needs = ui.ask attend les arguments command et field

# draft
prompt_cancel = Annuler

# draft
prompt_confirm_keys = Entrée pour confirmer, Échap pour annuler

# draft
prompt_delete = Supprimer

# draft
prompt_describe_acts = L’argument describe de ui.ask s’exécute pendant la frappe, avant la réponse : { $command } ne se contente pas de répondre

# draft
prompt_describe_no_command = L’argument describe de ui.ask ne nomme aucune commande

# draft
prompt_describe_unknown = L’argument describe de ui.ask nomme une commande inconnue : { $command }

# draft
prompt_find = Rechercher

# draft
prompt_find_placeholder = Partie d’un nom (majuscules : casse exacte)

# draft
prompt_finish_in_background = Terminer en arrière-plan

# draft
prompt_go = Aller

# draft
prompt_keep_window = Garder la fenêtre

# draft
prompt_offset_placeholder = Position (décimale, ou hexadécimale avec 0x)

# draft
prompt_ok = OK

# draft
prompt_password_placeholder = Mot de passe

# draft
prompt_quit_keys = Entrée pour terminer en arrière-plan

# draft
prompt_remember = Mémoriser dans le trousseau

# draft
prompt_replace = Remplacer

# draft
prompt_stop_and_quit = Arrêter et quitter

# draft
prompt_working_out = Calcul de ce que cela fera…

# draft
properties_access = Accès

# draft
properties_access_change = Modifier

# draft
properties_access_of = Droits d’accès de { $what }

# draft
properties_access_placeholder = Au format de chmod : 644, u+x, go-w, a=rX

# draft
properties_accessed = Consulté le

# draft
properties_accessed_folder_tip = Quand il a été listé pour la dernière fois, pour autant que le système le note : la plupart des systèmes le notent rarement, voire jamais, pour ménager le disque.

# draft
properties_accessed_tip = Quand il a été lu pour la dernière fois, pour autant que le système le note : la plupart des systèmes le notent rarement, voire jamais, pour ménager le disque.

# draft
properties_add = Ajouter…

# draft
properties_agree = Les harmoniser

# draft
properties_album = Album

# draft
properties_allow_running = Autoriser l’exécution

# draft
properties_also_inside = Appliquer aussi à tout le contenu

# draft
properties_append_only = Ajout uniquement

# draft
properties_append_only_value = Il ne peut que grandir

# draft
properties_artist = Artiste

# draft
properties_at_least = Au moins { $size }

# draft
properties_at_least_stopped = Au moins { $size }, comptage arrêté

# draft
properties_audio_tracks = Pistes audio

# draft
properties_beside = Annexe de

# draft
properties_beside_it = Fichiers annexes

# draft
properties_by_the_drive = Par le disque

# draft
properties_can_run = Exécutable par

# draft
properties_change = Modifier…

# draft
properties_changed = Changé le

# draft
properties_changed_tip = Quand quoi que ce soit le concernant a changé pour la dernière fois : son contenu, ou ce qui en est dit (son nom, ses droits d’accès, son propriétaire, ses étiquettes).

# draft
properties_changes = Modification

# draft
properties_comment = Commentaire

# draft
properties_comment_placeholder = Un commentaire sur cet élément (vide pour le retirer)

# draft
properties_comment_save = Enregistrer

# draft
properties_companion_of = { $name }

# draft
properties_companion_of_gone = { $name }, qui n’existe plus

# draft
properties_compressed = Compressé

# draft
properties_contains = Contient

# draft
properties_contains_nothing = Rien

# draft
properties_copied = Valeur { $what } copiée

# draft
properties_copy_link = Copier

# draft
properties_count = Compter

# draft
properties_count_again = Recompter

# draft
properties_count_stop = Arrêter

# draft
properties_created = Créé le

# draft
properties_created_tip = Quand il a été créé sur ce disque : pour une copie, c’est le moment de la copie, qui peut être postérieur à Modifié le.

# draft
properties_deleted = Supprimé le

# draft
properties_deleted_from = Supprimé de

# draft
properties_deleted_tip = Quand il a été mis à la corbeille, tel que la corbeille l’a noté.

# draft
properties_detail_gist = { $label } : { $value }

# draft
properties_differs_in = Différentes dans

# draft
properties_dimensions = Dimensions

# draft
properties_dimensions_value = { $width } × { $height } px

# draft
properties_downloaded_from = Téléchargé depuis

# draft
properties_downloaded_from_what = adresse de téléchargement

# draft
properties_drive_read_only = Le disque est en lecture seule

# draft
properties_drives_inside = { $count ->
        [one] { $count } disque monté à l’intérieur
       *[other] { $count } disques montés à l’intérieur
    }

# draft
properties_drives_read_only = Un des disques où ils se trouvent est en lecture seule

# draft
properties_duration = Durée

# draft
properties_edit = Modifier…

# draft
properties_encrypted = Chiffré

# draft
properties_exact_size = { $size } ({ $bytes ->
        [one] { $bytes } octet
       *[other] { $bytes } octets
    })

# draft
properties_files_and_folders = { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }, { $folders ->
        [one] { $folders } dossier
       *[other] { $folders } dossiers
    }

# draft
properties_folder = Dossier

# draft
properties_folders_and_files = { $folders ->
        [one] { $folders } dossier
       *[other] { $folders } dossiers
    }, { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }

# draft
properties_found_on = Trouvé sur

# draft
properties_found_on_what = page d’origine

# draft
properties_from_plugin = fourni par { $plugin }

# draft
properties_give_to_group = Attribuer { $what } au groupe

# draft
properties_group = Groupe

# draft
properties_group_can = Droits du groupe

# draft
properties_group_may = Droits du groupe sur { $what }

# draft
properties_hard_links = Liens physiques

# draft
properties_immutable = Immuable

# draft
properties_immutable_value = Personne ne peut le modifier, le renommer ni le supprimer

# draft
properties_in_all = Au total

# draft
properties_kept_in = Stockées dans

# draft
properties_lead_comment = Commentaire : { $gist }

# draft
properties_lead_deleted_from = Supprimé de { $gist }

# draft
properties_lead_downloaded_from = Téléchargé depuis { $gist }

# draft
properties_lead_field = { $field } : { $gist }

# draft
properties_lead_found_on = Trouvé sur { $gist }

# draft
properties_lead_lasts = Dure { $gist }

# draft
properties_lead_modified = Modifié le { $gist }

# draft
properties_lead_on = Sur { $gist }

# draft
properties_lead_owned_by = Appartient à { $gist }

# draft
properties_level_create = Créer et supprimer des éléments

# draft
properties_level_list = Lister les éléments seulement

# draft
properties_level_none = Aucun

# draft
properties_level_open = Ouvrir les éléments

# draft
properties_level_read = Lecture seule

# draft
properties_level_read_write = Lecture et écriture

# draft
properties_level_write_only = Écriture seule

# draft
properties_links_to = Pointe vers

# draft
properties_mixed = Variable

# draft
properties_modified = Modifié le

# draft
properties_modified_folder_tip = Quand un nom y a été ajouté, retiré ou renommé pour la dernière fois ; pas quand un fichier qu’il contient a changé.

# draft
properties_modified_tip = Quand son contenu a changé pour la dernière fois. Une copie, ou un fichier décompressé, peut garder la date de l’original.

# draft
properties_name = Nom

# draft
properties_named_id = { $name } ({ $id })

# draft
properties_no = Non

# draft
properties_not_counted = Non compté

# draft
properties_now = Actuel

# draft
properties_of_which = Dont

# draft
properties_on_disk = Sur le disque

# draft
properties_open_link = Ouvrir

# draft
properties_others_can = Droits des autres

# draft
properties_others_may = Droits des autres sur { $what }

# draft
properties_owner = Propriétaire

# draft
properties_owner_can = Droits du propriétaire

# draft
properties_owner_changes = Seul son propriétaire peut modifier ses droits d’accès

# draft
properties_owner_changes_them = Seul leur propriétaire peut modifier leurs droits d’accès

# draft
properties_owner_may = Droits du propriétaire sur { $what }

# draft
properties_pages = Pages

# draft
properties_pages_gist = { $count ->
        [one] { $count } page
       *[other] { $count } pages
    }

# draft
properties_path = Chemin

# draft
properties_path_not_text = Le chemin n’est pas un texte que le presse-papiers peut contenir

# draft
properties_rating = Note

# draft
properties_read_only = Lecture seule

# draft
properties_read_only_value = Il ne peut pas être modifié

# draft
properties_restore_to_change = Restaurez-le pour modifier ses droits d’accès

# draft
properties_runs_everyone = Tout le monde

# draft
properties_runs_group = Son groupe

# draft
properties_runs_group_others = Son groupe et les autres

# draft
properties_runs_no_one = Personne

# draft
properties_runs_others = Les autres

# draft
properties_runs_owner = Son propriétaire

# draft
properties_runs_owner_group = Son propriétaire et son groupe

# draft
properties_runs_owner_others = Son propriétaire et les autres

# draft
properties_selected = Sélectionnés

# draft
properties_set_by_you = défini par vous

# draft
properties_setgid = S’exécute au nom de son groupe

# draft
properties_setgid_folder = Les nouveaux éléments prennent le groupe du dossier

# draft
properties_setuid = S’exécute au nom de son propriétaire, quelle que soit la personne qui le lance

# draft
properties_setuid_folder = Set-user-ID

# draft
properties_show_folder = Afficher

# draft
properties_size = Taille

# draft
properties_so_far = { $size } jusqu’ici…

# draft
properties_special = Spécial

# draft
properties_sticky = Seul le propriétaire d’un élément peut le renommer ou le supprimer

# draft
properties_stop_running = Interdire l’exécution

# draft
properties_subtitles = Sous-titres

# draft
properties_suggested_by = suggestion de { $model } · { $confidence } %

# draft
properties_tags = Étiquettes

# draft
properties_target_items = { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
properties_target_named = { $name }

# draft
properties_total_size = Taille totale

# draft
properties_track_title = Titre

# draft
properties_type = Type

# draft
properties_unknown = Inconnu

# draft
properties_unlisted = { $count ->
        [one] { $count } dossier n’a pas pu être listé
       *[other] { $count } dossiers n’ont pas pu être listés
    }

# draft
properties_unread = { $count ->
        [one] { $count } élément n’a pas pu être lu
       *[other] { $count } éléments n’ont pas pu être lus
    }

# draft
properties_unreadable = Illisible

# draft
properties_value_list = { $items }

# draft
properties_yes = Oui

# draft
quick_filters_alike = { $count ->
       *[other] les { $count } fichiers sont semblables
    }

# draft
quick_filters_alike_kind = { $count ->
       *[other] les { $count } fichiers sont { $kind }
    }

# draft
quick_filters_alike_kind_year = { $count ->
       *[other] les { $count } fichiers sont { $kind } de { $year }
    }

# draft
quick_filters_alike_one = un seul fichier

# draft
quick_filters_alike_one_kind = un seul fichier ({ $kind })

# draft
quick_filters_alike_one_kind_year = un seul fichier ({ $kind }, { $year })

# draft
quick_filters_alike_one_year = un seul fichier ({ $year })

# draft
quick_filters_alike_year = { $count ->
       *[other] les { $count } fichiers sont de { $year }
    }

# draft
quick_filters_all_archive = des archives

# draft
quick_filters_all_audio = de la musique et de l’audio

# draft
quick_filters_all_document = des documents

# draft
quick_filters_all_folder = des dossiers

# draft
quick_filters_all_font = des polices

# draft
quick_filters_all_hidden = Tous les fichiers d’ici sont masqués par les filtres

# draft
quick_filters_all_image = des images

# draft
quick_filters_all_presentation = des présentations

# draft
quick_filters_all_program = des programmes

# draft
quick_filters_all_spreadsheet = des classeurs

# draft
quick_filters_all_text = du texte et du code

# draft
quick_filters_all_video = des vidéos

# draft
quick_filters_counting = Comptage des fichiers…

# draft
quick_filters_in_tag = Dans { $tag }

# draft
quick_filters_kind = Genre

# draft
quick_filters_modified = Modifié

# draft
quick_filters_modified_in = Modifié en { $year }

# draft
quick_filters_no_files = Aucun fichier ici

# draft
quick_filters_nothing = Rien à filtrer

# draft
quick_filters_nothing_alike = Rien à filtrer : { $alike }

# draft
quick_filters_one_archive = archive

# draft
quick_filters_one_audio = audio

# draft
quick_filters_one_document = document

# draft
quick_filters_one_folder = dossier

# draft
quick_filters_one_font = police

# draft
quick_filters_one_image = image

# draft
quick_filters_one_presentation = présentation

# draft
quick_filters_one_program = programme

# draft
quick_filters_one_spreadsheet = classeur

# draft
quick_filters_one_text = texte

# draft
quick_filters_one_video = vidéo

# draft
quick_filters_only_folders = Aucun fichier ici, seulement des dossiers

# draft
quick_filters_reading = Lecture des détails de { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }…

# draft
quick_filters_tag_tip = { $tag } · Alt+clic : les fichiers sans cette étiquette

# draft
quick_filters_with = Avec

# draft
reader_find_field = Rechercher dans le document…

# draft
reader_invalid_bitmap = image de page du document non valide

# draft
reader_match_of = { $at } / { $count }

# draft
reader_match_of_most = { $at } / { $count }+

# draft
reader_next_page = Page suivante

# draft
reader_no_match = Aucune occurrence

# draft
reader_page_printed_refused = Saisissez un numéro de page imprimé dans le document, de { $first } à { $last }

# draft
reader_page_refused = Saisissez un numéro de page de 1 à { $last }

# draft
reader_page_waits = Page { $number }…

# draft
reader_previous_page = Page précédente

# draft
reader_said_page = Page { $page } sur { $pages }

# draft
reader_searching = Recherche…

# draft
reader_unit_pages = Pages

# draft
records_add_accept = Ajouter

# draft
records_choice_rows_one = ({ $first }, …)

# draft
records_choice_rows = ({ $first }, { $second }, …)

# draft
records_count = { $count }

# draft
records_edit = Modifier

# draft
records_edit_title = Modifier { $record }

# draft
records_file_not_text = { $file } n’a pas été ajouté : les réglages ne peuvent pas garder son nom, qui n’est pas du texte

# draft
records_filter = Filtrer

# draft
records_filter_label = Filtrer la liste

# draft
records_found_of = { $found } sur { $count }

# draft
records_group_count = { $count }

# draft
records_keyring_failed = Le trousseau ne l’a pas gardé : { $error }

# draft
records_keyring_kept = Le trousseau a gardé un secret de l’enregistrement retiré : { $error }

# draft
records_keyring_label = skwir : { $record } ({ $setting })

# draft
records_keyring_not_forgotten = Le trousseau n’a pas oublié le secret : { $error }

# draft
records_keyring_not_given_back = Le trousseau a gardé un secret d’un enregistrement non sauvegardé : { $error }

# draft
records_none_found = Rien de trouvé

# draft
records_not_saved_closed = { $record } n’a pas été enregistré dans { $setting } : { $error }

# draft
records_none_match = Rien ne correspond à { $filter }

# draft
records_none_yet = Rien pour l’instant

# draft
records_remove = Retirer

# draft
records_remove_confirm = Cliquez encore pour retirer

# draft
records_save = Enregistrer

# draft
records_show_all = Afficher les { $count }

# draft
records_show_fewer = Afficher moins

# draft
reference_item = { $written }, { $says }

# draft
reference_item_gives = { $written }, { $says }, { $gives }

# draft
reference_tip = Ce que le champ accepte

# draft
reference_tip_keys = Ce que le champ accepte · { $keys }

# draft
renamebulk_cancel = Annuler

# draft
renamebulk_case = Casse

# draft
renamebulk_case_lower = minuscules

# draft
renamebulk_case_sentence = Majuscule en début de phrase

# draft
renamebulk_case_title = Majuscule À Chaque Mot

# draft
renamebulk_case_unchanged = Inchangée

# draft
renamebulk_case_upper = MAJUSCULES

# draft
renamebulk_dialog = Renommage en lot

# draft
renamebulk_keys = Tab change de champ · Entrée renomme (annulable) · Échap annule

# draft
renamebulk_keys_case = Tab change de champ · { $case } change la casse · Entrée renomme (annulable) · Échap annule

# draft
renamebulk_keys_case_reference = Tab change de champ · { $case } change la casse · { $reference } dit ce que prend le champ · Entrée renomme (annulable) · Échap annule

# draft
renamebulk_keys_reference = Tab change de champ · { $reference } dit ce que prend le champ · Entrée renomme (annulable) · Échap annule

# draft
renamebulk_more = … et { $count } de plus

# draft
renamebulk_no_changes = Aucun nom ne change

# draft
renamebulk_regex = Regex

# draft
renamebulk_regex_placeholder = Facultative : un motif sur le nom entier

# draft
renamebulk_rename = Renommer

# draft
renamebulk_replacement = Remplacement

# draft
renamebulk_replacement_placeholder = Facultatif : ce que devient chaque correspondance, $1 pour son premier groupe

# draft
renamebulk_selection_changed = La sélection a changé depuis l’ouverture : rouvrez le renommage en lot

# draft
renamebulk_start = Début

# draft
renamebulk_template = Modèle

# draft
renamebulk_title = { $count ->
        [one] Renommer { $count } élément
       *[other] Renommer { $count } éléments
    }

# draft
restart_dialog = Skwir ne peut pas redémarrer pendant qu’un autre programme attend la réponse à sa boîte de dialogue Ouvrir ou Enregistrer : répondez-y d’abord

# draft
restart_editing = Skwir ne peut pas redémarrer pendant la modification d’un fichier chiffré : terminez-la d’abord

# draft
restart_no_program = Skwir ne sait pas où se trouve son programme : quittez-le et relancez-le vous-même

# draft
restart_not_kept = Skwir ne peut pas garder ses fenêtres pour un redémarrage : { $error }

# draft
restart_under_way = Skwir ne peut pas redémarrer pendant que des opérations sont en cours : redémarrez-le une fois qu’elles sont terminées

# draft
restart_viewer = Skwir ne peut pas redémarrer tant qu’une fenêtre de visionneuse est ouverte : fermez-la d’abord

# draft
review_agent_asks = Cette commande agit sans plan à examiner : autorisez-la cette fois, ou refusez-la, et l’agent en sera informé.

# draft
review_agent_hint = Entrée l’autorise une fois, Échap la refuse

# draft
review_agent_stopped_waiting = L’agent a cessé d’attendre : rien n’a été exécuté

# draft
review_all_left_out = Toutes les étapes sont laissées de côté, car ce sur quoi elles agissent a changé depuis que le plan a été établi : écartez le plan

# draft
review_all_left_out_hint = Toutes les étapes sont laissées de côté, car ce sur quoi elles agissent a changé : Échap écarte

# draft
review_allow = Autoriser

# draft
review_apply = Appliquer

# draft
review_apply_hint = Entrée applique (annulable), Échap écarte

# draft
review_cancel = Annuler

# draft
review_cannot_apply = Impossible d’appliquer : résolvez d’abord les conflits

# draft
review_checking = Vérification…

# draft
review_checking_steps = Vérification de chaque étape…

# draft
review_clashes_cancelled_copy = Annulé : rien n’a été copié

# draft
review_clashes_cancelled_link = Annulé : aucun lien n’a été créé

# draft
review_clashes_cancelled_move = Annulé : rien n’a été déplacé

# draft
review_clashes_stopped_waiting = L’action a cessé d’attendre : rien n’a été fait

# draft
review_connect = Se connecter

# draft
review_connection_asks = Rien n’est envoyé au serveur tant que vous n’avez pas répondu.

# draft
review_connection_cancelled = Annulé : aucune connexion n’a été établie

# draft
review_connection_hint = Entrée se connecte, Échap annule

# draft
review_connection_stopped_waiting = La demande de connexion a cessé d’attendre : aucune connexion n’a été établie

# draft
review_copy_anyway = Copier quand même

# draft
review_copy_stopped_waiting = La copie a cessé d’attendre : rien n’a été copié

# draft
review_discard = Écarter

# draft
review_discarded = Proposition écartée : { $title }

# draft
review_has_conflicts = Cette proposition comporte des conflits ; écartez-la ou résolvez-les

# draft
review_keep_unsure = Garder les incertaines

# draft
review_kept = { $kept ->
        [one] { $kept } étape gardée
       *[other] { $kept } étapes gardées
    } sur { $count }

# draft
review_kept_and_waiting = { $kept ->
        [one] { $kept } étape gardée
       *[other] { $kept } étapes gardées
    } sur { $count } · encore { $waiting } en attente

# draft
review_leave_out_unsure = Laisser de côté les incertaines

# draft
review_mark_percent = { $percent } %

# draft
review_marked_hint = Espace garde ou laisse de côté une étape, Entrée applique ce qui est gardé (annulable), Échap écarte

# draft
review_names_taken = { $count ->
        [one] { $count } nom est déjà pris : vous choisirez ce qu’il devient pendant que le plan s’applique (montré ici comme si les deux étaient gardés, les dossiers fusionnés).
       *[other] { $count } noms sont déjà pris : vous choisirez ce qu’ils deviennent pendant que le plan s’applique (montrés ici comme si les deux étaient gardés, les dossiers fusionnés).
    }

# draft
review_none_unsure = Aucune étape que vous pouvez garder ou laisser de côté n’est incertaine

# draft
review_note_then_names_taken = { $said } { $asked }

# draft
review_nothing_kept = Toutes les étapes sont laissées de côté : cochez-en une pour appliquer, ou écartez le plan

# draft
review_nothing_kept_hint = Rien n’est gardé à appliquer : Espace garde une étape, Échap écarte

# draft
review_nothing_kept_unsure_hint = Rien n’est gardé à appliquer : { $keys } garde les incertaines, Espace garde une étape, Échap écarte

# draft
review_proposed = Proposition : { $title }

# draft
review_proposes = { $who } propose : { $title }

# draft
review_refuse = Refuser

# draft
review_refused = Refusé : l’agent en a été informé

# draft
review_room_asks = Rien n’est copié tant que vous n’avez pas répondu.

# draft
review_room_cancelled = Annulé : rien n’a été copié

# draft
review_room_hint = Entrée copie quand même, Échap annule

# draft
review_step_already_done = déjà fait

# draft
review_step_conflict = { $change } — { $reason }

# draft
review_step_conflicts = conflit

# draft
review_step_left_out = laissée de côté

# draft
review_step_left_out_line = { $change } — { $reason }

# draft
review_step_mark_said = { $reason } (certitude : { $percent } %)

# draft
review_step_pending = à faire

# draft
review_step_pending_for_good = à faire, irréversible

# draft
review_step_said = { $step }, { $status }

# draft
review_steps = { $count ->
        [one] { $count } étape
       *[other] { $count } étapes
    }

# draft
review_steps_and_waiting = { $count ->
        [one] { $count } étape
       *[other] { $count } étapes
    } · encore { $waiting } en attente

# draft
review_steps_group = Étapes, { $kept ->
        [one] { $kept } gardée
       *[other] { $kept } gardées
    } sur { $count }

# draft
review_waiting = Encore { $waiting } en attente

# draft
review_within = Dans { $folder }

# draft
search_bar_advanced_tip = Partie de la recherche qu’aucune pastille ne contient

# draft
search_bar_all_of = Tout ce que contient { $category }

# draft
search_bar_chip = { $facet } : { $value }

# draft
search_bar_depth_below = La recherche porte aussi sur les sous-dossiers · ce dossier seulement

# draft
search_bar_depth_below_keys = La recherche porte aussi sur les sous-dossiers · ce dossier seulement ({ $keys })

# draft
search_bar_depth_folder = Les mots filtrent ce dossier seulement · la recherche porte aussi sur ses sous-dossiers

# draft
search_bar_depth_folder_keys = Les mots filtrent ce dossier seulement · la recherche porte aussi sur ses sous-dossiers ({ $keys })

# draft
search_bar_depth_here = La recherche porte sur ce dossier seulement · ses sous-dossiers aussi

# draft
search_bar_depth_here_keys = La recherche porte sur ce dossier seulement · ses sous-dossiers aussi ({ $keys })

# draft
search_bar_depth_listed = { $pill } · la recherche porte sur ce que l’emplacement liste

# draft
search_bar_edit = Modifier…

# draft
search_bar_edit_address = Modifier l’adresse comme texte

# draft
search_bar_edit_search = Modifier la recherche comme texte

# draft
search_bar_facets_folder = Filtrer ce dossier par nom, genre, date, taille ou étiquette

# draft
search_bar_facets_search = Restreindre la recherche par nom, genre, date, taille, étiquette ou contenu

# draft
search_bar_filter = Filtrer

# draft
search_bar_folder_tip = { $pill } · ce dossier seulement, pas une recherche

# draft
search_bar_lens_tip = { $pill } · gardé quand vous allez dans d’autres dossiers et recherches, jusqu’à ce que vous le retiriez

# draft
search_bar_not_tagged = Sans l’étiquette

# draft
search_bar_remove = Retirer

# draft
search_bar_remove_pill = Retirer { $pill }

# draft
search_bar_tag = Étiquette

# draft
search_bar_typed = { $text }

# draft
sequence_nothing_follows = Aucun raccourci ne commence par ces touches ici

# draft
sequence_then = puis

# draft
session_chooser_setting = La vue, l’aperçu et la taille des fenêtres qui répondent aux boîtes de dialogue Ouvrir et Enregistrer des autres programmes, et la vue de celles qui demandent des images ou des films

# draft
session_place_names_setting = Les noms donnés dans la barre latérale aux emplacements qu’elle propose, que toutes les fenêtres affichent

# draft
session_setting = La vue, la vue divisée, l’aperçu et la chronologie de la dernière fenêtre

# draft
settings_activity_opens = Ouvrir Activité automatiquement

# draft
settings_activity_opens_description = Activité s’ouvre au-dessus de la barre d’état, par-dessus les fichiers, avec la progression d’une opération, sa vitesse et ses boutons, dès qu’une opération que vous avez demandée dans la fenêtre se prolonge.

# draft
settings_activity_opens_description_more = Son chevron la replie dans la barre d’état jusqu’à ce que ce qui est en cours soit terminé ; la prochaine opération longue la rouvre. Désactivé, elle ne s’ouvre que depuis le bandeau de la barre d’état, ou avec Ctrl+Maj+J.

# draft
settings_activity_unfold = Ouvrir Activité après

# draft
settings_activity_unfold_description = Le temps que dure une opération que vous avez demandée avant qu’Activité s’ouvre.

# draft
settings_activity_unfold_description_more = Jusque-là, et pour tout ce qui va plus vite, le bandeau de la barre d’état indique où elle en est.

# draft
settings_add_folder_choose = Ajouter

# draft
settings_after_restart = S’applique au redémarrage

# draft
settings_all_default = Tous les paramètres ont déjà leur valeur par défaut.

# draft
settings_automatic = Automatique

# draft
settings_browse = Parcourir…

# draft
settings_browse_choose = Choisir

# draft
settings_buttons_for_views = Afficher les boutons de vue

# draft
settings_buttons_for_views_data = Les vues dotées d’un bouton à côté de l’adresse (true) ou dont le bouton a été retiré (false), par identifiant ; toute autre vue a un bouton si elle montre les fichiers tels qu’ils sont listés (list, grid, columns)

# draft
settings_buttons_for_views_description = Afficher un bouton pour chaque vue à côté de l’adresse : liste, grille, colonnes, et toute autre vue à laquelle le menu des boutons en donne un.

# draft
settings_buttons_for_views_description_more = Désactivé, un seul bouton les représente toutes : il montre la vue affichée et ouvre le menu Affichage, comme dans un panneau trop étroit pour eux ; un clic droit dessus permet toujours de choisir les boutons.

# draft
settings_cards = Disposition en cartes

# draft
settings_cards_description = Dessiner les panneaux, les parties de l’aperçu et le terminal comme des cartes posées sur le cadre de la fenêtre, séparées par un espace plutôt que par des traits.

# draft
settings_cards_description_more = La barre latérale, les onglets et les boutons de la fenêtre reposent sur le cadre. Quand la vue est divisée, la rangée du haut du panneau actif est soulignée et l’autre panneau est un peu plus sombre. L’espace entre deux cartes est le bord à faire glisser. Désactivé, les zones de la fenêtre sont séparées par des traits, comme dans les versions précédentes.

# draft
settings_choice_now_said = { $choice }, actuellement { $now }

# draft
settings_choices = Choix

# draft
settings_choices_none = Aucun choix ne correspond à la saisie

# draft
settings_chooser_folders_kept_state = Les dossiers où chaque programme a choisi en dernier, par la fenêtre qui répond à sa boîte de dialogue Ouvrir ou Enregistrer, selon l’id du programme ("" pour un programme qui n’en a pas) : ses dix derniers, du plus récent au plus ancien (folders), et quand il a choisi pour la dernière fois (used, en secondes depuis 1970)

# draft
settings_close = Fermer

# draft
settings_code_appearance = Clair ou sombre

# draft
settings_code_appearance_description = Afficher les fichiers source et le code dans les documents en clair ou en sombre.

# draft
settings_code_appearance_description_more = Automatique suit le thème de Skwir ; Clair ou Sombre garde le code dans le thème choisi plus bas pour cette apparence, avec sa marge, sa sélection et son fond, quelle que soit l’apparence de Skwir.

# draft
settings_code_dark_theme = Thème sombre

# draft
settings_code_dark_theme_description = Les couleurs des fichiers source et du code dans les documents quand le code est dessiné en sombre : tant que Skwir a une apparence sombre, ou toujours quand Clair ou sombre, plus haut, est réglé sur Sombre.

# draft
settings_code_dark_theme_description_more = Le choix Par défaut prend le thème de code de la palette que choisit Source des couleurs, si elle en a un pour cette apparence, sinon celui de Skwir, sur son fond sombre ; un thème apporte son propre fond, son gras et son italique. Les thèmes que vous avez ajoutés à bat, dans son dossier de thèmes, viennent après ceux de bat.

# draft
settings_code_engine = Automatique utilise

# draft
settings_code_engine_description = La grammaire qui colore un langage laissé sur Automatique plus bas, quand bat et une grammaire tree-sitter le connaissent tous les deux.

# draft
settings_code_engine_description_more = Avec bat d’abord, c’est la grammaire de bat qui le colore, ou une grammaire que vous avez ajoutée à bat ou à Sublime Text ; avec Tree-sitter d’abord, c’est la grammaire tree-sitter. Un langage que seul l’un des deux connaît est coloré par celui-là. Tree-sitter colore ce que l’aperçu contient en entier ; un fichier plus long est coloré par bat, sinon affiché sans couleurs.

# draft
settings_code_font = Police du code

# draft
settings_code_font_description = La police des fichiers source et texte, du code dans les documents, de la vue hexadécimale et du terminal, où chaque lettre a la même largeur.

# draft
settings_code_font_description_more = Automatique est la police à chasse fixe de votre bureau, telle que la lit Source des polices, sinon celle de Skwir.

# draft
settings_code_light_theme = Thème clair

# draft
settings_code_light_theme_description = Les couleurs des fichiers source et du code dans les documents quand le code est dessiné en clair : tant que Skwir a une apparence claire, ou toujours quand Clair ou sombre, plus haut, est réglé sur Clair.

# draft
settings_code_light_theme_description_more = Le choix Par défaut prend le thème de code de la palette que choisit Source des couleurs, si elle en a un pour cette apparence, sinon celui de Skwir, sur son fond clair ; un thème apporte son propre fond, son gras et son italique. Les thèmes que vous avez ajoutés à bat, dans son dossier de thèmes, viennent après ceux de bat.

# draft
settings_code_text_size = Taille du texte du code

# draft
settings_code_text_size_description = La taille du texte des fichiers source et texte, de la vue hexadécimale et du terminal ; 100 % est la taille de la police à chasse fixe de votre bureau, s’il en indique une.

# draft
settings_code_text_size_now = La taille du texte des fichiers source et texte, de la vue hexadécimale et du terminal ; 100 % est la taille de la police à chasse fixe de votre bureau, s’il en indique une, actuellement { $points } pt.

# draft
settings_code_theme_more = les thèmes que vous avez ajoutés à bat

# draft
settings_colors_from = Source des couleurs

# draft
settings_colors_from_description = Où Skwir prend ses couleurs : celles de votre bureau, ou l’une des palettes de Skwir.

# draft
settings_colors_from_description_more = Automatique lit les couleurs que votre bureau écrit pour ses applications (celles de Mandara), sinon celles de votre bureau (le jeu de couleurs de Plasma, la palette de LXQt, le thème d’Omarchy, le thème GTK que nomment GNOME, MATE, Cinnamon ou Xfce), sinon les couleurs de GTK (son thème, avec par-dessus votre propre feuille de style GTK, où un shell de bureau comme Noctalia, Caelestia ou Dux Shell écrit ses couleurs), sinon le jeu de couleurs de qt6ct, qt5ct, qtengine ou hyprqt6engine ; GTK ou Qt ne lit que celles de cette boîte à outils. Une palette garde sa propre couleur d’accentuation et apporte ses couleurs de code et de terminal, chacune en apparence claire et en apparence sombre. Un contraste renforcé, quand votre bureau le demande, est respecté quel que soit le choix.

# draft
settings_colors_from_macos = Où Skwir prend ses couleurs : celles de macOS, ou l’une des palettes de Skwir.

# draft
settings_colors_from_macos_more = Automatique reprend les couleurs dans lesquelles macOS dessine ses propres fenêtres, avec la couleur d’accentuation que vous avez choisie et son réglage Augmenter le contraste. Une palette garde sa propre couleur d’accentuation et apporte ses couleurs de code et de terminal, chacune en apparence claire et en apparence sombre. Augmenter le contraste est respecté quel que soit le choix.

# draft
settings_colors_from_windows = Où Skwir prend ses couleurs : la couleur d’accentuation de Windows, ou l’une des palettes de Skwir.

# draft
settings_colors_from_windows_more = Automatique reprend les couleurs de Skwir avec la couleur d’accentuation choisie dans les paramètres de Windows, ou les couleurs d’un thème de contraste quand l’un d’eux est actif. Une palette garde sa propre couleur d’accentuation et apporte ses couleurs de code et de terminal, chacune en apparence claire et en apparence sombre. Le contraste renforcé qu’exige un thème de contraste est respecté quel que soit le choix.

# draft
settings_contents_pinned = Garder le sommaire ouvert

# draft
settings_contents_pinned_description = Garder le sommaire d’un document ou d’un livre ouvert à côté pendant que vous lisez, le texte ou les pages rétrécis pour lui faire de la place.

# draft
settings_contents_pinned_description_more = Désactivé, il s’ouvre par-dessus ce que vous lisez et se ferme dès que vous choisissez une partie. L’épingle en haut du sommaire change aussi ce réglage.

# draft
settings_dark = Sombre

# draft
settings_dates = Dates

# draft
settings_dates_description = Les dates conviviales se lisent Aujourd’hui 14:02, mardi 09:30 ou 12 mars, avec l’heure exacte dans une info-bulle.

# draft
settings_dates_description_more = ISO affiche 2026-03-12 14:02 partout.

# draft
settings_dates_friendly = Conviviales

# draft
settings_dates_iso = ISO 8601

# draft
settings_diagram_colors = Couleurs des diagrammes

# draft
settings_diagram_colors_description = Dessiner les diagrammes Mermaid d’un document dans les couleurs de Mermaid, ou dans celles de Skwir.

# draft
settings_diagram_colors_description_more = Celles de Mermaid sont son thème clair, tel que GitHub l’affiche, ou son thème sombre quand Skwir est sombre. Les couleurs qu’un diagramme se donne lui-même sont gardées dans les deux cas.

# draft
settings_diagram_colors_mermaid = Celles de Mermaid

# draft
settings_diagram_colors_skwir = Celles de Skwir

# draft
settings_dialog = Paramètres

# draft
settings_dialog_follows = Les boîtes de dialogue suivent vos fenêtres

# draft
settings_dialog_follows_description = Quand vous revenez à une boîte de dialogue Ouvrir ou Enregistrer depuis une fenêtre de Skwir, elle va au dossier de cette fenêtre, sauf si vous y avez ouvert un autre dossier, sélectionné des fichiers ou saisi un filtre.

# draft
settings_dialog_follows_description_more = Précédent revient là où était la boîte de dialogue. Ctrl+G y va, que ce réglage soit activé ou non.

# draft
settings_differ = { $count ->
        [one] { $count } paramètre diffère de sa valeur par défaut. Les modules restent activés ou désactivés comme ils le sont.
       *[other] { $count } paramètres diffèrent de leur valeur par défaut. Les modules restent activés ou désactivés comme ils le sont.
    }

# draft
settings_does_nothing = Sans effet ici. { $why }.

# draft
settings_drafts_told_state = Langues dont la traduction a déjà été signalée comme brouillon

# draft
settings_drag_image = Fichiers glissés

# draft
settings_drag_image_description = L’aspect de plusieurs fichiers pendant que vous les faites glisser.

# draft
settings_drag_image_description_more = Éventail tient celui que vous avez pris devant deux autres qui dépassent en biais derrière lui ; Pile en pose deux autres dessous, chacun un peu plus bas ; Mosaïque en place jusqu’à quatre côte à côte, le dernier carré indiquant combien d’autres suivent ; Un seul montre celui que vous avez pris, sans les autres. Un badge les compte, sauf dans la mosaïque. Un fichier seul est toujours sa propre image.

# draft
settings_drag_image_fan = Éventail

# draft
settings_drag_image_mosaic = Mosaïque

# draft
settings_drag_image_pile = Pile

# draft
settings_drag_image_single = Un seul

# draft
settings_edit_as_text = Modifier comme texte

# draft
settings_fewer_settings = Moins de paramètres

# draft
settings_file = Fichier de paramètres

# draft
settings_file_at = { $path }. Il ne liste que ce qui diffère des valeurs par défaut.

# draft
settings_file_chooser = Boîtes de dialogue d’ouverture et d’enregistrement

# draft
settings_file_chooser_already = Les boîtes de dialogue Ouvrir et Enregistrer des autres programmes sont déjà { $chooser }

# draft
settings_file_chooser_already_desktop = Le bureau choisit déjà ce qui répond aux boîtes de dialogue Ouvrir et Enregistrer des autres programmes

# draft
settings_file_chooser_applies = S’applique au prochain démarrage du portail du bureau, à la prochaine connexion

# draft
settings_file_chooser_chosen = Boîtes de dialogue Ouvrir et Enregistrer des autres programmes : { $chooser }, dès le prochain démarrage du portail du bureau

# draft
settings_file_chooser_chosen_desktop = Le bureau choisit ce qui répond aux boîtes de dialogue Ouvrir et Enregistrer des autres programmes, dès le prochain démarrage du portail du bureau

# draft
settings_file_chooser_description = Ce qui répond aux boîtes de dialogue Ouvrir et Enregistrer des autres programmes, ceux qui en demandent une au bureau : les fenêtres de Skwir, ou les boîtes de dialogue d’un autre programme.

# draft
settings_file_chooser_description_more = Le portail du bureau lit ce réglage à son démarrage : un changement s’applique à la prochaine connexion. Les programmes qui dessinent leurs propres boîtes de dialogue les gardent.

# draft
settings_file_chooser_failed = Ce qui répond aux boîtes de dialogue Ouvrir et Enregistrer n’a pas changé : { $error }

# draft
settings_file_chooser_linked = Tenue par un autre programme : votre configuration du portail est un lien vers { $target }, que Skwir laisse tel quel. Faites le choix là

# draft
settings_file_chooser_not_installed = Skwir ne peut pas être choisi ici : son fichier de portail n’est pas installé

# draft
settings_file_chooser_pending = Modifié depuis le démarrage du portail du bureau : cela s’applique à son prochain démarrage, à la prochaine connexion

# draft
settings_file_chooser_put_back = Ce qui répondait aux boîtes de dialogue Ouvrir et Enregistrer des autres programmes est rétabli, dès le prochain démarrage du portail du bureau

# draft
settings_file_chooser_put_back_gone = Ce choix de ce qui répond aux boîtes de dialogue Ouvrir et Enregistrer a déjà été annulé

# draft
settings_file_chooser_reading = Lecture de la configuration du portail du bureau…

# draft
settings_file_chooser_refused = Aucun : le portail du bureau n’affiche aucune boîte de dialogue

# draft
settings_file_chooser_unnamed = Comme le bureau le choisit

# draft
settings_files_opacity = Opacité du fond des fichiers

# draft
settings_files_opacity_description = À quel point les fichiers et le terminal masquent ce qui est derrière la fenêtre ; à 100 % ils le masquent entièrement.

# draft
settings_files_text_size = Taille du texte des fichiers

# draft
settings_files_text_size_description = La taille à laquelle les noms et les détails sont écrits dans la liste, la grille, les colonnes et le tableau ; 100 % est la taille de l’interface.

# draft
settings_files_text_size_more = Les lignes et les libellés grandissent avec le texte, tandis que les icônes et les images gardent la taille du zoom.

# draft
settings_files_text_size_now = La taille à laquelle les noms et les détails sont écrits dans la liste, la grille, les colonnes et le tableau ; 100 % est la taille de l’interface, actuellement { $points } pt.

# draft
settings_folder_preview_add_name = Ajouter un nom

# draft
settings_folder_preview_file = Afficher un README ou une couverture

# draft
settings_folder_preview_file_description = Dans l’aperçu, montrer un dossier par l’un de ses fichiers qui dit ce qu’il contient : son README, ou la couverture d’un album ou d’un dossier de photos.

# draft
settings_folder_preview_file_description_more = Le fichier affiché est le premier des noms ci-dessous que contient le dossier. La fiche, le nombre d’éléments et les Propriétés restent ceux du dossier ; le × quitte le fichier et affiche le nombre d’éléments du dossier. Désactivé, l’aperçu d’un dossier indique combien d’éléments il contient.

# draft
settings_folder_preview_name = Nom

# draft
settings_folder_preview_name_description = Le nom d’un fichier, ou un motif où * représente n’importe quels caractères

# draft
settings_folder_preview_names = Noms

# draft
settings_folder_preview_names_description = Les fichiers recherchés, le premier d’abord : un nom, ou un motif où * représente n’importe quels caractères (cover.* trouve cover.jpg et cover.png).

# draft
settings_folder_preview_names_description_more = La casse est ignorée. Un dossier est montré par le fichier du premier nom qu’il contient dont Skwir peut afficher l’aperçu ; un fichier dont il ne peut pas afficher l’aperçu est passé au profit du suivant trouvé.

# draft
settings_folders = Arborescence

# draft
settings_folders_description = Où la barre latérale déplie une arborescence de dossiers.

# draft
settings_folders_description_more = Sous chaque emplacement, tout emplacement qui est un dossier se déplie là où il se trouve : le dossier personnel, Documents, un disque, un serveur. Dans sa propre section, une section Dossiers contient le dossier personnel, les disques et les serveurs, chacun se dépliant.

# draft
settings_folders_everywhere = Rouvrir les dossiers des autres disques et des serveurs

# draft
settings_folders_everywhere_description = Au démarrage, rouvrir aussi les dossiers laissés dépliés dans la barre latérale sur d’autres disques et sur des serveurs déjà connectés.

# draft
settings_folders_everywhere_description_more = Les lire peut réveiller des disques en veille. Désactivé, ils reviennent repliés et se rouvrent comme ils avaient été laissés dès que leur disque ou leur serveur est ouvert.

# draft
settings_folders_follow = Déplier jusqu’au dossier affiché

# draft
settings_folders_follow_description = Avec l’arborescence sous chaque emplacement, déplier l’emplacement qui contient le dossier affiché par les fichiers, jusqu’à ce dossier, même quand l’emplacement est replié.

# draft
settings_folders_follow_description_more = Désactivé, les dossiers suivent les fichiers uniquement sous un emplacement que vous avez déplié.

# draft
settings_folders_off = Désactivée

# draft
settings_folders_places = Sous chaque emplacement

# draft
settings_folders_section = Dans sa propre section

# draft
settings_font = Police

# draft
settings_font_description = La police des menus, des listes, des barres et des boîtes de dialogue de Skwir.

# draft
settings_font_description_more = Automatique est celle de votre bureau, telle que la lit Source des polices, sinon celle de Skwir, Inter.

# draft
settings_font_more = les polices installées

# draft
settings_font_not_drawn = Cette police ne peut pas être affichée

# draft
settings_fonts_from = Source des polices

# draft
settings_fonts_from_description = Où Skwir lit les polices qu’utilise le choix Automatique d’un paramètre de police, et leurs tailles.

# draft
settings_fonts_from_now_read = Actuellement { $font } en { $points } pt, tailles lues depuis { $from }.

# draft
settings_fonts_from_now_usual = Actuellement { $font } en { $points } pt, la taille habituelle du système, aucun bureau n’en indiquant une.

# draft
settings_fonts_from_system = Automatique est la police du système, à la taille qu’utilisent ses applications ; Polices de Skwir utilise les polices fournies avec Skwir, Inter et JetBrains Mono, à la même taille.

# draft
settings_fonts_from_system_now = Automatique est la police du système, à la taille qu’utilisent ses applications ; Polices de Skwir utilise les polices fournies avec Skwir, Inter et JetBrains Mono, à la même taille. { $now }

# draft
settings_fonts_from_toolkits = Automatique lit les réglages propres à votre bureau, sinon ceux de GTK, sinon ceux de Qt. Polices de Skwir utilise les polices fournies avec Skwir, Inter et JetBrains Mono, aux tailles que lit Automatique. GTK ou Qt ne lit que les réglages de cette boîte à outils, pour le cas où les deux nomment des polices différentes.

# draft
settings_fonts_from_toolkits_now = Automatique lit les réglages propres à votre bureau, sinon ceux de GTK, sinon ceux de Qt. Polices de Skwir utilise les polices fournies avec Skwir, Inter et JetBrains Mono, aux tailles que lit Automatique. GTK ou Qt ne lit que les réglages de cette boîte à outils, pour le cas où les deux nomment des polices différentes. { $now }

# draft
settings_fonts_from_windows = Automatique est la police d’interface de Windows, à la taille qu’utilisent ses nouvelles applications, multipliée par la Taille du texte de ses paramètres d’Accessibilité ; Polices de Skwir utilise les polices fournies avec Skwir, Inter et JetBrains Mono, à la même taille.

# draft
settings_fonts_from_windows_now = Automatique est la police d’interface de Windows, à la taille qu’utilisent ses nouvelles applications, multipliée par la Taille du texte de ses paramètres d’Accessibilité ; Polices de Skwir utilise les polices fournies avec Skwir, Inter et JetBrains Mono, à la même taille. { $now }

# draft
settings_found_on = { $page } › { $section }

# draft
settings_full_path = Afficher le chemin complet

# draft
settings_full_path_description = Afficher le chemin entier d’un dossier au-dessus de ses fichiers, depuis la racine, chaque dossier sous son propre nom : / › home › someone › Documents › 2026.

# draft
settings_full_path_description_more = Désactivé, il commence au dossier le plus profond de la barre latérale qui le contient, sous le nom que lui donne la barre latérale : Documents › 2026, ou le nom d’un disque pour un dossier sur un disque.

# draft
settings_grammar_added = { $program } : { $grammar }

# draft
settings_grammar_added_problem = { $detail } · { $grammar } de { $program } : { $problem }

# draft
settings_grammar_automatic = Automatique ({ $now })

# draft
settings_grammar_being_checked = { $grammar }, en cours de vérification

# draft
settings_grammar_checking = Vérification…

# draft
settings_grammar_colors_folder = couleurs tirées de { $folder }

# draft
settings_grammar_colors_queries = couleurs tirées { $source ->
        [skwir] des requêtes de Skwir
        [tree-sitter] des requêtes de la CLI tree-sitter
        [zed] des requêtes de Zed
        [helix] des requêtes d’Helix
        [neovim] des requêtes de Neovim
        [emacs] des requêtes d’Emacs
       *[system] des requêtes du système
    }

# draft
settings_grammar_combined = { $queries }, avec { $library ->
        [skwir] une bibliothèque du dossier de Skwir
        [tree-sitter] la bibliothèque de la CLI tree-sitter
        [zed] la bibliothèque de Zed
        [helix] la bibliothèque d’Helix
        [neovim] la bibliothèque de Neovim
        [emacs] la bibliothèque d’Emacs
       *[system] la bibliothèque du système
    }

# draft
settings_grammar_folder_add = Ajouter un dossier

# draft
settings_grammar_folder_held = Contenu

# draft
settings_grammar_folder_name = Dossier

# draft
settings_grammar_folders = Où les grammaires ont été cherchées

# draft
settings_grammar_folders_description = Chaque dossier que Skwir a lu à la recherche de grammaires tree-sitter, et les langages qu’il contenait.

# draft
settings_grammar_folders_description_more = Ce qui a failli être trouvé vient en premier, chaque fois avec ce qu’il faut faire : un dépôt placé un dossier trop profond, une bibliothèque sans requêtes pour colorer, un dossier que nomme la configuration de la CLI tree-sitter et qui n’existe pas.

# draft
settings_grammar_folders_nearly = Où les grammaires ont été cherchées : { $count ->
        [one] { $count } presque trouvée
       *[other] { $count } presque trouvées
    }

# draft
settings_grammar_for_data = Ce qui colore chaque langage choisi sur la page Lecture : le nom d’un langage, en minuscules, associé à bat, à plain, ou à l’endroit où sa grammaire tree-sitter a été trouvée (skwir, tree-sitter, zed, helix, neovim, system, emacs)

# draft
settings_grammar_gone_bat = { $detail } · la grammaire de bat choisie n’est plus là : Automatique

# draft
settings_grammar_gone_plain = { $detail } · le choix Texte brut n’est plus là : Automatique

# draft
settings_grammar_gone_tree = { $detail } · la grammaire de { $source } choisie n’est plus là : Automatique

# draft
settings_grammar_held_languages = { $source } : { $languages }

# draft
settings_grammar_held_more = { $source } : { $count ->
        [one] { $count } langage
       *[other] { $count } langages
    } : { $languages }

# draft
settings_grammar_held_nothing = { $source } : rien

# draft
settings_grammar_held_others = { $count ->
        [one] { $count } autre
       *[other] { $count } autres
    }

# draft
settings_grammar_nearly = { $source } : { $said }

# draft
settings_grammar_no_language = Aucun langage n’est indiqué

# draft
settings_grammar_none_there = aucun de ses dossiers n’existe : { $folders }

# draft
settings_grammar_not_checked = Non vérifiée ({ $why }) : vérifiée de nouveau à l’ouverture des paramètres

# draft
settings_grammar_not_saved = La grammaire choisie n’a pas été enregistrée : { $error }

# draft
settings_grammar_plain = Texte brut

# draft
settings_grammar_tree = { $source } (tree-sitter)

# draft
settings_grammar_unknown = { $grammar } n’est pas une grammaire que l’on peut choisir

# draft
settings_grid_fill = Remplir les vignettes

# draft
settings_grid_fill_description = Recadrer chaque vignette de la grille en carré, pour qu’un dossier d’images se lise comme une galerie.

# draft
settings_grid_fill_description_more = Désactivé, chaque image s’affiche en entier.

# draft
settings_grid_pack_folders = Afficher côte à côte les petits groupes de dossiers

# draft
settings_grid_pack_folders_description = Quand la grille est groupée par dossier, mettre sur une même rangée les groupes voisins qui y tiennent.

# draft
settings_grid_pack_folders_more = Désactivé, chaque dossier commence une nouvelle rangée.

# draft
settings_hidden_look = Apparence des fichiers cachés

# draft
settings_hidden_look_description = Comment les fichiers et dossiers cachés sont dessinés quand ils sont affichés.

# draft
settings_hidden_look_description_more = Estompés dessine leur icône ou leur vignette plus pâle, mais pas leur nom, pour qu’ils se distinguent d’un fichier coupé, qui s’estompe tout entier ; celui que le système cache, dont le nom ne commence pas par un point, porte aussi un œil barré. Marqués met un œil barré sur chacun à la place. Comme les autres fichiers ne le met que sur ceux dont le nom ne commence pas par un point.

# draft
settings_hidden_look_dimmed = Estompés

# draft
settings_hidden_look_marked = Marqués

# draft
settings_hidden_look_plain = Comme les autres fichiers

# draft
settings_hints_state = Commandes dont l’indication de raccourci a déjà été affichée

# draft
settings_icon_theme = Thème d’icônes

# draft
settings_icon_theme_description = Les icônes avec lesquelles Skwir dessine les fichiers, les dossiers et les emplacements.

# draft
settings_icon_theme_description_more = Automatique suit le choix de votre bureau.

# draft
settings_icon_theme_more = les thèmes d’icônes installés

# draft
settings_in_memory = Les paramètres sont gardés en mémoire pour cette session.

# draft
settings_intro_ai = Les modèles qu’utilisent certains modules : ce que fait chacun, la place qu’il prend et où il se trouve. Un modèle n’est téléchargé que si vous le demandez, et s’exécute sur cet ordinateur : ce qu’il lit reste ici.

# draft
settings_intro_appearance = L’apparence de Skwir.

# draft
settings_intro_changed = Chaque paramètre qui diffère de sa valeur par défaut et chaque module activé ou désactivé par rapport à Skwir tel qu’il est livré, chacun avec son moyen d’y revenir.

# draft
settings_intro_custom_actions = Vos propres programmes, exécutés sur ce qui est choisi depuis son menu, la palette ou un raccourci, et les actions que d’autres gestionnaires de fichiers gardent pour vous. Ouvrir avec › Ajouter une action personnalisée… en commence une pour ce qui est sélectionné.

# draft
settings_intro_exclusions = Les fichiers et dossiers que Skwir laisse de côté : dans les recherches, le décompte des étiquettes et la chronologie, sous le dossier où ils cherchent, et dans ce que voient les agents, les modules externes à Skwir et les modèles d’IA. Les exclusions de Skwir sont rangées par catégories, chacune avec son interrupteur ; cochez ou décochez chacune, ou ajoutez les vôtres. Vos Secrets sont aussi tenus hors des index auxquels Skwir peut les signaler (Index).

# draft
settings_intro_exclusions_no_index = Les fichiers et dossiers que Skwir laisse de côté : dans les recherches, le décompte des étiquettes et la chronologie, sous le dossier où ils cherchent, et dans ce que voient les agents, les modules externes à Skwir et les modèles d’IA. Les exclusions de Skwir sont rangées par catégories, chacune avec son interrupteur ; cochez ou décochez chacune, ou ajoutez les vôtres.

# draft
settings_intro_general = La langue que parle Skwir, ce qu’il fait au démarrage et des dossiers qu’ouvrent d’autres programmes, des onglets, de la vue divisée et de l’adresse, de ce que vous glissez-déposez ou supprimez, et pendant qu’une opération s’exécute. Les modifications s’appliquent dès que vous les faites.

# draft
settings_intro_index_contents = Ce qui rend les recherches rapides : un index des noms, qui indique quels fichiers portent un nom donné, et un index des contenus, qui indique quels fichiers contiennent un mot, chacun là où il prouve qu’il est à jour. Là où aucun index ne répond, une recherche parcourt chaque dossier.

# draft
settings_intro_keyboard = Chaque action et ses touches, regroupées selon l’endroit où elles agissent. Cliquez sur une touche pour la changer, ou sur + pour en ajouter une : les vôtres y remplacent celles de Skwir sur les mêmes touches.

# draft
settings_intro_media = Comment les images se suivent, comment l’audio et la vidéo sont lus, comment les modèles 3D sont dessinés et sur quel fond sont dessinées les cartes.

# draft
settings_intro_network = Les serveurs de la section Réseau de la barre latérale, ajoutés, modifiés et retirés ici comme depuis leurs menus, et l’endroit où sont conservés ceux ajoutés par leur adresse ; puis les outils qui ouvrent une adresse.

# draft
settings_intro_notes = Étiquettes, notes et commentaires : comment les étiquettes sont proposées, et les stockages où elles sont conservées, pour que le bureau, un Mac et d’autres applications les voient aussi. Chaque stockage est lu, et ce qu’ils contiennent est fusionné. Chacun est écrit selon votre choix : jamais ; là où le fichier y a déjà des annotations ; là, et aussi là où le volume du fichier ne garde pas d’attributs (un seul stockage y est alors commencé, celui que son dossier utilise déjà en premier) ; ou pour chaque fichier modifié.

# draft
settings_intro_plugins = Tout ce qui va au-delà du noyau est un module. En désactiver un retire ses commandes, ses vues et ses paramètres jusqu’à ce qu’il soit réactivé.

# draft
settings_intro_privacy = Ce qui quitte cet ordinateur. Un agent qui pilote Skwir, comme un module externe à Skwir, ne voit jamais un dossier privé : ni ses noms, ni ce que contiennent ses fichiers. Ce que chaque module peut faire est indiqué sur sa ligne de la page Modules.

# draft
settings_intro_reading = Comment se lisent dans l’aperçu les documents, les livres, les bandes dessinées, le Markdown, le texte et le code, et quel moteur lit chacun d’eux.

# draft
settings_intro_terminal = Le volet du terminal, et le shell qui exécute une commande sur la sélection.

# draft
settings_intro_views = Comment un dossier montre ses fichiers : leur ordre, la place et l’apparence des fichiers cachés, la façon dont leur taille est comptée, la grille, les colonnes de la liste, les vignettes dessinées pour eux, ce que montre son aperçu, et ce que Git en dit.

# draft
settings_keep_awake = Empêcher la mise en veille pendant une opération

# draft
settings_keep_awake_description = Tant qu’une copie, un déplacement ou une autre opération s’exécute sans être suspendu, l’ordinateur ne se met pas en veille de lui-même.

# draft
settings_keep_awake_description_more = Fermer l’écran d’un ordinateur portable le met tout de même en veille.

# draft
settings_language_add = Ajouter un langage

# draft
settings_language_files = Fichiers

# draft
settings_language_name = Langage

# draft
settings_languages = Langages

# draft
settings_languages_description = Chaque langage pour lequel une grammaire a été trouvée ou ajoutée, avec les fichiers écrits dans ce langage et la grammaire qui les colore.

# draft
settings_languages_description_at = Automatique suit le choix ci-dessus. bat colore avec sa propre grammaire, ou avec celle que vous avez ajoutée à bat ou à Sublime Text. Chaque grammaire tree-sitter est nommée d’après l’endroit où elle a été trouvée, et celle qui ne peut pas servir est grisée, avec la raison. Texte brut affiche les fichiers sans couleurs. Les grammaires tree-sitter sont cherchées dans le dossier des grammaires de Skwir ({ $folder }) et là où la CLI tree-sitter, Zed, Helix, Neovim, Emacs et le système les gardent. Le dépôt d’une grammaire placé dans le dossier des grammaires de Skwir colore avec ses propres requêtes, compilé ou non : non compilé, ses requêtes colorent la grammaire du même langage trouvée ailleurs (Emacs ne garde pas de requêtes avec ses grammaires). Dans ce dossier, languages.toml indique quels fichiers colore un langage.

# draft
settings_languages_description_more = Automatique suit le choix ci-dessus. bat colore avec sa propre grammaire, ou avec celle que vous avez ajoutée à bat ou à Sublime Text. Chaque grammaire tree-sitter est nommée d’après l’endroit où elle a été trouvée, et celle qui ne peut pas servir est grisée, avec la raison. Texte brut affiche les fichiers sans couleurs. Les grammaires tree-sitter sont cherchées dans le dossier des grammaires de Skwir et là où la CLI tree-sitter, Zed, Helix, Neovim, Emacs et le système les gardent. Le dépôt d’une grammaire placé dans le dossier des grammaires de Skwir colore avec ses propres requêtes, compilé ou non : non compilé, ses requêtes colorent la grammaire du même langage trouvée ailleurs (Emacs ne garde pas de requêtes avec ses grammaires). Dans ce dossier, languages.toml indique quels fichiers colore un langage.

# draft
settings_launch_opens = Ouvrir les dossiers d’autres programmes dans

# draft
settings_launch_opens_description = Où s’ouvre un dossier qu’un autre programme ouvre dans Skwir déjà lancé : Afficher dans le dossier d’un navigateur, un lanceur, ou `skwir` suivi d’un dossier tapé dans un terminal.

# draft
settings_launch_opens_description_more = Avec Une nouvelle fenêtre, le dossier s’ouvre dans une fenêtre à lui ; avec Un onglet, il s’ouvre dans un onglet de la dernière fenêtre utilisée, et Skwir relancé sans dossier met cette fenêtre au premier plan.

# draft
settings_launch_opens_tab = Un onglet

# draft
settings_launch_opens_window = Une nouvelle fenêtre

# draft
settings_less = Moins

# draft
settings_light = Clair

# draft
settings_model_perspective = Perspective

# draft
settings_model_perspective_description = Dessiner les modèles 3D en perspective, les parties proches plus grandes, comme les voit un appareil photo.

# draft
settings_model_perspective_description_more = Désactivé, chaque partie garde sa taille à toute profondeur, comme dans l’image du modèle et dans un dessin technique.

# draft
settings_model_smooth = Ombrage lisse

# draft
settings_model_smooth_description = Ombrer les modèles 3D en douceur d’une face à l’autre, comme se lit le mieux une surface numérisée ou sculptée.

# draft
settings_model_smooth_description_more = Désactivé, chaque face est ombrée à plat, si bien que les facettes et les arêtes d’une pièce imprimée se voient.

# draft
settings_models = Modèles inutilisés

# draft
settings_models_description = Trouvés sur cet ordinateur, et qu’aucun module activé n’utilise.

# draft
settings_models_detail = Où il se trouve

# draft
settings_models_kept = Ce modèle est utilisé, et son module ne le supprime pas

# draft
settings_models_name = Modèle

# draft
settings_models_remove_asks = Supprimer { $model } libère { $size } dans votre dossier de données : il faudra le télécharger de nouveau pour s’en servir.

# draft
settings_models_shared = Plus d’un module activé utilise ce modèle : désactivez-les tous sauf un pour le supprimer

# draft
settings_models_unknown = Aucun modèle { $id } sur cet ordinateur

# draft
settings_more = Plus

# draft
settings_more_settings = Plus de paramètres ({ $count })

# draft
settings_narrow_choices = Tapez pour affiner

# draft
settings_no_file = Il n’y a pas encore de fichier de paramètres : chaque paramètre a sa valeur par défaut

# draft
settings_no_plugin = Aucun module ne correspond à { $typed }.

# draft
settings_not_installed = { $name } (non installé)

# draft
settings_nothing_changed = Chaque paramètre a sa valeur par défaut, et chaque module est tel qu’il est livré avec Skwir.

# draft
settings_nothing_found = Rien ne correspond à { $typed }.

# draft
settings_notify_desktop = Prévenir le bureau quand une longue opération se termine

# draft
settings_notify_desktop_description = Le bureau affiche une notification quand une opération qui a duré 5 secondes ou plus se termine, ou attend son serveur, alors que la fenêtre de Skwir est en arrière-plan.

# draft
settings_notify_desktop_description_more = Fenêtre fermée, chaque opération qui se termine est signalée. Un clic sur la notification fait revenir la fenêtre, Activité ouverte. Les notifications sont retirées dès que vous revenez dans la fenêtre.

# draft
settings_opacity = Opacité de l’arrière-plan

# draft
settings_opacity_below = En dessous de 100 %, ce qui est derrière la fenêtre transparaît, flouté là où votre bureau le floute ; le texte, les icônes, les images, les menus et les boîtes de dialogue restent opaques. Sur un fond chargé ou contrasté, le texte peut être moins lisible. Tant que votre bureau demande un contraste renforcé, la fenêtre reste opaque.

# draft
settings_opacity_description = À quel point les barres, les onglets, la barre latérale et les barres de l’aperçu masquent ce qui est derrière la fenêtre ; à 100 % ils le masquent entièrement.

# draft
settings_open_file = Ouvrir

# draft
settings_page_empty = Rien à régler ici pour l’instant.

# draft
settings_page_modified = { $count }

# draft
settings_page_named = Page

# draft
settings_pages = Pages

# draft
settings_path_not_set = Non défini

# draft
settings_peek_header = En-tête dans le coup d’œil et la visionneuse

# draft
settings_peek_header_description = Dans le coup d’œil et dans la visionneuse (skw), afficher le même en-tête au-dessus du fichier, avec les boutons qu’il contient.

# draft
settings_peek_header_description_more = Désactivé, ils montrent le fichier seul, et les boutons de l’en-tête partent avec lui : Propriétés, le bouton de fermeture du coup d’œil, et les boutons de fenêtre de la visionneuse là où l’en-tête est sa barre de titre. Échap ferme l’un comme l’autre.

# draft
settings_plugin_absent = Cette version de Skwir n’intègre pas ce module.

# draft
settings_plugin_enabled = Activé

# draft
settings_plugin_from = Installé depuis { $origin }

# draft
settings_plugin_may = Autorisations : { $what }

# draft
settings_plugin_off = Activez le module pour modifier ses paramètres.

# draft
settings_plugin_pages = Paramètres des modules

# draft
settings_plugin_requirement_found = { $program } disponible

# draft
settings_plugin_requirement_missing = { $program } introuvable — { $purpose }

# draft
settings_plugin_requirement_missing_nix = { $program } introuvable — { $purpose } : activez { $flag } dans le paquet Nix de Skwir

# draft
settings_plugin_requirement_missing_package = { $program } introuvable — { $purpose } : { $package } l’installe

# draft
settings_plugin_settings = Paramètres

# draft
settings_plugin_with_group = S’active avec son groupe

# draft
settings_plugins_caption = Modules

# draft
settings_plugins_filter = Filtrer par nom ou par fonction

# draft
settings_plugins_filter_label = Filtrer les modules

# draft
settings_plugins_group_count = { $on ->
        [one] { $on } activé sur { $of }
       *[other] { $on } activés sur { $of }
    }

# draft
settings_plugins_group_lacks = { $program } introuvable — { $purposes }

# draft
settings_plugins_group_lacks_nix = { $program } introuvable — { $purposes } : activez { $flag } dans le paquet Nix de Skwir

# draft
settings_plugins_group_lacks_one_of = { $programs } introuvables — { $purposes } : installez-en un

# draft
settings_plugins_group_lacks_one_of_nix = { $programs } introuvables — { $purposes } : activez { $flags } dans le paquet Nix de Skwir

# draft
settings_plugins_group_lacks_one_of_packages = { $programs } introuvables — { $purposes } : installez { $packages }

# draft
settings_plugins_group_lacks_package = { $program } introuvable — { $purposes } : { $package } l’installe

# draft
settings_plugins_new = Nouveau

# draft
settings_plugins_outside = Modules externes

# draft
settings_preview_header = En-tête au-dessus de l’aperçu

# draft
settings_preview_header_description = Dans le panneau d’aperçu, afficher l’icône, le nom, le type, la taille, la date, la note et les étiquettes du fichier au-dessus de ce qu’il montre.

# draft
settings_preview_header_description_more = Désactivé, l’aperçu commence par le fichier lui-même, et Propriétés, quand il est affiché, indique aussi le nom et le type. Un clic droit sur l’en-tête le masque aussi.

# draft
settings_preview_opacity = Opacité de l’arrière-plan de l’aperçu

# draft
settings_preview_opacity_description = À quel point un aperçu masque ce qui est derrière la fenêtre, quoi qu’il affiche.

# draft
settings_preview_opacity_description_more = Cela vaut pour un texte, un tableau, de la musique, l’espace autour d’une image, une page ou un film, et les Propriétés à côté ; à 100 %, l’aperçu masque entièrement ce qui est derrière. En dessous, ce qui est derrière la fenêtre transparaît, flouté là où votre bureau le floute ; le texte, les icônes, les images, les menus et les boîtes de dialogue restent opaques. Sur un fond chargé ou contrasté, le texte peut être moins lisible. Tant que votre bureau demande un contraste renforcé, la fenêtre reste opaque.

# draft
settings_printed_pages = Numéros de page imprimés

# draft
settings_printed_pages_description = Indiquer où vous en êtes par les numéros de page que liste l’édition imprimée d’un livre, ou avec lesquels les pages d’un PDF sont imprimées.

# draft
settings_printed_pages_description_more = Par exemple page 47 sur 312 plutôt que chapitre 3 sur 12 ; un livre qui n’en a pas compte en chapitres.

# draft
settings_read_ahead = Lecture anticipée

# draft
settings_read_ahead_description = Quand vous passez d’une image à l’autre, dans le volet d’aperçu, dans le coup d’œil ou en plein écran, décoder la suivante avant que vous y arriviez, pour qu’elle s’affiche aussitôt.

# draft
settings_read_ahead_description_more = Dans le volet, l’aperçu lit en avance une fois que deux pas sont allés dans le même sens, et garde pendant ce temps une image de plus en mémoire. Désactivé, chaque image est décodée quand vous y arrivez.

# draft
settings_read_only = Votre fichier de paramètres est en lecture seule (un lien de Home Manager, par exemple) : une modification faite ici n’est pas conservée. Modifiez les paramètres là où ils sont déclarés.

# draft
settings_reader_continuous = Défilement continu

# draft
settings_reader_continuous_description = Lire un document, un livre mis en pages ou une bande dessinée en une seule colonne qui défile.

# draft
settings_reader_continuous_description_more = Désactivé, une page s’affiche à la fois. Le bouton du lecteur change aussi ce réglage.

# draft
settings_reader_drag = Glisser pour déplacer la page

# draft
settings_reader_drag_description = Faire glisser sur le texte d’une page déplace la page, comme le ferait une main, au lieu de sélectionner le texte.

# draft
settings_reader_drag_description_more = Là où il n’y a pas de texte à sélectionner (les marges et les images d’une page, une page sans texte, autour des pages et entre elles, une image agrandie), faire glisser déplace ce qui est affiché dans tous les cas, de même qu’avec le bouton du milieu. Le bouton du lecteur change aussi ce réglage.

# draft
settings_reading_font = Police de lecture

# draft
settings_reading_font_description = La police dans laquelle se lisent les livres, les fichiers Markdown et HTML, les documents et les courriels.

# draft
settings_reading_font_description_more = Automatique est la police de document de votre bureau, telle que la lit Source des polices, sinon celle de l’interface.

# draft
settings_reading_text_size = Taille du texte de lecture

# draft
settings_reading_text_size_description = La taille à laquelle s’ouvrent les livres, les fichiers Markdown et HTML, les documents et les courriels ; 100 % est la taille à laquelle les navigateurs écrivent le texte d’une page.

# draft
settings_reading_text_size_now = La taille à laquelle s’ouvrent les livres, les fichiers Markdown et HTML, les documents et les courriels ; 100 % est la taille à laquelle les navigateurs écrivent le texte d’une page, actuellement { $points } pt.

# draft
settings_reading_width = Largeur de lecture

# draft
settings_reading_width_comfortable = Confortable

# draft
settings_reading_width_description = Jusqu’où peuvent s’allonger les lignes d’un livre, d’un fichier Markdown ou HTML avant que le texte cesse de s’élargir et se centre dans l’aperçu.

# draft
settings_reading_width_description_more = Étroite fait environ 65 caractères, Confortable 85, Large 110 ; Pleine largeur occupe tout le volet, avec de petites marges.

# draft
settings_reading_width_full = Pleine largeur

# draft
settings_reading_width_narrow = Étroite

# draft
settings_reading_width_wide = Large

# draft
settings_requirement_missing = { $name } introuvable : { $purpose }

# draft
settings_restore_all = Tout rétablir…

# draft
settings_restore_confirm = Cliquez encore pour rétablir

# draft
settings_restore_default = Rétablir la valeur par défaut : { $default }

# draft
settings_restore_defaults = Valeurs par défaut

# draft
settings_restore_unset = Rétablir la valeur par défaut (non défini)

# draft
settings_revert = Rétablir

# draft
settings_saved = Enregistré

# draft
settings_saving = Enregistrement…

# draft
settings_search = Rechercher dans les paramètres

# draft
settings_search_results = Résultats de la recherche

# draft
settings_single_tab = Afficher un onglet seul

# draft
settings_single_tab_description = Afficher les onglets même quand la fenêtre n’en a qu’un, nommé comme l’emplacement qu’il affiche.

# draft
settings_single_tab_description_more = Désactivé, les listes prennent la place de la barre d’onglets ; Nouvel onglet reste dans le menu Plus et sur Ctrl+T.

# draft
settings_size_step_points = { $step } ({ $points } pt)

# draft
settings_slideshow = Diaporama

# draft
settings_slideshow_description = Combien de temps un diaporama affiche chaque image.

# draft
settings_slideshow_description_more = Un diaporama montre en plein écran les images du dossier ou de la recherche, dans l’ordre où elles sont listées, de celle qui est affichée jusqu’à la dernière.

# draft
settings_slideshow_pace = { $count ->
        [one] { $count } seconde
       *[other] { $count } secondes
    }

# draft
settings_specimen = Voix ambiguë d’un cœur qui, au zéphyr, préfère les jattes de kiwis. 0123456789

# draft
settings_table_cell = { $section } : { $setting }

# draft
settings_tabs_at = Afficher les onglets

# draft
settings_tabs_at_description = Où sont listés les onglets.

# draft
settings_tabs_at_description_more = Au-dessus des fichiers, une barre au-dessus des panneaux les contient, côte à côte. Dans la barre latérale, ils forment son premier groupe, une ligne chacun, et les panneaux commencent en haut de la fenêtre ; tant que la barre latérale est masquée, ou la fenêtre trop étroite pour elle, ils reviennent au-dessus des fichiers.

# draft
settings_tabs_at_sidebar = Dans la barre latérale

# draft
settings_tabs_at_strip = Au-dessus des fichiers

# draft
settings_text_continuous = Défilement continu du texte

# draft
settings_text_continuous_description = Lire un livre, un document, une page en mode lecture ou un message en une seule colonne qui défile.

# draft
settings_text_continuous_description_more = Désactivé, le texte s’affiche un écran à la fois, qui se termine sur une ligne entière : la molette, les flèches et Page suiv. le font avancer, et après la dernière page d’un chapitre vient le chapitre suivant. Le bouton à côté de la taille du texte change aussi ce réglage.

# draft
settings_text_size = Taille du texte

# draft
settings_text_size_description = La taille à laquelle Skwir écrit ses menus, ses barres, la barre latérale, les boîtes de dialogue et les vues de fichiers ; 100 % est { $desktop ->
        [system] la taille du texte de votre système
        [desktop] la taille de police de votre bureau
       *[usual] la taille habituelle, car aucun bureau n’en indique
    }.

# draft
settings_text_size_more = Les barres, les lignes et les menus grandissent avec le texte ; les icônes gardent leur taille.

# draft
settings_text_size_now = La taille à laquelle Skwir écrit ses menus, ses barres, la barre latérale, les boîtes de dialogue et les vues de fichiers ; 100 % est { $desktop ->
        [system] la taille du texte de votre système
        [desktop] la taille de police de votre bureau
       *[usual] la taille habituelle, car aucun bureau n’en indique
    }, actuellement { $points } pt.

# draft
settings_text_size_preview_buttons = Les boutons de taille de l’aperçu ne changent toujours que le fichier affiché.

# draft
settings_theme = Thème

# draft
settings_theme_description = Suivre la préférence claire ou sombre du bureau, ou toujours utiliser l’une des deux.

# draft
settings_title_ai = IA

# draft
settings_title_appearance = Apparence

# draft
settings_title_bar = Barre de titre

# draft
settings_title_bar_description = Où se trouvent le titre de la fenêtre et ses boutons.

# draft
settings_title_bar_description_here = Système : la barre de titre du système, ou une barre de Skwir qui lui ressemble là où le système n’en dessine pas (GNOME). Compacte : une barre fine de Skwir sur le cadre de la fenêtre, le titre au milieu. Dans la ligne du haut : les boutons aux deux bouts de la ligne du haut de Skwir, dont les parties vides déplacent la fenêtre, comme dans les applications de GNOME. Automatique est la barre de titre du système là où il en dessine une, la ligne du haut là où il n’en dessine pas. { $here }

# draft
settings_title_bar_description_more = Système : la barre de titre du système, ou une barre de Skwir qui lui ressemble là où le système n’en dessine pas (GNOME). Compacte : une barre fine de Skwir sur le cadre de la fenêtre, le titre au milieu. Dans la ligne du haut : les boutons aux deux bouts de la ligne du haut de Skwir, dont les parties vides déplacent la fenêtre, comme dans les applications de GNOME. Automatique est la barre de titre du système là où il en dessine une, la ligne du haut là où il n’en dessine pas.

# draft
settings_title_changed = Modifiés par vous

# draft
settings_title_custom_actions = Actions personnalisées

# draft
settings_title_exclusions = Exclusions

# draft
settings_title_general = Général

# draft
settings_title_index = Index

# draft
settings_title_keyboard = Clavier

# draft
settings_title_media = Images et médias

# draft
settings_title_network = Réseau

# draft
settings_title_notes = Étiquettes et annotations

# draft
settings_title_plugins = Modules

# draft
settings_title_privacy = Confidentialité

# draft
settings_title_reading = Lecture

# draft
settings_title_terminal = Terminal

# draft
settings_title_views = Dossiers et vues

# draft
settings_unfolded_state = Les pages des paramètres dépliées pour montrer tous leurs paramètres

# draft
settings_up_button = Afficher un bouton Dossier parent

# draft
settings_up_button_description = Afficher Dossier parent après Précédent et Suivant : il mène au dossier qui contient celui affiché, ou à l’emplacement qui le précède dans son fil d’Ariane, comme Alt+Haut.

# draft
settings_up_button_description_more = Désactivé, l’avant-dernier segment du fil d’Ariane y mène.

# draft
settings_wrap_lines = Retour à la ligne automatique

# draft
settings_wrap_lines_description = Renvoyer à la ligne les longues lignes d’un fichier texte, à la largeur du volet, le numéro d’une ligne sur sa première rangée.

# draft
settings_wrap_lines_description_more = Désactivé, elles se prolongent sur le côté et le volet défile avec elles.

# draft
shell_address = Adresse

# draft
shell_address_placeholder = Chemin, query:… ou emplacement

# draft
shell_cannot_rename = Impossible de renommer ceci

# draft
shell_compared_differs = { $what } : ne correspond pas au presse-papiers

# draft
shell_compared_differs_text = Le texte ne correspond pas au presse-papiers

# draft
shell_compared_nothing = { $what } : rien de comparable dans le presse-papiers

# draft
shell_compared_nothing_text = Aucun texte comparable dans le presse-papiers

# draft
shell_compared_same = { $what } : correspond au presse-papiers

# draft
shell_compared_same_text = Le texte correspond au presse-papiers

# draft
shell_copied_text = Texte copié

# draft
shell_copied_what = Copié : { $what }

# draft
shell_find = Rechercher

# draft
shell_find_before = Rechercher avant le curseur

# draft
shell_find_none = Aucun nom ne contient { $pattern }

# draft
shell_find_nothing = Rien à rechercher à nouveau : appuyez d’abord sur /

# draft
shell_hidden_shown = Les fichiers cachés sont maintenant affichés, dont { $name }

# draft
shell_new_file_accept = Créer

# draft
shell_new_file_placeholder = Nom du fichier, ou nom de dossier terminé par /

# draft
shell_new_file_title = Nouveau fichier

# draft
shell_new_folder_accept = Créer

# draft
shell_new_folder_placeholder = Nom du dossier

# draft
shell_new_folder_title = Nouveau dossier

# draft
shell_no_other_pane = Il n’y a pas d’autre panneau : divisez d’abord la vue

# draft
shell_no_player = Rien ne joue ni n’est prêt à jouer

# draft
shell_no_such_part = Aucune partie de la fenêtre ne s’appelle { $part }

# draft
shell_no_view = aucune vue enregistrée

# draft
shell_not_carried_out = La commande ui.{ $command } n’est pas exécutée ici

# draft
shell_nothing_new = Rien de nouveau ne peut être créé ici

# draft
shell_nothing_selected = Sélectionnez d’abord un fichier ou un dossier

# draft
shell_placeholder_said = { $title }. { $detail }

# draft
shell_preview_takes_no_keys = Ce que montre l’aperçu ne prend aucune touche

# draft
shell_quit_one_waits_for_server = Une opération attend que son serveur réponde de nouveau pour reprendre d’elle-même. Skwir peut l’attendre sans sa fenêtre, puis quitter. Vous pouvez aussi l’arrêter maintenant : elle ne reprendra pas, et ce qu’elle a déjà fait reste en place.

# draft
shell_quit_waits_for_server = { $action } : cette opération attend que son serveur réponde de nouveau pour reprendre d’elle-même. Skwir peut l’attendre sans sa fenêtre, puis quitter. Vous pouvez aussi l’arrêter maintenant : elle ne reprendra pas, et ce qu’elle a déjà fait reste en place.

# draft
shell_rename_accept = Renommer

# draft
shell_rename_one = sélectionnez exactement un élément à renommer

# draft
shell_rename_placeholder = Nouveau nom

# draft
shell_rename_title = Renommer

# draft
shell_renamed_both = { $unhid }. { $left }

# draft
shell_renamed_filtered = { $count ->
        [1] { $name } est renommé, mais le filtre l’exclut
        [one] { $count } élément renommé est exclu par le filtre
       *[other] { $count } éléments renommés sont exclus par le filtre
    }

# draft
shell_renamed_not_shown = { $count ->
        [1] { $name } est renommé, mais n’est pas affiché ici
        [one] { $count } élément renommé n’est pas affiché ici
       *[other] { $count } éléments renommés ne sont pas affichés ici
    }

# draft
shell_reveal_gone = { $name } n’existe plus

# draft
shell_reveal_not_here = Skwir ne suit aucun lien vers une autre machine ni vers un disque qui n’est pas encore monté

# draft
shell_text_size = { $part } : { $size }

# draft
shell_unknown_view = vue inconnue `{ $view }`

# draft
shortcuts_all = Tous les raccourcis…

# draft
shortcuts_close = Fermer

# draft
shortcuts_continued = { $heading } (suite)

# draft
shortcuts_elsewhere = Ailleurs

# draft
shortcuts_filter = Filtrer par action ou par touches

# draft
shortcuts_none = Aucun raccourci ne correspond à { $query }.

# draft
shortcuts_tip = Astuce : appuyez sur { $keys } pour { $action }. F1 liste les touches qui agissent là où vous êtes.

# draft
shortcuts_title = Raccourcis disponibles ici

# draft
sidebar_eject = Éjecter { FORM($place, case: "definite") }

# draft
sidebar_fold = Replier

# draft
sidebar_folders_fold_all = Tout replier

# draft
sidebar_folders_follow = Déplier jusqu’au dossier affiché

# draft
sidebar_folders_in_section = Dans sa propre section

# draft
sidebar_folders_not_shown = Désactivée

# draft
sidebar_folders_under_places = Sous chaque emplacement

# draft
sidebar_folders_way = Arborescence

# draft
sidebar_hid = { GENDER($place) ->
        [masculine] { $place } masqué dans la barre latérale
        [feminine] { $place } masquée dans la barre latérale
       *[other] Emplacement { $place } masqué dans la barre latérale
    }

# draft
sidebar_hid_undo = Annuler

# draft
sidebar_kept_by_owner = L’emplacement { $place } est gardé dans la barre latérale par son propriétaire : c’est son propre menu qui l’arrange

# draft
sidebar_move_down = Descendre

# draft
sidebar_move_up = Monter

# draft
sidebar_name = Barre latérale

# draft
sidebar_place_gone = Cet emplacement n’est plus dans la barre latérale

# draft
sidebar_rename_accept = Renommer

# draft
sidebar_rename_placeholder = Nom (vide : { $own })

# draft
sidebar_rename_title = Renommer { FORM($place, case: "definite") } dans la barre latérale

# draft
sidebar_reset_section = Réinitialiser { $section }

# draft
sidebar_reset_sections = Réinitialiser les sections

# draft
sidebar_root_home = Dossier personnel
    .gender = masculine
    .definite = le Dossier personnel
    .de = du Dossier personnel

# draft
sidebar_show_folders = Arborescence

# draft
sidebar_space = { $free } libres sur { $total }

# draft
sidebar_tag_tip = { $tag } · Maj+clic : seulement ce qui l’a aussi · Alt+clic : dans ce dossier

# draft
sidebar_unfold = Déplier

# draft
sizes_code = Texte du code

# draft
sizes_files = Texte des fichiers

# draft
sizes_interface = Taille du texte

# draft
sizes_reading = Texte de lecture

# draft
sizes_step = { $step } %

# draft
status_and = { $said }, { $fact }

# draft
status_as_of = index mis à jour : { $when }

# draft
status_as_of_index = selon { $index }

# draft
status_as_of_index_tip = Résultats tirés de { $index }, dont on ne peut pas savoir quand il a été mis à jour pour la dernière fois : ce qui a été créé, renommé ou supprimé depuis n’apparaît pas dans cette réponse.

# draft
status_as_of_tip = Résultats tirés de { $index } (dernière mise à jour : { $when }) : ce qui a été créé, renommé ou supprimé depuis n’apparaît pas dans cette réponse.

# draft
status_checked = index vérifié : { $when }

# draft
status_checked_tip = Résultats tirés de { $index }, dont le contenu a été comparé à celui des dossiers (vérification : { $when }).

# draft
status_copied = { $count ->
        [one] { $count } élément copié
       *[other] { $count } éléments copiés
    }

# draft
status_cut = { $count ->
        [one] { $count } élément coupé
       *[other] { $count } éléments coupés
    }

# draft
status_excluded = { $count ->
        [one] { $count } exclu
       *[other] { $count } exclus
    }

# draft
status_excluded_tip = Les fichiers et dossiers que vos exclusions laissent de côté (Paramètres › Exclusions) n’ont pas été parcourus : excluded:yes les recherche aussi

# draft
status_folded = { $count ->
        [one] { $count } replié
       *[other] { $count } repliés
    }

# draft
status_folded_tip = Fichiers des groupes repliés : le chevron d’un titre, ou la flèche droite sur celui-ci, rouvre son groupe

# draft
status_items = { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
status_items_weigh = { $items } · { $size }

# draft
status_left_out_of_index = exclu de { $index }

# draft
status_left_out_of_index_tip = Résultats tirés de { $index }, qui laisse ce dossier de côté : ce qu’il n’a pas lu n’apparaît pas dans cette réponse.

# draft
status_live = index à jour

# draft
status_live_tip = Résultats tirés de { $index }, qui suit chaque modification : cette réponse montre les fichiers tels qu’ils sont maintenant.

# draft
status_loading = Chargement…

# draft
status_loading_items = Chargement… { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
status_looking = { $items } · Recherche dans les dossiers…

# draft
status_more_may_match = d’autres peuvent correspondre

# draft
status_more_may_match_gone_tip = { $count ->
        [one] Seul { $count } fichier, le plus proche par le sens, a été examiné avant que { $index } cesse de répondre, et des fichiers au-delà peuvent aussi correspondre au reste de la recherche.
       *[other] Seuls les { $count } fichiers les plus proches par le sens ont été examinés avant que { $index } cesse de répondre, et des fichiers au-delà peuvent aussi correspondre au reste de la recherche.
    }

# draft
status_more_may_match_tip = { $count ->
        [one] Seul { $count } fichier, le plus proche par le sens, a été examiné, et des fichiers au-delà peuvent aussi correspondre au reste de la recherche : cherchez dans un dossier plus petit, ou décrivez ce que vous cherchez avec d’autres mots, pour les trouver.
       *[other] Seuls les { $count } fichiers les plus proches par le sens ont été examinés, et des fichiers au-delà peuvent aussi correspondre au reste de la recherche : cherchez dans un dossier plus petit, ou décrivez ce que vous cherchez avec d’autres mots, pour les trouver.
    }

# draft
status_no_index = sans index

# draft
status_not_covered = lu en partie par { $index }

# draft
status_not_covered_tip = Résultats tirés de { $index }, qui n’a pas lu tout ce dossier : ce qu’il n’a pas lu n’apparaît pas dans cette réponse.

# draft
status_not_read_yet = pas encore lu par { $index }

# draft
status_not_read_yet_tip = Résultats tirés de { $index }, qui n’a pas encore lu ce dossier : ce qu’il n’a pas lu n’apparaît pas dans cette réponse.

# draft
status_nothing_to_paste = Rien à coller

# draft
status_open_setting = Ouvrir le paramètre

# draft
status_pending_keys_tip = Collez-les avec { $keys }. Cliquez pour les oublier.

# draft
status_pending_tip = Cliquez pour les oublier.

# draft
status_proposals = { $plans ->
        [one] { $plans } proposition à examiner
       *[other] { $plans } propositions à examiner
    }

# draft
status_proposals_questions = { $plans ->
        [one] { $plans } proposition
       *[other] { $plans } propositions
    } à examiner · { $questions ->
        [one] { $questions } question
       *[other] { $questions } questions
    }

# draft
status_questions = { $questions ->
        [one] { $questions } question
       *[other] { $questions } questions
    }

# draft
status_reading = { $items } · Lecture…

# draft
status_reading_files = { $items } · Lecture de { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }…

# draft
status_reading_order = { $items } · Lecture… { $read } sur { $asked }

# draft
status_results = { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }

# draft
status_searching = Recherche… { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }

# draft
status_selected = { $count ->
        [one] { $count } sélectionné
       *[other] { $count } sélectionnés
    }

# draft
status_selected_weigh = { $count ->
        [one] { $count } sélectionné
       *[other] { $count } sélectionnés
    } · { $size }

# draft
status_shown_of = { $count } sur { $total ->
        [one] { $total } élément
       *[other] { $total } éléments
    }

# draft
status_sweep_deselecting = Désélection au passage du curseur

# draft
status_sweep_deselecting_keys = Désélection au passage du curseur · { $keys } pour arrêter

# draft
status_sweep_selecting = Sélection au passage du curseur

# draft
status_sweep_selecting_keys = Sélection au passage du curseur · { $keys } pour arrêter

# draft
status_tally = { $what } : { $count }

# draft
status_unread = { $count ->
        [one] { $count } fichier non lu
       *[other] { $count } fichiers non lus
    }

# draft
status_unread_tip = Les fichiers de cet emplacement que l’index des contenus n’a pas pu lire, plus gros que sa taille maximale (Paramètres › Index) ou dont la lecture a échoué : cette recherche n’a pas regardé dedans. Une fois l’index plein, les fichiers pour lesquels il n’a plus de place ne sont pas lus non plus.

# draft
style_own = Polices de Skwir

# draft
suggestions_place_filtered = { $location } · { $filter }

# draft
suggestions_switch_tab = Aller à l’onglet

# draft
tabs_close = Fermer l’onglet

# draft
tabs_new = Nouvel onglet

# draft
tabs_split = { $first } et { $second }

# draft
tabs_split_many = { $places }

# draft
tabs_strip = Onglets

# draft
tag_editor_add = Ajouter { $tag }

# draft
tag_editor_add_named = Ajouter { $tags }

# draft
tag_editor_add_several = Ajouter { $tags }

# draft
tag_editor_added = ajoutée

# draft
tag_editor_apply = Appliquer

# draft
tag_editor_apply_tip = Appliquer ({ $keys })

# draft
tag_editor_cancel = Annuler

# draft
tag_editor_color_automatic = Automatique

# draft
tag_editor_enter_applies = Entrée dans le champ vide applique les changements

# draft
tag_editor_list = Étiquettes

# draft
tag_editor_more = +{ $count }

# draft
tag_editor_name = Éditeur d’étiquettes

# draft
tag_editor_no_tags = aucune étiquette

# draft
tag_editor_none_yet = Aucune étiquette pour l’instant : tapez-en une et appuyez sur Entrée

# draft
tag_editor_on_some = sur { $count } des { $items }

# draft
tag_editor_placeholder = Filtrer, ou saisir une nouvelle étiquette

# draft
tag_editor_removed = retirée

# draft
tag_editor_said_tagged = étiqueté { $tags }

# draft
tag_editor_said_tagged_rated = étiqueté { $tags } ; { $stars }

# draft
tag_editor_stars = { $halves ->
        [1] ½ étoile
        [3] 1½ étoile
        [5] 2½ étoiles
        [7] 3½ étoiles
        [9] 4½ étoiles
        [one] { $stars } étoile
       *[other] { $stars ->
            [one] { $stars } étoile
           *[other] { $stars } étoiles
        }
    }

# draft
tag_editor_tags_off = les étiquettes sont désactivées : activez le module Étiquettes dans les Paramètres

# draft
tag_editor_title = { $count ->
        [1] Étiquettes de { $name }
        [one] Étiquettes de { $count } élément
       *[other] Étiquettes de { $count } éléments
    }

# draft
tag_editor_unreadable = étiquettes illisibles

# draft
tags_strip_more_named = { $tags }

# draft
terminal_did_not_start = Le terminal n’a pas démarré : { $error }

# draft
terminal_name = Terminal

# draft
terminal_no_link = Aucun lien sur l’écran du terminal

# draft
terminal_no_such_label = Aucun lien ne porte ce repère

# draft
terminal_nothing_selected = Rien n’est sélectionné

# draft
terminal_open_first = Ouvrez d’abord le terminal

# draft
terminal_open_first_keys = Ouvrez d’abord le terminal ({ $keys })

# draft
terminal_open_plugins = Ouvrir les modules

# draft
terminal_plugin_off = Le terminal est un module, et il est désactivé

# draft
text_copied_first = Seuls les { $size } du début ont été copiés

# draft
text_no_line = Le fichier n’a pas de ligne { $line }

# draft
text_no_match = Aucune occurrence dans le fichier

# draft
text_no_match_yet = Aucune occurrence dans ce qui a été parcouru jusqu’ici

# draft
timeline_bucket = { $bucket ->
        [day] jour
        [week] semaine
        [month] mois
       *[year] année
    }

# draft
timeline_bucket_tip = Une barre par { $bucket ->
        [day] jour
        [week] semaine
        [month] mois
       *[year] année
    }

# draft
timeline_bucket_tip_windowed = Une barre par { $bucket ->
        [day] jour
        [week] semaine
        [month] mois
       *[year] année
    } : les barres, trop nombreuses pour le bandeau, sont affichées par parties que la molette et les flèches font défiler

# draft
timeline_by_files = fichiers

# draft
timeline_by_files_tip = Hauteur des barres selon leur nombre de fichiers

# draft
timeline_by_size = taille

# draft
timeline_by_size_tip = Hauteur des barres selon la taille de leurs fichiers

# draft
timeline_counting = décompte…

# draft
timeline_date_accessed = consultation

# draft
timeline_date_created = création

# draft
timeline_date_modified = modification

# draft
timeline_date_taken = prise de vue

# draft
timeline_date_tip = La date que comptent les barres

# draft
timeline_dated = { $count ->
        [one] { $count } daté
       *[other] { $count } datés
    }

# draft
timeline_days = { $first } → { $last }

# draft
timeline_earlier_files = { $count ->
        [one] { $count } fichier plus ancien
       *[other] { $count } fichiers plus anciens
    }

# draft
timeline_far_outside = { $count ->
        [one] { $count } hors plage
       *[other] { $count } hors plage
    }

# draft
timeline_holds = { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }, { $size }

# draft
timeline_holds_selected = { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }, { $size }, dont { $selected ->
        [one] { $selected } sélectionné
       *[other] { $selected } sélectionnés
    }

# draft
timeline_how = cliquez ou glissez sur les barres pour lister leurs fichiers

# draft
timeline_later_files = { $count ->
        [one] { $count } fichier plus récent
       *[other] { $count } fichiers plus récents
    }

# draft
timeline_no_data = aucune donnée

# draft
timeline_pan_earlier = { $bucket ->
        [day] Jours précédents
        [week] Semaines précédentes
        [month] Mois précédents
       *[year] Années précédentes
    }

# draft
timeline_pan_later = { $bucket ->
        [day] Jours suivants
        [week] Semaines suivantes
        [month] Mois suivants
       *[year] Années suivantes
    }

# draft
timeline_said = { $date }, par { $bucket ->
        [day] jour
        [week] semaine
        [month] mois
       *[year] année
    }, { $info }. Les flèches gauche et droite passent d’une barre à l’autre, Maj étend la sélection, Entrée liste les fichiers

# draft
timeline_selected = { $count ->
        [one] { $count } sélectionné
       *[other] { $count } sélectionnés
    }

# draft
timeline_short_count = { $power ->
        [3] { $n } k
        [6] { $n } M
        [9] { $n } Md
        [12] { $n } Bn
       *[other] { $n } × 10^{ $power }
    }

# draft
timeline_subtree = sous-dossiers

# draft
timeline_subtree_tip = Compter aussi les fichiers des sous-dossiers

# draft
timeline_title = Chronologie

# draft
timeline_undated = { $count } sans date

# draft
timeline_week_of = Semaine du { $date }

# draft
timeline_when_created = Date de création

# draft
timeline_when_modified = Date de modification

# draft
timeline_when_opened = Dernière consultation

# draft
timeline_when_taken = Date de prise de vue (photos et vidéos)

# draft
title_bar_automatic = Automatique

# draft
title_bar_close = Fermer la fenêtre

# draft
title_bar_compact = Compacte

# draft
title_bar_maximize = Maximiser la fenêtre

# draft
title_bar_minimize = Minimiser la fenêtre

# draft
title_bar_refused = Ici, le bureau garde son propre cadre autour des fenêtres, quoi que Skwir demande : Compacte et Dans la ligne du haut dessinent la barre de Skwir à l’intérieur, ses coins, son ombre et ses bords restant ceux du bureau. Pour que le bureau dessine aussi une barre de titre, choisissez Automatique.

# draft
title_bar_restore = Restaurer la fenêtre

# draft
title_bar_system = Système

# draft
title_bar_top_row = Dans la ligne du haut

# draft
title_bar_unsupported = Le gestionnaire de fenêtres garde sa propre barre de titre : aucun compositeur n’est actif, ou il ne peut pas laisser le cadre à Skwir

# draft
title_bar_window_title = { $place } — skwir

# draft
toast_already_as_asked = { $name } était déjà comme demandé

# draft
toast_already_done = { $title } : déjà fait

# draft
toast_already_gone = { $count ->
        [1] { $name } avait déjà disparu
        [one] { $count } élément avait déjà disparu
       *[other] { $count } éléments avaient déjà disparu
    }

# draft
toast_already_in = { $count ->
        [1] { $name } était déjà dans { $folder }
        [one] { $count } élément était déjà dans { $folder }
       *[other] { $count } éléments étaient déjà dans { $folder }
    }

# draft
toast_already_named = { $count ->
        [1] { $name } s’appelait déjà { $to }
        [one] { $count } élément avait déjà son nom
       *[other] { $count } éléments avaient déjà leur nom
    }

# draft
toast_already_restored = { $count ->
        [1] { $name } était déjà restauré
        [one] { $count } élément était déjà restauré
       *[other] { $count } éléments étaient déjà restaurés
    }

# draft
toast_already_swapped = { $first } et { $second } étaient déjà échangés

# draft
toast_already_there = { $name } était déjà là

# draft
toast_already_undone = Déjà annulé : { $title }

# draft
toast_also_as_asked = { $name } était déjà comme demandé

# draft
toast_also_done = { $count ->
        [one] { $count } était déjà fait
       *[other] { $count } étaient déjà faits
    }

# draft
toast_also_gone = { $count ->
        [1] { $name } avait déjà disparu
        [one] { $count } avait déjà disparu
       *[other] { $count } avaient déjà disparu
    }

# draft
toast_also_link_there = { $count ->
        [1] un lien vers { $name } y était déjà
        [one] { $count } y était déjà
       *[other] { $count } y étaient déjà
    }

# draft
toast_also_made_there = { $name } était déjà là

# draft
toast_also_named = { $count ->
        [1] { $name } s’appelait déjà { $to }
        [one] { $count } avait déjà son nom
       *[other] { $count } avaient déjà leur nom
    }

# draft
toast_also_restored = { $count ->
        [1] { $name } était déjà restauré
        [one] { $count } était déjà restauré
       *[other] { $count } étaient déjà restaurés
    }

# draft
toast_also_swapped = { $first } et { $second } étaient déjà échangés

# draft
toast_also_there = { $count ->
        [1] { $name } y était déjà
        [one] { $count } y était déjà
       *[other] { $count } y étaient déjà
    }

# draft
toast_also_undone = une partie avait déjà été annulée

# draft
toast_bar_bytes = { $done } sur { $whole }

# draft
toast_bar_items = { $finished ->
        [one] { $finished } élément sur { $count }
       *[other] { $finished } éléments sur { $count }
    }

# draft
toast_bar_items_bytes = { $finished ->
        [one] { $finished } élément sur { $count }
       *[other] { $finished } éléments sur { $count }
    } · { $done } sur { $whole }

# draft
toast_bar_items_moved = { $finished ->
        [one] { $finished } élément sur { $count }
       *[other] { $finished } éléments sur { $count }
    } · { $done }

# draft
toast_cancelled_after = Annulé. { $done }

# draft
toast_cancelled_before = { $title } : annulée avant que rien ne soit fait

# draft
toast_close = Fermer

# draft
toast_copied = { $count ->
        [1] { $name } copié dans { $folder }
        [one] { $count } élément copié dans { $folder }
       *[other] { $count } éléments copiés dans { $folder }
    }

# draft
toast_copy_failed = Impossible de copier { $name } dans { $folder } : { $why }

# draft
toast_could_not = Skwir n’a pas pu { $what } : { $why }

# draft
toast_create_failed = Impossible de créer { $name } : { $why }

# draft
toast_create_folder_failed = Impossible de créer le dossier { $name } : { $why }

# draft
toast_created = { $name } créé

# draft
toast_created_folder = Dossier { $name } créé

# draft
toast_delete_failed = Impossible de supprimer { $name } : { $why }

# draft
toast_deleted = { $count ->
        [1] { $name } supprimé définitivement
        [one] { $count } élément supprimé définitivement
       *[other] { $count } éléments supprimés définitivement
    }

# draft
toast_deleted_kept = { $count ->
        [1] { $name } supprimé (conservé dans { $trash })
        [one] { $count } élément supprimé (conservé dans { $trash })
       *[other] { $count } éléments supprimés (conservés dans { $trash })
    }

# draft
toast_done_and_found = { $done } ; { $found }

# draft
toast_done_items = { $title } ({ $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    })

# draft
toast_done_then_said = { $done }. { $said }

# draft
toast_failed = { $title } : { $error }

# draft
toast_folder_already_there = Le dossier { $name } était déjà là

# draft
toast_goes_on = { $said }. L’action reprendra d’elle-même dès que le serveur répondra de nouveau

# draft
toast_joined = { $said }. { $then }

# draft
toast_link_already_in = { $count ->
        [1] Un lien vers { $name } était déjà dans { $folder }
        [one] { $count } lien était déjà dans { $folder }
       *[other] { $count } liens étaient déjà dans { $folder }
    }

# draft
toast_link_failed = Impossible de créer un lien vers { $name } dans { $folder } : { $why }

# draft
toast_linked = { $count ->
        [1] Lien vers { $name } créé dans { $folder }
        [one] { $count } lien créé dans { $folder }
       *[other] { $count } liens créés dans { $folder }
    }

# draft
toast_move_failed = Impossible de déplacer { $name } dans { $folder } : { $why }

# draft
toast_move_not_ended = Impossible de terminer le déplacement de { $name } : { $why }

# draft
toast_moved = { $count ->
        [1] { $name } déplacé dans { $folder }
        [one] { $count } élément déplacé dans { $folder }
       *[other] { $count } éléments déplacés dans { $folder }
    }

# draft
toast_moved_in = { $done } ({ $size } en { $took })

# draft
toast_moved_where_pasted = { $count ->
        [1] { $name } déplacé là où il a été collé
       *[other] { $count } éléments déplacés là où ils ont été collés
    }

# draft
toast_nothing_to_do = { $title } : rien à faire

# draft
toast_pace = { $speed } · { $left }

# draft
toast_pace_then_sent = { $speed } · puis envoyé au serveur

# draft
toast_quit = { $what } { $how }

# draft
toast_quit_about_to_begin = Une modification va commencer.

# draft
toast_quit_how = { $running ->
        [1] { $waiting ->
            [0] Skwir peut terminer l’opération sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elle a terminé reste, ce qu’elle était en train de faire est annulé.
            [one] Skwir peut terminer l’opération, et celle qui attend après elle, sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elle a terminé reste, ce qu’elle était en train de faire est annulé.
           *[other] Skwir peut terminer l’opération, et les { $waiting } opérations qui attendent après elle, sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elle a terminé reste, ce qu’elle était en train de faire est annulé.
        }
        [one] { $waiting ->
            [0] Skwir peut terminer l’opération sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elle a terminé reste, ce qu’elle était en train de faire est annulé.
            [one] Skwir peut terminer l’opération, et celle qui attend après elle, sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elle a terminé reste, ce qu’elle était en train de faire est annulé.
           *[other] Skwir peut terminer l’opération, et les { $waiting } opérations qui attendent après elle, sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elle a terminé reste, ce qu’elle était en train de faire est annulé.
        }
       *[other] { $waiting ->
            [0] Skwir peut terminer ces opérations sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elles ont terminé reste, ce qu’elles étaient en train de faire est annulé.
            [one] Skwir peut terminer ces opérations, et celle qui attend après elles, sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elles ont terminé reste, ce qu’elles étaient en train de faire est annulé.
           *[other] Skwir peut terminer ces opérations, et les { $waiting } qui attendent après elles, sans sa fenêtre, puis quitter. Ou tout arrêter maintenant : ce qu’elles ont terminé reste, ce qu’elles étaient en train de faire est annulé.
        }
    }

# draft
toast_quit_paused = { $title } : en pause.

# draft
toast_quit_paused_beside = { $title } : en pause, et { $count ->
        [one] { $count } autre opération en cours.
       *[other] { $count } autres opérations en cours.
    }

# draft
toast_quit_running = { $title } : toujours en cours.

# draft
toast_quit_running_beside = { $title } : toujours en cours, ainsi que { $count ->
        [one] { $count } autre opération.
       *[other] { $count } autres opérations.
    }

# draft
toast_redo = Rétablir

# draft
toast_rename_failed = Impossible de renommer { $name } en { $to } : { $why }

# draft
toast_renamed = { $count ->
        [1] { $name } renommé en { $to }
        [one] { $count } élément renommé
       *[other] { $count } éléments renommés
    }

# draft
toast_restore_failed = Impossible de restaurer { $name } : { $why }

# draft
toast_restored = { $count ->
        [1] { $name } restauré
        [one] { $count } élément restauré
       *[other] { $count } éléments restaurés
    }

# draft
toast_retry = Réessayer

# draft
toast_said_then = { $said }. { $then }

# draft
toast_sending = { $count ->
        [0] envoi au serveur
        [one] envoi de { $count } fichier au serveur
       *[other] envoi de { $count } fichiers au serveur
    }

# draft
toast_sending_opening = { $count ->
        [0] Envoi au serveur
        [one] Envoi de { $count } fichier au serveur
       *[other] Envoi de { $count } fichiers au serveur
    }

# draft
toast_show = Afficher

# draft
toast_starts = Démarre

# draft
toast_starts_after = démarre

# draft
toast_then_sent = puis envoyé au serveur

# draft
toast_then_stopped = { $done }, puis arrêt : { $error }

# draft
toast_trash_failed = Impossible de mettre { $name } à la corbeille : { $why }

# draft
toast_trashed = { $count ->
        [1] { $name } mis à la corbeille
        [one] { $count } élément mis à la corbeille
       *[other] { $count } éléments mis à la corbeille
    }

# draft
toast_undid = Annulé : { $title }

# draft
toast_undo = Annuler

# draft
toast_waits_for = Attend : { $action }

# draft
toast_waits_for_after = attend : { $action }

# draft
toast_waits_for_disk = Attend le disque

# draft
toast_waits_for_disk_after = attend le disque

# draft
toast_waits_for_everything = Attend ce qui a été demandé avant elle

# draft
toast_waits_for_everything_after = attend ce qui a été demandé avant elle

# draft
toast_waits_for_room = Attend la fin de l’une des { $count } actions en cours

# draft
toast_waits_for_room_after = attend la fin de l’une des { $count } actions en cours

# draft
toast_waits_for_server = Attend le serveur

# draft
toast_waits_for_server_after = attend le serveur

# draft
toolbar_title_keys = { $title } · { $keys }

# draft
toolbar_title_value = { $title } : { $value }

# draft
typenames_block_device = Périphérique bloc

# draft
typenames_broken_link = Lien cassé

# draft
typenames_char_device = Périphérique caractère

# draft
typenames_folder = Dossier

# draft
typenames_kind_archive = Archive

# draft
typenames_kind_audio = Audio

# draft
typenames_kind_document = Document

# draft
typenames_kind_folder = Dossier

# draft
typenames_kind_font = Police

# draft
typenames_kind_image = Image

# draft
typenames_kind_other = Autre

# draft
typenames_kind_presentation = Présentation

# draft
typenames_kind_program = Programme

# draft
typenames_kind_spreadsheet = Classeur

# draft
typenames_kind_text = Texte

# draft
typenames_kind_video = Vidéo

# draft
typenames_pipe = Tube nommé

# draft
typenames_socket = Socket

# draft
ui_menu_bar_edit = Édition

# draft
ui_menu_bar_file = Fichier

# draft
ui_menu_bar_go = Aller

# draft
ui_menu_bar_help = Aide

# draft
ui_menu_bar_services = Services

# draft
ui_menu_bar_view = Présentation

# draft
ui_menu_bar_window = Fenêtre

# draft
usage_age_day = un jour

# draft
usage_age_longer = au-delà

# draft
usage_age_month = un mois

# draft
usage_age_week = une semaine

# draft
usage_age_year = un an

# draft
usage_at_least = ≥ { $said }

# draft
usage_calculating = Calcul des tailles…

# draft
usage_changed = modifié : { $when }

# draft
usage_changed_within = Modifié il y a moins de

# draft
usage_clean_up_none = Rien à nettoyer ici

# draft
usage_clean_up_tip = Trouver sous le bloc sélectionné, ou le dossier mesuré, ce qui peut aller à la corbeille : vous l’examinez avant que rien ne bouge

# draft
usage_counted_so_far = déjà compté : { $said }

# draft
usage_counting = calcul…

# draft
usage_default_levels = Niveaux par défaut

# draft
usage_default_levels_tip = Niveaux par défaut

# draft
usage_delete_keys = { $keys } supprime définitivement

# draft
usage_detail = { $said }

# draft
usage_detail_cache = { $said } · cache

# draft
usage_detail_trash = { $said } · corbeille

# draft
usage_fewer_levels = Moins de niveaux

# draft
usage_fewer_levels_tip = Moins de niveaux (ou Ctrl et la molette)

# draft
usage_freed = sa suppression libérerait { $size }

# draft
usage_go_there = double-cliquez pour y aller

# draft
usage_hidden_items = { $count ->
        [one] { $count } élément caché
       *[other] { $count } éléments cachés
    }

# draft
usage_how = Cliquez pour sélectionner · double-cliquez pour ouvrir · Ctrl et la molette pour plus ou moins de niveaux

# draft
usage_in_cache = dans un cache, que son programme recrée au besoin

# draft
usage_in_trash = dans la corbeille : la vider libère cet espace

# draft
usage_incomplete = incomplet

# draft
usage_is_cache = un cache, que son programme recrée au besoin

# draft
usage_kind_share = { $kind } { $share }

# draft
usage_legend_kind = { $kind } { $size }

# draft
usage_levels = { $count ->
        [one] { $count } niveau
       *[other] { $count } niveaux
    }

# draft
usage_mode_age = Âge

# draft
usage_mode_age_tip = Blocs colorés selon leur dernière modification

# draft
usage_mode_files = Fichiers

# draft
usage_mode_files_tip = Taille des blocs selon le nombre de fichiers qu’ils contiennent

# draft
usage_mode_size = Taille

# draft
usage_mode_size_tip = Taille des blocs selon l’espace qu’ils occupent

# draft
usage_mode_types = Types

# draft
usage_mode_types_tip = Blocs colorés selon le genre des fichiers qui les remplissent

# draft
usage_more_levels = Plus de niveaux

# draft
usage_more_levels_tip = Plus de niveaux (ou Ctrl et la molette)

# draft
usage_one_of_names = { $count ->
       *[other] un des { $count } noms de son fichier
    }

# draft
usage_other_files = Autres fichiers

# draft
usage_other_items = { $count ->
        [one] { $count } autre élément
       *[other] { $count } autres éléments
    }

# draft
usage_recalculate = Recalculer les tailles

# draft
usage_reclaimable = dont { $size } dans des caches et la corbeille

# draft
usage_scanning = Analyse…

# draft
usage_scanning_read = Analyse… { $count ->
        [one] { $count } dossier lu
       *[other] { $count } dossiers lus
    }

# draft
usage_see_all = double-cliquez pour voir tous les éléments dans la vue Liste

# draft
usage_share = { $percent } %

# draft
usage_share_below = < { $percent } %

# draft
usage_share_of = { $share } de { $folder }

# draft
usage_share_of_files = { $share } des fichiers de { $folder }

# draft
usage_show_hidden = double-cliquez pour afficher les fichiers cachés

# draft
usage_sizes = { $size } · { $alloc } sur le disque

# draft
usage_smaller_items = { $count ->
        [one] { $count } élément plus petit
       *[other] { $count } éléments plus petits
    }

# draft
usage_striped = Les blocs rayés sont encore en cours de calcul · les proportions changeront à mesure que les tailles arrivent

# draft
usage_summary_counted = Déjà compté : { $size }

# draft
usage_summary_reclaimable = { $size } dans des caches et la corbeille

# draft
usage_trash_frees_nothing = Mettre à la corbeille ne libère aucun espace tant qu’elle n’est pas vidée

# draft
usage_trash_keys_frees_nothing = { $keys } met à la corbeille, ce qui ne libère aucun espace tant qu’elle n’est pas vidée

# draft
usage_unavailable = La vue Occupation n’est disponible que pour les dossiers du système de fichiers

# draft
usage_updating = mise à jour…

# draft
usage_within = { $what } dans { $trail }

# draft
viewer_reveal_failed = Skwir n’a pas démarré : { $error }

# draft
viewer_size_setting = La taille de la dernière fenêtre affichant un fichier (skwir view)

# draft
views_arriving_copying = copie

# draft
views_arriving_from = Depuis { $folder }

# draft
views_arriving_paused = en pause

# draft
views_arriving_said_at = en chemin, { $percent }

# draft
views_arriving_said_copying = en chemin, copie en cours

# draft
views_arriving_said_paused = en chemin, en pause à { $percent }

# draft
views_arriving_said_starting = en chemin, démarrage

# draft
views_arriving_said_waiting = en chemin, en attente

# draft
views_arriving_starting = démarrage

# draft
views_arriving_tip_copying = copié avec les autres

# draft
views_arriving_tip_landed = en place

# draft
views_arriving_tip_paused = en pause

# draft
views_arriving_tip_starting = en préparation

# draft
views_arriving_tip_waits = attend son tour

# draft
views_arriving_waiting = en attente

# draft
views_board = Tableau

# draft
views_board_more_groups = { $count ->
        [one] { $count } autre groupe
       *[other] { $count } autres groupes
    }

# draft
views_columns = Colonnes

# draft
views_entry_cut = coupé

# draft
views_entry_described = { $group } ; { $said }

# draft
views_entry_hidden = caché

# draft
views_entry_marks = { $marks }

# draft
views_entry_only_leads = mène à ce que garde le filtre

# draft
views_entry_read = lu jusqu’à la page { $page } sur { $pages }

# draft
views_entry_untaken = ne peut pas être choisi ici

# draft
views_entry_vcs_changed = modifié

# draft
views_entry_vcs_conflict = en conflit

# draft
views_entry_vcs_holds_changes = contient des modifications

# draft
views_entry_vcs_holds_conflict = contient un conflit

# draft
views_entry_vcs_holds_new = contient de nouveaux fichiers

# draft
views_entry_vcs_holds_staged = contient des modifications indexées

# draft
views_entry_vcs_new = nouveau

# draft
views_entry_vcs_staged = indexé

# draft
views_entry_writing = en cours d’écriture

# draft
views_grid = Grille

# draft
views_group_arriving = en chemin

# draft
views_group_said = { $group }, { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }

# draft
views_group_said_arriving = { $group }, en chemin

# draft
views_group_unknown = Inconnu

# draft
views_list = Liste

# draft
views_tree = Arborescence

# draft
views_writing = en écriture

# draft
window_tag_chooser = Sélecteur de fichiers

# draft
window_tag_main = Fenêtre principale

# draft
window_tag_viewer = Visionneuse de fichiers

# draft
work_told_asks = Skwir attend une réponse

# draft
work_told_asks_body = Une opération attend votre réponse : ouvrez Skwir pour la donner.

# draft
work_told_finished = { $count ->
        [1] Terminé
        [one] { $count } opération terminée
       *[other] { $count } opérations terminées
    }

# draft
work_told_finished_stopped = { $finished ->
        [one] { $finished } opération terminée
       *[other] { $finished } opérations terminées
    }, { $stopped ->
        [one] { $stopped } arrêtée
       *[other] { $stopped } arrêtées
    }

# draft
work_told_stopped = { $count ->
        [1] Arrêté
        [one] { $count } opération arrêtée
       *[other] { $count } opérations arrêtées
    }

# draft
work_told_waits_for_server = En attente du serveur

# draft
work_why_actions = { $count ->
        [one] { $count } opération en cours
       *[other] { $count } opérations en cours
    }

# draft
work_why_under_way = Opérations en cours

# draft
inspector_picture_copy = Copier l’image

# draft
inspector_picture_copy_source = Copier la source

# draft
inspector_picture_open = Ouvrir seul

# draft
inspector_picture_save_png = Enregistrer en PNG

# draft
inspector_picture_save_svg = Enregistrer en SVG

# draft
inspector_picture_show_diagram = Afficher le diagramme

# draft
inspector_picture_show_source = Afficher la source

# draft
inspector_the_source = la source du diagramme

# draft
preview_copied_diagram = Diagramme copié en image

# draft
preview_diagram_name = Diagramme { $number }

# draft
preview_save_diagram = Enregistrer le diagramme

# draft
preview_diagram_said = Diagramme

# draft
inspector_no_menu = Rien de visible n’a de menu

# draft
inspector_choose_commit = Choisissez un commit pour ouvrir son menu

# draft
inspector_no_menu_label = Rien ne porte cette étiquette

# draft
commands_key_inspect_menus = Ouvrir un menu de ce qui est affiché

# draft
palette_inspect_menus = Aperçu : ouvrir un menu…

# draft
commands_forget_remembered = Oublier un mot de passe mémorisé

# draft
commands_forget_remembered_description = Le bouton Oublier de la liste des mots de passe mémorisés, cliqué deux fois : retirer du trousseau le mot de passe de l’enregistrement `id`. Réservé à l’utilisateur.

# draft
commands_remembered = Mots de passe mémorisés

# draft
commands_remembered_description = Les mots de passe que Skwir garde dans le trousseau parce que l’utilisateur lui a demandé de les mémoriser, sous les noms que le trousseau leur donne, groupés par ce qu’ils ouvrent ; jamais un mot de passe. Un agent en apprend les identifiants et les groupes, pas les noms

# draft
commands_unlock_keyring = Déverrouiller le trousseau

# draft
commands_unlock_keyring_description = Déverrouiller le trousseau du bureau dans sa propre fenêtre, pour lister les mots de passe que Skwir y garde. Réservé à l’utilisateur.

# draft
records_forget = Oublier

# draft
records_forget_confirm = Cliquez encore pour oublier

# draft
remembered_column_detail = Remarque

# draft
remembered_column_name = Nom

# draft
remembered_description = Les mots de passe que Skwir garde dans votre trousseau parce que vous lui avez demandé de les mémoriser : ceux de disques et d’images disque chiffrés, de coffres-forts et de serveurs.

# draft
remembered_description_more = Oublier en retire un du trousseau, et Skwir ne peut pas le rendre : il vous sera demandé la prochaine fois qu’il servira. Quiconque peut ouvrir votre trousseau peut lire ce qu’il garde.

# draft
remembered_keyring = Trousseau

# draft
remembered_locked = Votre trousseau est verrouillé : déverrouillez-le pour voir les mots de passe que Skwir y garde.

# draft
remembered_not_forgotten = Le mot de passe n’a pas été oublié : { $error }

# draft
remembered_not_in_keyring = N’est plus dans votre trousseau

# draft
remembered_not_unlocked = Le trousseau n’a pas été déverrouillé : { $error }

# draft
remembered_note = Les agents peuvent demander d’en oublier un : vous répondez à chaque demande dans la fenêtre. Un mot de passe qu’un autre programme garde (un que Nautilus a mémorisé) n’est pas listé, et Skwir ne l’oublie jamais.

# draft
remembered_reading = Lecture de votre trousseau…

# draft
remembered_title = Mots de passe mémorisés

# draft
remembered_unlock = Déverrouiller le trousseau

# draft
remembered_unnamed = Sans nom

# draft
remembered_unread = Votre trousseau n’a pas répondu : { $error }

# draft
review_forget = Oublier

# draft
review_forget_asks = Rien n’est oublié tant que vous n’avez pas répondu.

# draft
review_forget_cancelled = Annulé : rien n’a été oublié

# draft
review_forget_hint = Entrée l’oublie, Échap annule

# draft
review_forget_stopped_waiting = L’attente a pris fin : rien n’a été oublié

# draft
games_view_all = Tous les jeux

# draft
games_view_all_launchers = Tous

# draft
games_view_history = Dernière partie : { $when } · Temps de jeu : { $time }

# draft
games_view_history_time = Temps de jeu : { $time }

# draft
games_view_history_when = Dernière partie : { $when }

# draft
games_view_launcher_tip = Choisir les jeux à afficher

# draft
games_view_not_played = Pas encore joué

# draft
games_view_play = Jouer

# draft
games_view_play_name = Jouer à { $name }

# draft
games_view_recent = Joués récemment

# draft
games_view_said = { $launcher }. { $history }

# draft
games_view_size = { $size }

# draft
games_view_sort = Trier les jeux

# draft
games_view_when = { $when }

# draft
properties_last_played = Dernière partie

# draft
properties_launcher = Lanceur

# draft
properties_play_time = Temps de jeu

# draft
review_apply_for_good_hint = Entrée applique, et Annuler ne défait pas tout ; Échap écarte

# draft
review_step_said_more = { $step }. { $more }
