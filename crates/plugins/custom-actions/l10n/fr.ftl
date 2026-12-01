# French catalog of skwir-plugin-custom-actions, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
custom_actions_add = Ajouter une action

# draft
custom_actions_add_command = Ajouter une action personnalisée pour la sélection

# draft
custom_actions_add_command_description = Ouvrir dans les Paramètres le formulaire d’une nouvelle action personnalisée, ce pour quoi elle s’affiche et ses types remplis d’après `entries`, sinon d’après la sélection du panneau

# draft
custom_actions_add_menu = Ajouter une action personnalisée…

# draft
custom_actions_applies_both = Fichiers et dossiers

# draft
custom_actions_applies_files = Fichiers

# draft
custom_actions_applies_folders = Dossiers

# draft
custom_actions_applies_here = Le dossier affiché

# draft
custom_actions_copied = la sortie de { $action }

# draft
custom_actions_count_any = N’importe quel nombre

# draft
custom_actions_count_one = Un seul

# draft
custom_actions_count_several = Plusieurs

# draft
custom_actions_describe = Dire ce qu’exécute la commande d’une action personnalisée

# draft
custom_actions_describe_description = Ce qu’exécute la ligne de commande `text` d’une action dont les autres champs contiennent `values` (`applies`, `runs`), sous la forme `says`, ou pourquoi elle ne peut pas s’exécuter : ce que dit son formulaire sous le champ pendant la saisie

# draft
custom_actions_ended = le programme s’est terminé avec le code de sortie { $status }

# draft
custom_actions_ended_saying = le programme s’est terminé avec le code de sortie { $status } : { $errors }

# draft
custom_actions_ends_close = Fermer le terminal

# draft
custom_actions_ends_keep = Le garder ouvert

# draft
custom_actions_failed = Échec de { $action } : { $error }

# draft
custom_actions_field_applies = S’affiche pour

# draft
custom_actions_field_count = Nombre d’éléments

# draft
custom_actions_field_count_description = Affichée quel que soit le nombre d’éléments choisis, pour un seul, ou pour plusieurs à la fois.

# draft
custom_actions_field_enabled = Affichée dans les menus

# draft
custom_actions_field_ends = À la fin

# draft
custom_actions_field_group = Groupe du menu

# draft
custom_actions_field_group_description = La partie du menu où elle se trouve, parmi les éléments nommés.

# draft
custom_actions_field_icon = Icône

# draft
custom_actions_field_label = Nom

# draft
custom_actions_field_label_placeholder = Ouvrir dans mon éditeur

# draft
custom_actions_field_line = Commande

# draft
custom_actions_field_line_description = Le programme et ses arguments : %F lui donne tous les chemins choisis, %f le lance une fois pour chacun.

# draft
custom_actions_field_line_placeholder = editor %F

# draft
custom_actions_field_runs = Exécution

# draft
custom_actions_field_submenu = Sous-menu

# draft
custom_actions_field_submenu_description = L’un des vôtres, où se retrouvent les actions qui le nomment, ou l’un de ceux du menu.

# draft
custom_actions_field_submenu_icon = Icône du sous-menu

# draft
custom_actions_field_submenu_placeholder = Aucun

# draft
custom_actions_field_types = Types

# draft
custom_actions_field_types_description = Genres, types ou extensions, séparés par des virgules ; vide pour tous.

# draft
custom_actions_field_types_placeholder = image, .gpx, application/pdf

# draft
custom_actions_for_files = { $action } s’applique aux fichiers

# draft
custom_actions_for_folders = { $action } s’applique aux dossiers

# draft
custom_actions_for_one = { $action } s’applique à un seul élément à la fois

# draft
custom_actions_for_several = { $action } s’applique à plusieurs éléments à la fois

# draft
custom_actions_for_types = { $action } s’applique à { $types }

# draft
custom_actions_form = Exécuter { $action }

# draft
custom_actions_form_in = Exécuter { $action } dans { $submenu }

# draft
custom_actions_form_in_kept = Exécuter { $action } dans { $submenu } ({ $manager })

# draft
custom_actions_form_in_kept_here = Exécuter { $action } de { $submenu } dans le dossier affiché ({ $manager })

# draft
custom_actions_form_kept = Exécuter { $action } ({ $manager })

# draft
custom_actions_form_kept_here = Exécuter { $action } dans le dossier affiché ({ $manager })

# draft
custom_actions_found_code = sa commande utilise { $code }, propre à { $manager }

# draft
custom_actions_found_code_format = sa commande utilise { $code }, propre au format FileManager-Actions

# draft
custom_actions_found_condition = elle s’affiche selon une condition que Skwir ne connaît pas

# draft
custom_actions_found_count = elle demande un nombre d’éléments que Skwir ne propose pas

# draft
custom_actions_found_description = Les actions que Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt et Caja gardent pour vous, exécutées comme les vôtres.

# draft
custom_actions_found_description_more = Seules les vôtres sont lues, là où chaque gestionnaire de fichiers les garde ; celle qui demande ce que Skwir ne sait pas faire est listée avec la raison.

# draft
custom_actions_found_desktop = elle s’affiche sur d’autres bureaux que le vôtre

# draft
custom_actions_found_expands = sa commande contient { $character } entre guillemets doubles, où un shell l’interprète, contrairement à Skwir

# draft
custom_actions_found_first_only = elle s’affiche pour plusieurs éléments et ne reçoit que le premier d’entre eux

# draft
custom_actions_found_folder = elle s’exécute dans un dossier qui lui est propre, pas dans celui des éléments choisis

# draft
custom_actions_found_follow = Lire ou non les actions d’un autre gestionnaire de fichiers

# draft
custom_actions_found_follow_description = Proposer ou non les actions que garde le gestionnaire de fichiers `manager` (dolphin, nemo, thunar, nautilus, ou file-manager-actions pour PCManFM-Qt et Caja), selon `on`

# draft
custom_actions_found_here = { $action } (dans le dossier affiché)

# draft
custom_actions_found_left_out = Écartée : { $why }

# draft
custom_actions_found_list = Lister les actions des autres gestionnaires de fichiers

# draft
custom_actions_found_list_description = Les actions que Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt et Caja gardent pour vous, telles que les Paramètres les listent : par gestionnaire de fichiers, chacune avec sa case, ou la raison pour laquelle elle est écartée

# draft
custom_actions_found_missing = elle lance { $program }, qui n’est pas installé

# draft
custom_actions_found_names_and_types = elle vise des noms et des types à la fois, là où Skwir demande l’un ou l’autre

# draft
custom_actions_found_not_executable = Dolphin n’exécute l’un de vos menus de service qu’une fois qu’il est marqué comme exécutable

# draft
custom_actions_found_not_files = elle s’applique à d’autres emplacements que les fichiers de cet ordinateur

# draft
custom_actions_found_pattern = elle s’applique à des noms que Skwir ne lit pas comme des types

# draft
custom_actions_found_profiles = elle a plusieurs profils, choisis selon des conditions que Skwir ne lit pas, ou n’en a aucun

# draft
custom_actions_found_setting = Issues d’autres gestionnaires de fichiers

# draft
custom_actions_found_terminal_each = elle ouvre un terminal pour chaque élément choisi, et s’affiche pour plusieurs

# draft
custom_actions_found_tick = Activer ou désactiver une action d’un autre gestionnaire de fichiers

# draft
custom_actions_found_tick_description = Proposer ou non dans les menus de Skwir l’action `id` que garde un autre gestionnaire de fichiers, selon `on`

# draft
custom_actions_found_type = elle s’applique à { $word }, que Skwir ne lit pas comme un type

# draft
custom_actions_group_change = Modification

# draft
custom_actions_group_describe = Description

# draft
custom_actions_group_keep = Copie et conservation

# draft
custom_actions_group_make = Création et recherche

# draft
custom_actions_group_open = Ouverture

# draft
custom_actions_group_tools = Vues et outils

# draft
custom_actions_hidden_data = Les actions des autres gestionnaires de fichiers qui sont désactivées, par identifiant

# draft
custom_actions_line_example_compare = Comparer les fichiers choisis

# draft
custom_actions_line_example_editor = Ouvrir ce qui est choisi dans une seule fenêtre d’éditeur

# draft
custom_actions_line_example_shell = Exécuter un shell : ce qu’il lit entre guillemets, les chemins après sh

# draft
custom_actions_line_examples = Exemples

# draft
custom_actions_line_files = Les fichiers choisis

# draft
custom_actions_line_files_note = Un seul d’entre eux au plus, hors des guillemets. Une commande pour des fichiers les nomme : rien n’est ajouté là où elle ne le fait pas. Sur le fond d’un dossier, %f est le dossier.

# draft
custom_actions_line_many = Tous les chemins choisis, en une seule exécution

# draft
custom_actions_line_many_uris = Tous les fichiers choisis sous forme d’adresses (file://…), en une seule exécution

# draft
custom_actions_line_one = Un chemin : la commande s’exécute une fois pour chacun

# draft
custom_actions_line_one_uri = Une adresse : la commande s’exécute une fois pour chacune

# draft
custom_actions_line_percent = Un signe de pourcentage

# draft
custom_actions_line_quoted = Un seul argument, espaces compris ; à l’intérieur, \ garde ", `, $ et \ tels quels

# draft
custom_actions_line_reference = Commande

# draft
custom_actions_line_shell = Aucun shell ne lit la commande : | > < ; & $ * ? ~ # ( ) et ` sont refusés hors des guillemets. Pour exécuter un shell, écrivez sh -c "…" sh %F.

# draft
custom_actions_line_single = Un seul argument, chaque caractère tel quel

# draft
custom_actions_line_writing = Écriture

# draft
custom_actions_list = Lister les actions personnalisées

# draft
custom_actions_list_description = Les actions personnalisées qui peuvent s’exécuter, dans leur ordre, les vôtres d’abord, puis celles que gardent d’autres gestionnaires de fichiers : pour chacune son `id`, son `label`, sa `line` de commande, ce à quoi elle s’applique (`applies` : files, folders, both, here), son `count` (any, one, several), ses `types`, sa façon de s’exécuter (`runs` : background, operation, terminal, output), ce que fait son terminal une fois qu’elle se termine (`ends` : close, keep), son `group` de menu, son `submenu` (un nom à vous, ou `@` suivi de l’identifiant d’un sous-menu du menu : `@open_with`), son `icon` et celle de son sous-menu (`submenu_icon`), chacune l’une des icônes de Skwir par son nom (`archive`) ou `theme:` suivi d’un nom du thème d’icônes du bureau, et si elle est activée (`enabled`)

# draft
custom_actions_names_no_files = la commande ne nomme aucun fichier : ajoutez %F pour tous, ou %f pour la lancer une fois pour chacun

# draft
custom_actions_needs_id = chaque action doit avoir un identifiant : donnez-lui-en un avec id = "…"

# draft
custom_actions_needs_label = chaque action doit avoir un nom

# draft
custom_actions_no_manager = { $manager } n’est pas un gestionnaire de fichiers dont Skwir lit les actions : dolphin, nemo, thunar, nautilus ou file-manager-actions

# draft
custom_actions_no_such = aucune action personnalisée n’a l’identifiant { $id } : elle a peut-être été supprimée

# draft
custom_actions_not_a_type = { $word } ne nomme aucun type : écrivez un genre (image), un type (image/png, image/*) ou une extension (.png)

# draft
custom_actions_off = L’action { $action } est désactivée

# draft
custom_actions_off_data = Les gestionnaires de fichiers dont les actions ne sont pas lues : dolphin, nemo, thunar, nautilus, file-manager-actions (celles de PCManFM-Qt et de Caja)

# draft
custom_actions_output_too_much = ses exécutions ont écrit en tout plus de { $size }, trop pour le copier

# draft
custom_actions_plugin_description = Vos propres programmes, exécutés sur ce qui est choisi depuis son menu, la palette ou un raccourci

# draft
custom_actions_plugin_title = Actions personnalisées

# draft
custom_actions_run = Exécuter une action personnalisée

# draft
custom_actions_run_description = Exécuter l’action personnalisée `action` (son identifiant, tel que `custom-actions.list` le donne) sur `entries`, sinon sur la sélection du panneau, ou sur le dossier affiché pour une action du fond d’un dossier

# draft
custom_actions_runs_background = En arrière-plan

# draft
custom_actions_runs_failed = { $failed ->
        [one] { $failed } exécution sur { $count } a échoué : { $error }
       *[other] { $failed } exécutions sur { $count } ont échoué : { $error }
    }

# draft
custom_actions_runs_operation = Comme une opération

# draft
custom_actions_runs_output = Copier sa sortie

# draft
custom_actions_runs_terminal = Dans un terminal

# draft
custom_actions_says_all = Exécute { $program } une fois, avec tous les éléments choisis.

# draft
custom_actions_says_alone = Exécute { $program } dans le dossier affiché.

# draft
custom_actions_says_each = Exécute { $program } une fois pour chaque élément choisi.

# draft
custom_actions_says_folder = Exécute { $program }, avec le dossier affiché.

# draft
custom_actions_setting = Vos actions

# draft
custom_actions_setting_description = Des programmes à exécuter sur ce qui est choisi, depuis son menu, la palette ou un raccourci.

# draft
custom_actions_setting_description_more = Une commande est un programme et ses arguments, qu’aucun shell ne lit : %F lui donne tous les chemins choisis, %f le lance une fois pour chacun, %u et %U les donnent sous forme d’adresses, %% est un signe de pourcentage. Pour exécuter un shell, écrivez sh -c "…" sh %F.

# draft
custom_actions_stopped = L’action { $action } a été arrêtée

# draft
custom_actions_terminal_once = dans un terminal, une action reçoit tous ses fichiers d’un coup : utilisez %F ou %U

# draft
custom_actions_twice = deux actions s’appellent { $action } dans un même menu : renommez l’une d’elles

# draft
custom_actions_twice_in_palette = deux actions s’appellent { $action } et aucune n’est dans un de vos sous-menus : la palette les dirait pareil, renommez l’une d’elles

# draft
custom_actions_types_any = N’importe quel type d’image : seule la partie avant /

# draft
custom_actions_types_extension = La dernière extension d’un nom, quel que soit son type

# draft
custom_actions_types_kinds = Genres

# draft
custom_actions_types_known = Types que connaît le bureau

# draft
custom_actions_types_note = Séparés par des virgules, n’importe lequel convient ; chaque fichier choisi doit être de l’un d’eux.

# draft
custom_actions_types_one = Un type, et ceux qu’il englobe (text/plain englobe le code)

# draft
custom_actions_types_reference = Types

# draft
custom_actions_types_types = Types et extensions

# draft
custom_actions_working_many = { $count ->
        [one] { $action } sur { $count } élément
       *[other] { $action } sur { $count } éléments
    }

# draft
custom_actions_working_one = { $action } sur { $name }

# draft
custom_actions_wrong = { $action } : { $error }
