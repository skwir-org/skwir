# French catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
notes_sync_add = Ajouter un dossier

# draft
notes_sync_agree = Les annotations de { $folder } sont les mêmes ici et sur vos autres machines

# draft
notes_sync_agree_many = Les annotations de { $count } dossiers sont les mêmes ici et sur vos autres machines

# draft
notes_sync_ask_first = Les annotations de { $folder } sont prêtes pour une première synchronisation avec vos autres machines

# draft
notes_sync_ask_waits = { $count ->
        [one] { $count } fichier de { $folder } a vu ses annotations perdues ou remplacées en dehors de Skwir. L’examiner ?
       *[other] { $count } fichiers de { $folder } ont vu leurs annotations perdues ou remplacées en dehors de Skwir. Les examiner ?
    }

# draft
notes_sync_automatic = Synchroniser automatiquement

# draft
notes_sync_automatic_description = Tant que Skwir est ouvert, les annotations changées sur une machine le sont sur les autres.

# draft
notes_sync_automatic_more = Ce que vous changez est partagé quelques secondes après, et ce qu’une autre machine a changé est appliqué dès que son fichier arrive, sans vérification : l’historique liste chaque synchronisation et peut l’annuler. Deux choses attendent que vous les examiniez : la première synchronisation d’un dossier, et les annotations perdues ou remplacées en dehors de Skwir.

# draft
notes_sync_automatic_synced = { $machines ->
        [0] Activé. Dernière synchronisation à { $time } ; aucune autre machine ne l’a encore fait.
        [one] Activé. Dernière synchronisation à { $time }, avec une autre machine.
       *[other] Activé. Dernière synchronisation à { $time }, avec { $machines } autres machines.
    }

# draft
notes_sync_cancelled = arrêté avant la fin

# draft
notes_sync_carried_did = ce que votre commande a envoyé, laissé tel quel

# draft
notes_sync_carried_will = laisser tel quel ce que votre commande a envoyé

# draft
notes_sync_carry_did = votre commande lancée dans le dossier de synchronisation

# draft
notes_sync_carry_will = lancer votre commande dans le dossier de synchronisation

# draft
notes_sync_clear_did = annotations de { $name } retirées

# draft
notes_sync_clear_will = retirer les annotations de { $name }

# draft
notes_sync_command = Synchroniser les annotations

# draft
notes_sync_command_description = Fusionner les annotations d’un dossier listé dans notes-sync.folders (par son `id`, ou de chacun) avec ce que les autres machines disent de ses fichiers dans le dossier de synchronisation, le dernier changement de chaque annotation étant gardé : un plan qui modifie les annotations des fichiers d’ici qui changent, puis écrit le fichier d’annotations de cette machine

# draft
notes_sync_command_failed = La commande du dossier de synchronisation a échoué : { $reason }

# draft
notes_sync_command_setting = Commande à lancer

# draft
notes_sync_command_setting_description = Lancée dans le dossier de synchronisation autour de chaque synchronisation, pour un outil qui ne le suit pas de lui-même : git, rclone.

# draft
notes_sync_command_setting_more = Skwir écrit le fichier de cette machine, lance la commande, puis lit les fichiers des autres machines ; toutes les deux minutes au plus en synchronisation automatique. Le guide donne des lignes pour git et pour WebDAV. Skwir ne garde aucun mot de passe : l’outil utilise les siens.

# draft
notes_sync_decided = { $count ->
        [one] La note ou le commentaire de { $count } fichier a été changé ici et sur une autre machine : le dernier changement est gardé.
       *[other] Les notes ou commentaires de { $count } fichiers ont été changés ici et sur une autre machine : les derniers changements sont gardés.
    }

# draft
notes_sync_file_gone = { $file } est introuvable, alors que ce dossier a été synchronisé avec lui : connectez-vous à son serveur ou branchez son disque. Pour repartir de zéro, retirez le dossier de la liste puis ajoutez-le à nouveau.

# draft
notes_sync_file_unread = { $file } n’a pas pu être lu : { $error }

# draft
notes_sync_file_unwritten = { $file } n’a pas pu être écrit : { $error }

# draft
notes_sync_file_wrong = { $file } : { $reason }

# draft
notes_sync_folder = Dossier

# draft
notes_sync_folder_description = Le dossier dont les annotations des fichiers sont synchronisées, y compris tout ce qu’il contient

# draft
notes_sync_folders = Dossiers synchronisés

# draft
notes_sync_folders_description = Les dossiers dont les étiquettes, notes et commentaires des fichiers sont les mêmes sur vos machines.

# draft
notes_sync_folders_more = Chaque machine a sa propre copie du dossier, où elle veut : ce qui associe deux copies est leur nom, et le chemin d’un fichier à l’intérieur.

# draft
notes_sync_later = { $file } a été écrit par une version plus récente de Skwir : mettez Skwir à jour pour le synchroniser

# draft
notes_sync_look = Examiner

# draft
notes_sync_machine_description = Le nom des fichiers de cette machine dans le dossier de synchronisation, créé une fois pour toutes.

# draft
notes_sync_name = Nom sur chaque machine

# draft
notes_sync_name_description = Le même sur chaque machine ; vide, le nom du dossier

# draft
notes_sync_name_shared = Plusieurs dossiers s’appellent { $name } : donnez à chacun son propre nom, dans Paramètres › Étiquettes et annotations

# draft
notes_sync_name_wrong = { $name } ne peut pas nommer un fichier sur tous les systèmes : donnez un autre nom à { $folder }, dans Paramètres › Étiquettes et annotations

# draft
notes_sync_no_folder = Aucun dossier { $id } n’est synchronisé

# draft
notes_sync_no_header = ce n’est pas un fichier d’annotations de Skwir

# draft
notes_sync_no_place = Aucun dossier de synchronisation n’est choisi : indiquez-en un que vos autres machines atteignent, dans Paramètres › Étiquettes et annotations

# draft
notes_sync_none = Aucun dossier n’est synchronisé : ajoutez-en un dans Paramètres › Étiquettes et annotations

# draft
notes_sync_not_brought = Votre commande n’a pas d’abord été lancée : ce que les autres machines ont changé depuis sa dernière exécution viendra avec une synchronisation suivante.

# draft
notes_sync_not_utf8 = ce n’est pas du texte UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_place = Dossier de synchronisation

# draft
notes_sync_place_description = Un dossier que toutes vos machines atteignent, où chacune garde les annotations de ses fichiers.

# draft
notes_sync_place_gone = le dossier de synchronisation { $folder } est introuvable : connectez-vous à son serveur ou branchez son disque, puis synchronisez à nouveau

# draft
notes_sync_place_more = Celui d’un outil de synchronisation (Syncthing, Nextcloud, Dropbox), celui d’un serveur ouvert dans Skwir, ou une copie git. Chaque machine y écrit son propre fichier : deux n’écrivent jamais le même.

# draft
notes_sync_plugin_description = Les étiquettes, notes et commentaires de vos dossiers, les mêmes sur toutes vos machines, grâce à un dossier qu’elles partagent : celui d’un outil de synchronisation, celui d’un serveur, une copie git

# draft
notes_sync_plugin_title = Annotations sur plusieurs machines

# draft
notes_sync_retag_did = étiquettes { $tags } données à { $name }, et { $gone } retirées

# draft
notes_sync_retag_will = donner à { $name } les étiquettes { $tags }, et lui retirer { $gone }

# draft
notes_sync_root_encrypted = { $folder } est sur un disque chiffré ou dans un coffre : un fichier d’annotations contiendrait en clair les noms et les annotations de ses fichiers

# draft
notes_sync_root_not_read = { $folder } n’a pas pu être lu : { $error }

# draft
notes_sync_root_private = { $folder } est privé : rien n’y est lu

# draft
notes_sync_section = Sur plusieurs machines

# draft
notes_sync_set_already = { $name } avait déjà les annotations synchronisées

# draft
notes_sync_set_did = annotations de { $name } définies : { $notes }

# draft
notes_sync_set_will = définir les annotations de { $name } : { $notes }

# draft
notes_sync_settle_did = annotations de { $folder } partagées avec vos autres machines

# draft
notes_sync_settle_will = partager les annotations de { $folder } avec vos autres machines

# draft
notes_sync_sync_now = Synchroniser maintenant

# draft
notes_sync_tags = Couleurs, épingles et catégories aussi

# draft
notes_sync_tags_description = Vos étiquettes ont les mêmes couleurs, les mêmes épingles et les mêmes catégories à une seule étiquette sur chaque machine.

# draft
notes_sync_tags_did = couleurs, épingles et catégories de vos autres machines données à vos étiquettes

# draft
notes_sync_tags_more = Elles vont dans le dossier de synchronisation avec les annotations, le dernier changement de chacune étant gardé. Un dictionnaire d’étiquettes placé dans ce dossier et ajouté sur une machine est utilisé sur toutes.

# draft
notes_sync_tags_tell_did = couleurs, épingles et catégories de vos étiquettes partagées avec vos autres machines

# draft
notes_sync_tags_tell_will = partager les couleurs, épingles et catégories de vos étiquettes avec vos autres machines

# draft
notes_sync_tags_will = donner à vos étiquettes les couleurs, épingles et catégories qu’elles ont sur vos autres machines

# draft
notes_sync_task = Synchronisation des annotations de { $folder }

# draft
notes_sync_task_many = Synchronisation des annotations de { $count } dossiers

# draft
notes_sync_tell_did = annotations que { $name } n’a plus retirées de vos autres machines

# draft
notes_sync_tell_tags_did = étiquettes { $tags } retirées de { $name } sur vos autres machines aussi

# draft
notes_sync_tell_tags_will = retirer de { $name } les étiquettes { $tags } sur vos autres machines aussi

# draft
notes_sync_tell_will = retirer de vos autres machines les annotations que { $name } n’a plus

# draft
notes_sync_title = synchroniser les annotations de { $folder }

# draft
notes_sync_title_many = synchroniser les annotations de { $count } dossiers

# draft
notes_sync_unnamed = { $count ->
        [one] { $count } nom n’est pas du texte UTF-8 : un fichier d’annotations ne peut pas contenir ses annotations.
       *[other] { $count } noms ne sont pas du texte UTF-8 : un fichier d’annotations ne peut pas contenir leurs annotations.
    }

# draft
notes_sync_unread = { $count ->
        [one] Les annotations de { $count } fichier n’ont pas pu être lues : elles sont laissées telles quelles.
       *[other] Les annotations de { $count } fichiers n’ont pas pu être lues : elles sont laissées telles quelles.
    }

# draft
notes_sync_unsettle_did = annotations de { $folder } gardées telles qu’elles étaient ici

# draft
notes_sync_unsettle_will = garder les annotations de { $folder } telles qu’elles étaient ici

# draft
notes_sync_untag_did = { $tags } : étiquettes retirées de { $name }

# draft
notes_sync_untag_will = retirer de { $name } les étiquettes { $tags }

# draft
notes_sync_untags_did = couleurs, épingles et catégories d’ici rendues à vos étiquettes

# draft
notes_sync_untags_will = rendre à vos étiquettes les couleurs, épingles et catégories qu’elles avaient ici

# draft
notes_sync_untell_did = annotations rendues à { $name } sur vos autres machines

# draft
notes_sync_untell_will = rendre à { $name } ses annotations sur vos autres machines

# draft
notes_sync_waits = { $count ->
        [one] { $count } fichier a vu ses annotations perdues ou remplacées en dehors de Skwir : appuyez sur Synchroniser maintenant pour l’examiner.
       *[other] { $count } fichiers ont vu leurs annotations perdues ou remplacées en dehors de Skwir : appuyez sur Synchroniser maintenant pour les examiner.
    }

# draft
notes_sync_waits_first = { $folder } attend sa première synchronisation : appuyez sur Synchroniser maintenant pour l’examiner.

# draft
notes_sync_wrong_line = la ligne { $line } ne contient pas les annotations d’un fichier
