# French catalog of skwir-plugin-cleaners, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
cleaners_cancelled = arrêté avant la fin

# draft
cleaners_duplicates = Trouver les doublons à mettre à la corbeille

# draft
cleaners_duplicates_description = Les fichiers sous un dossier dont le contenu est identique (d’après leur empreinte) : la copie la plus ancienne de chacun est gardée, les autres sont mises à la corbeille (plan, à examiner). Des liens physiques sont un seul fichier, jamais des doublons ; les fichiers vides sont laissés de côté

# draft
cleaners_duplicates_empty = { $count ->
        [one] { $count } fichier vide est laissé de côté : tous les fichiers vides sont identiques.
       *[other] { $count } fichiers vides sont laissés de côté : tous les fichiers vides sont identiques.
    }

# draft
cleaners_duplicates_kept = { $groups ->
        [one] La copie modifiée en premier est gardée : { $kept }.
       *[other] De chaque groupe de copies, celle modifiée en premier est gardée : { $kept }.
    }

# draft
cleaners_duplicates_none = aucun doublon sous { $root }

# draft
cleaners_duplicates_none_unread = { $count ->
        [one] aucun doublon sous { $root } ; { $count } fichier dont la taille est aussi celle d’un autre n’a pas pu être lu
       *[other] aucun doublon sous { $root } ; { $count } fichiers dont la taille est aussi celle d’autres n’ont pas pu être lus
    }

# draft
cleaners_duplicates_title = { $count ->
        [one] mettre { $count } doublon à la corbeille
       *[other] mettre { $count } doublons à la corbeille
    }

# draft
cleaners_duplicates_unread = { $count ->
        [one] { $count } fichier dont la taille est aussi celle d’un autre n’a pas pu être lu, et est laissé de côté.
       *[other] { $count } fichiers dont la taille est aussi celle d’autres n’ont pas pu être lus, et sont laissés de côté.
    }

# draft
cleaners_empty_folders = Trouver les dossiers vides à mettre à la corbeille

# draft
cleaners_empty_folders_description = Les dossiers sous un dossier qui ne contiennent rien du tout, pas même un fichier caché, ou seulement des dossiers vides, mis à la corbeille, le plus extérieur de chaque ensemble (plan, à examiner). Le dossier lui-même, les dossiers standard du bureau et les signets sont gardés

# draft
cleaners_empty_none = aucun dossier vide sous { $root }

# draft
cleaners_empty_places = { $count ->
        [one] { $count } dossier standard de votre bureau ou en signet est gardé, aussi vide soit-il.
       *[other] { $count } dossiers standard de votre bureau ou en signet sont gardés, aussi vides soient-ils.
    }

# draft
cleaners_empty_title = { $count ->
        [one] mettre { $count } dossier vide à la corbeille
       *[other] mettre { $count } dossiers vides à la corbeille
    }

# draft
cleaners_empty_within = { $count ->
        [one] { $count } dossier vide qu’ils contiennent part avec eux.
       *[other] { $count } dossiers vides qu’ils contiennent partent avec eux.
    }

# draft
cleaners_in_trash = { $folder } est dans la corbeille

# draft
cleaners_more = { $count ->
        [one] { $count } autre
       *[other] { $count } autres
    }

# draft
cleaners_no_downloads = il n’y a pas de dossier Téléchargements

# draft
cleaners_no_trash_there = { $folder } se trouve dans un dossier réseau monté par un programme, qui ne garde pas de corbeille : ce qu’un outil de nettoyage trouve va à la corbeille

# draft
cleaners_note_three = { $first } { $second } { $third }

# draft
cleaners_note_two = { $first } { $second }

# draft
cleaners_plugin_description = Trouve les fichiers en double, les dossiers vides et les vieux téléchargements, et propose de les mettre à la corbeille : vous examinez ce qu’il a trouvé avant que rien ne bouge

# draft
cleaners_plugin_title = Outils de nettoyage

# draft
cleaners_root_not_read = { $folder } n’a pas pu être lu : { $error }

# draft
cleaners_root_private = { $root } est privé : rien n’y est parcouru

# draft
cleaners_stale_downloads = Trouver les vieux téléchargements à mettre à la corbeille

# draft
cleaners_stale_downloads_description = Les fichiers de votre dossier Téléchargements, et de ses sous-dossiers, non modifiés depuis 90 jours (ou le nombre de jours donné, de 24 heures chacun), mis à la corbeille (plan, à examiner). Un téléchargement encore en cours d’écriture n’est jamais pris

# draft
cleaners_stale_no_days = older_than_days vaut au moins 1

# draft
cleaners_stale_none = { $days ->
        [one] rien dans { $folder } n’a plus d’un jour
       *[other] rien dans { $folder } n’a plus de { $days } jours
    }

# draft
cleaners_stale_note = { $days ->
        [one] Les fichiers de { $folder } non modifiés depuis plus d’un jour de 24 heures.
       *[other] Les fichiers de { $folder } non modifiés depuis plus de { $days } jours de 24 heures.
    }

# draft
cleaners_stale_title = { $count ->
        [one] mettre { $count } vieux téléchargement à la corbeille
       *[other] mettre { $count } vieux téléchargements à la corbeille
    }

# draft
cleaners_stale_unsure = { $count ->
        [one] { $count } fichier en cours d’écriture, ou daté dans le futur, est laissé de côté.
       *[other] { $count } fichiers en cours d’écriture, ou datés dans le futur, sont laissés de côté.
    }
