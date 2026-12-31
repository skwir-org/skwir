# French catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
notes_sync_add = Ajouter un dossier

# draft
notes_sync_agree = Les annotations de { $folder } et celles de son fichier d’annotations concordent

# draft
notes_sync_agree_many = Les annotations de { $count } dossiers et celles de leurs fichiers d’annotations concordent

# draft
notes_sync_cancelled = arrêté avant la fin

# draft
notes_sync_changed_since = { $file } a changé depuis sa lecture : synchronisez à nouveau

# draft
notes_sync_command = Synchroniser les annotations

# draft
notes_sync_command_description = Fusionner les annotations d’un dossier listé dans notes-sync.folders (par son `id`, ou de chacun) avec son fichier d’annotations, les changements de chaque annotation étant comptés, par rapport à la dernière synchronisation de cette machine : un plan qui modifie les annotations des fichiers d’ici qui changent, puis écrit le fichier d’annotations

# draft
notes_sync_decided_here = { $count ->
        [one] La note ou le commentaire de { $count } fichier a été changé ici et sur une autre machine : la version de cette machine est gardée.
       *[other] Les notes ou commentaires de { $count } fichiers ont été changés ici et sur une autre machine : les versions de cette machine sont gardées.
    }

# draft
notes_sync_file = Fichier d’annotations

# draft
notes_sync_file_description = Le fichier qui garde ses annotations, créé à la première synchronisation : dans un dossier que vos autres machines peuvent atteindre

# draft
notes_sync_file_gone = { $file } est introuvable, alors que ce dossier a été synchronisé avec lui : connectez-vous à son serveur ou branchez son disque. Pour repartir de zéro, retirez le dossier de la liste puis ajoutez-le à nouveau.

# draft
notes_sync_file_shared = { $file } est le fichier d’annotations de plusieurs dossiers : donnez à chacun le sien, dans Paramètres › Étiquettes et annotations

# draft
notes_sync_file_unread = { $file } n’a pas pu être lu : { $error }

# draft
notes_sync_file_wrong = { $file } : { $reason }

# draft
notes_sync_folder = Dossier

# draft
notes_sync_folder_description = Le dossier dont les annotations des fichiers sont gardées, y compris tout ce qu’il contient

# draft
notes_sync_folder_gone = le dossier qui contient { $file } est introuvable : connectez-vous à son serveur ou branchez son disque, puis synchronisez à nouveau

# draft
notes_sync_folders = Annotations gardées dans un fichier

# draft
notes_sync_folders_description = Les étiquettes, notes et commentaires de chaque dossier, gardés dans un fichier d’annotations que vos autres machines atteignent aussi.

# draft
notes_sync_folders_more = Gardez-le dans un dossier partagé par un outil de synchronisation, le dossier d’un serveur ou une copie git. La synchronisation le fusionne avec les annotations propres des fichiers, ici et sur chaque machine.

# draft
notes_sync_later = { $file } a été écrit par une version plus récente de Skwir : mettez Skwir à jour pour le synchroniser

# draft
notes_sync_no_folder = Aucun dossier { $id } n’a ses annotations dans un fichier d’annotations

# draft
notes_sync_no_header = ce n’est pas un fichier d’annotations de Skwir

# draft
notes_sync_none = Aucun dossier n’a ses annotations gardées dans un fichier d’annotations : ajoutez-en un dans Paramètres › Étiquettes et annotations

# draft
notes_sync_not_utf8 = ce n’est pas du texte UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_plugin_description = Les étiquettes, notes et commentaires d’un dossier gardés dans un fichier d’annotations à l’endroit de votre choix (un dossier synchronisé, le dossier d’un serveur, une copie git), fusionnés avec ceux des fichiers quand vous synchronisez

# draft
notes_sync_plugin_title = Annotations sur plusieurs machines

# draft
notes_sync_put_back_did = { $file } remis tel qu’il était

# draft
notes_sync_put_back_will = remettre { $file } tel qu’il était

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
notes_sync_set_already = { $name } avait déjà les annotations synchronisées

# draft
notes_sync_set_did = annotations de { $name } mises comme synchronisées

# draft
notes_sync_set_will = mettre les annotations de { $name } comme synchronisées

# draft
notes_sync_sync_now = Synchroniser maintenant

# draft
notes_sync_task = Synchronisation des annotations de { $folder }

# draft
notes_sync_task_many = Synchronisation des annotations de { $count } dossiers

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
notes_sync_untag_did = { $tags } : étiquettes retirées de { $name }

# draft
notes_sync_untag_will = retirer de { $name } les étiquettes { $tags }

# draft
notes_sync_write_did = annotations de { $folder } gardées dans { $file }

# draft
notes_sync_write_will = garder les annotations de { $folder } dans { $file }

# draft
notes_sync_wrong_line = la ligne { $line } ne contient pas les annotations d’un fichier
