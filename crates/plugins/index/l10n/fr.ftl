# French catalog of skwir-plugin-index, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
index_background = Indexer en arrière-plan

# draft
index_background_always = Toujours, tant que Skwir est ouvert

# draft
index_background_description = Lit les dossiers indexés pendant que vous n’utilisez pas Skwir, pour qu’une recherche par contenu réponde à partir de l’index.

# draft
index_background_description_more = Désactivé, les fichiers ne sont lus que lorsqu’une recherche le demande, ou quand vous demandez de les indexer maintenant.

# draft
index_background_idle = En cas d’inactivité

# draft
index_background_off = Désactivé

# draft
index_build = Indexer maintenant

# draft
index_build_description = Lire maintenant les dossiers indexés, ou celui qui est nommé, quel que soit le paramètre d’indexation en arrière-plan ; en arrière-plan, en s’arrêtant une fois terminé

# draft
index_build_not_indexed = { $folder } ne fait pas partie des dossiers indexés

# draft
index_folder_as_of = { $folder } · mis à jour le { $when } : { $read ->
        [one] { $read } fichier lu
       *[other] { $read } fichiers lus
    }, { $unread } non

# draft
index_folder_checked = { $folder } · vérifié le { $when } : { $read ->
        [one] { $read } fichier lu
       *[other] { $read } fichiers lus
    }, { $unread } non

# draft
index_folder_excluded = { $folder } · non indexé : tenu hors de l’index par une exclusion, ou par un fichier marqueur qu’il contient

# draft
index_folder_full = { $folder } · n’apprend plus, l’index est plein : { $read ->
        [one] { $read } fichier lu
       *[other] { $read } fichiers lus
    }, { $unread } non

# draft
index_folder_gone = { $folder } · introuvable

# draft
index_folder_private = { $folder } · non indexé : il est privé

# draft
index_folder_reading = { $folder } · lecture en cours, { $read ->
        [one] { $read } fichier lu
       *[other] { $read } fichiers lus
    } jusqu’ici

# draft
index_folder_remote = { $folder } · non indexé : sur un serveur, dont les fichiers ne sont lus que sur demande

# draft
index_folder_unread = { $folder } · pas encore lu

# draft
index_folder_waits = { $folder } · en attente : { $why }

# draft
index_folders = Dossiers indexés

# draft
index_folders_add = Ajouter un dossier…

# draft
index_folders_add_command = Indexer un dossier

# draft
index_folders_add_command_description = Ajouter un dossier à ceux qui sont lus pour les recherches par contenu

# draft
index_folders_add_home = Votre dossier personnel lui-même n’est pas indexé : ajoutez les dossiers qu’il contient dont vous cherchez les fichiers par leur contenu

# draft
index_folders_add_not_text = { $folder } ne peut pas être indexé : les paramètres ne peuvent pas garder son nom, qui n’est pas du texte

# draft
index_folders_add_within = { $folder } est déjà indexé, avec { $root }

# draft
index_folders_description_first = Leurs fichiers sont lus une fois, pour les recherches par contenu.

# draft
index_folders_description_more = Ce que les exclusions tiennent hors de l’index est laissé de côté.

# draft
index_folders_list = Dossiers indexés

# draft
index_folders_list_description = Les dossiers indexés, tels que les liste la page Index : l’état de chacun, et ce que fait l’indexation en arrière-plan

# draft
index_folders_name = Dossier

# draft
index_folders_note_off = L’indexation en arrière-plan est désactivée : les fichiers sont lus quand une recherche le demande, ou avec « Indexer maintenant » dans la palette de commandes.

# draft
index_folders_note_on = Lus en arrière-plan pendant que vous n’utilisez pas Skwir. Une recherche par contenu dans ces dossiers répond à partir de l’index.

# draft
index_folders_remove = Arrêter d’indexer un dossier

# draft
index_folders_remove_description = Retirer un dossier de ceux qui sont lus pour les recherches par contenu, et oublier ce qui en a été lu

# draft
index_folders_state = État

# draft
index_forget = Oublier l’index

# draft
index_forget_description = Oublier ce qui a été lu des dossiers indexés, ou de celui qui est nommé : tout est relu au prochain passage

# draft
index_max_mb = Taille maximale des fichiers lus

# draft
index_max_mb_description_first = En mégaoctets.

# draft
index_max_mb_description_more = Un fichier plus gros n’est pas lu pour l’index ; une recherche le lit quand elle cherche.

# draft
index_pause = Suspendre l’indexation

# draft
index_pause_description = Ne plus lire de fichiers pour l’index en arrière-plan jusqu’à la reprise

# draft
index_plugin_description = Les recherches par contenu trouvent des mots dans les PDF et dans tout fichier texte ; le texte lu dans les fichiers, gardé pour les recherches

# draft
index_plugin_title = Index

# draft
index_resume = Reprendre l’indexation

# draft
index_resume_description = Lire de nouveau des fichiers pour l’index en arrière-plan, comme le dit son paramètre

# draft
index_room_mb = Place pour le texte lu

# draft
index_room_mb_description_first = En mégaoctets, dans le cache.

# draft
index_room_mb_description_more = Au-delà, le texte lu le plus ancien est oublié, puis relu si besoin.

# draft
index_roots_data = Les dossiers indexés : { $shape }

# draft
index_status = État de l’index

# draft
index_status_description = Chaque dossier indexé : si son index est vérifié ou de quand il date, les fichiers lus et non lus, les dossiers laissés de côté, et s’il est en cours de lecture

# draft
index_waits_battery = sur batterie

# draft
index_waits_busy = l’ordinateur est occupé

# draft
index_waits_input = vous utilisez la fenêtre

# draft
index_waits_memory = la mémoire manque

# draft
index_waits_no_idle = le bureau n’indique pas quand vous êtes absent

# draft
index_waits_off = l’indexation a été désactivée

# draft
index_waits_user = vous avez suspendu l’indexation

# draft
index_while_closed = Aussi quand Skwir est fermé

# draft
index_while_closed_description = Lit les dossiers indexés quelques minutes après l’ouverture de votre session, puis toutes les heures, pendant que votre session est inactive.

# draft
index_while_closed_description_more = Cela ajoute une entrée au gestionnaire de services de votre système, retirée à la désactivation. Là où le bureau n’indique pas quand vous êtes absent, rien n’est lu.

# draft
index_while_closed_failed = L’indexation quand Skwir est fermé n’a pas pu être activée : { $error }
