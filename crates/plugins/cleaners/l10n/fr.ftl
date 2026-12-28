# French catalog of skwir-plugin-cleaners, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
cleaners_cancelled = arrêté avant la fin

# draft
cleaners_clean_up_menu = Nommer les nettoyeurs dans le menu d’un dossier

# draft
cleaners_clean_up_menu_description = Les éléments du sous-menu Nettoyer d’un dossier : trouver les doublons, les images similaires et les dossiers vides sous le dossier sélectionné seul, sinon le dossier affiché quand rien n’est sélectionné, sinon `folder` ; chacun seulement tant que ce qui distingue les fichiers est lu. Répond depuis la mémoire

# draft
cleaners_duplicate_mark = Identique à { $kept }, la copie gardée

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
cleaners_duplicates_no_hashes = Les doublons se reconnaissent à ce que contiennent les fichiers, que lit le module Index, et il est désactivé : activez-le dans Paramètres, Modules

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
cleaners_duplicates_working = Recherche de doublons dans { $folder }

# draft
cleaners_empty_folders = Trouver les dossiers vides à mettre à la corbeille

# draft
cleaners_empty_folders_description = Les dossiers sous un dossier qui ne contiennent rien du tout, pas même un fichier caché, ou seulement des dossiers vides, mis à la corbeille, le plus extérieur de chaque ensemble (plan, à examiner). Le dossier lui-même, ce qui y est caché et tout dossier qui est un emplacement (de la barre latérale, propre au bureau, en signet) sont gardés

# draft
cleaners_empty_folders_working = Recherche de dossiers vides dans { $folder }

# draft
cleaners_empty_mark = { $inside ->
        [0] Il ne contient rien
        [one] Il ne contient que { $inside } dossier vide
       *[other] Il ne contient que { $inside } dossiers vides
    }

# draft
cleaners_empty_none = aucun dossier vide sous { $root }

# draft
cleaners_empty_places = { $count ->
        [one] { $count } dossier qui est un emplacement (de la barre latérale, propre à votre bureau, en signet) est gardé, aussi vide soit-il.
       *[other] { $count } dossiers qui sont des emplacements (de la barre latérale, propres à votre bureau, en signet) sont gardés, aussi vides soient-ils.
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
cleaners_find_duplicates = Trouver les doublons

# draft
cleaners_find_empty_folders = Trouver les dossiers vides

# draft
cleaners_find_similar_pictures = Trouver les images similaires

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
cleaners_plugin_description = Trouve les fichiers en double, les images similaires, les dossiers vides et les vieux téléchargements, et propose de les mettre à la corbeille : vous examinez ce qu’il a trouvé avant que rien ne bouge

# draft
cleaners_plugin_title = Outils de nettoyage

# draft
cleaners_root_not_read = { $folder } n’a pas pu être lu : { $error }

# draft
cleaners_root_private = { $root } est privé : rien n’y est parcouru

# draft
cleaners_similar = Trouver les images similaires à mettre à la corbeille

# draft
cleaners_similar_description = Les images sous un dossier qui se ressemblent, d’après une empreinte de leur aspect lue dans leurs vignettes : copies redimensionnées, réencodées ou légèrement retouchées. De chaque groupe, celle qui a le plus de pixels est gardée, puis celle modifiée en premier ; les autres sont proposées pour la corbeille, chacune marquée comme incertaine et laissée de côté tant qu’elle n’est pas cochée dans la revue (plan, à examiner). Des liens physiques sont un seul fichier. distance (de 0 à 16, 10 si elle est omise) indique en combien des 64 bits deux images peuvent différer

# draft
cleaners_similar_kept = { $groups ->
        [one] Parmi les images qui se ressemblent, celle qui a le plus de pixels est gardée, puis celle modifiée en premier : { $kept }.
       *[other] De chaque groupe d’images qui se ressemblent, celle qui a le plus de pixels est gardée, puis celle modifiée en premier : { $kept }.
    }

# draft
cleaners_similar_mark = Ressemble à { $kept }, l’image gardée

# draft
cleaners_similar_mark_larger = Ressemble à { $kept }, l’image gardée : elle a plus de pixels

# draft
cleaners_similar_mark_older = Ressemble à { $kept }, l’image gardée : elle a été modifiée en premier

# draft
cleaners_similar_no_looks = Les images similaires se reconnaissent à leur aspect, que lit le module Index, et il est désactivé : activez-le dans Paramètres, Modules

# draft
cleaners_similar_none = aucune image similaire sous { $root }

# draft
cleaners_similar_none_unread = { $count ->
        [one] aucune image similaire sous { $root } ; { $count } image n’a pas pu être lue
       *[other] aucune image similaire sous { $root } ; { $count } images n’ont pas pu être lues
    }

# draft
cleaners_similar_plain = { $count ->
        [one] { $count } image d’une seule couleur est laissée de côté : son aspect n’offre rien à comparer.
       *[other] { $count } images d’une seule couleur sont laissées de côté : leur aspect n’offre rien à comparer.
    }

# draft
cleaners_similar_title = { $count ->
        [one] mettre { $count } image similaire à la corbeille
       *[other] mettre { $count } images similaires à la corbeille
    }

# draft
cleaners_similar_too_far = distance vaut au plus { $most }

# draft
cleaners_similar_unread = { $count ->
        [one] { $count } image n’a pas pu être lue, et est laissée de côté.
       *[other] { $count } images n’ont pas pu être lues, et sont laissées de côté.
    }

# draft
cleaners_similar_working = Recherche d’images similaires dans { $folder }

# draft
cleaners_stale_downloads = Trouver les vieux téléchargements à mettre à la corbeille

# draft
cleaners_stale_downloads_description = Les fichiers de votre dossier Téléchargements, et de ses sous-dossiers, laissés intacts depuis 90 jours (ou le nombre de jours donné, de 24 heures chacun) : ni modifiés, ni créés, renommés ou déplacés là depuis, quelle que soit la date qu’ils portent, mis à la corbeille (plan, à examiner). Un téléchargement encore en cours d’écriture n’est jamais pris

# draft
cleaners_stale_downloads_working = Recherche de vieux téléchargements dans { $folder }

# draft
cleaners_stale_mark = { $days ->
        [one] Intact depuis { $days } jour
       *[other] Intact depuis { $days } jours
    }

# draft
cleaners_stale_no_days = older_than_days vaut au moins 1

# draft
cleaners_stale_none = { $days ->
        [one] rien dans { $folder } n’a plus d’un jour
       *[other] rien dans { $folder } n’a plus de { $days } jours
    }

# draft
cleaners_stale_note = { $days ->
        [one] Les fichiers de { $folder } laissés intacts depuis plus d’un jour de 24 heures : ni modifiés, ni créés, renommés ou déplacés là depuis, quelle que soit la date qu’ils portent.
       *[other] Les fichiers de { $folder } laissés intacts depuis plus de { $days } jours de 24 heures chacun : ni modifiés, ni créés, renommés ou déplacés là depuis, quelle que soit la date qu’ils portent.
    }

# draft
cleaners_stale_title = { $count ->
        [one] mettre { $count } vieux téléchargement à la corbeille
       *[other] mettre { $count } vieux téléchargements à la corbeille
    }

# draft
cleaners_stale_unsure = { $count ->
        [one] { $count } fichier daté dans le futur est laissé de côté.
       *[other] { $count } fichiers datés dans le futur sont laissés de côté.
    }

# draft
cleaners_under_way = { $task } est déjà en cours : ce qui sera trouvé vous sera proposé pour examen une fois la tâche terminée
