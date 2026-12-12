# French catalog of skwir-plugin-trash, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
trash_empty = La corbeille est vide

# draft
trash_empty_all = Vider la corbeille

# draft
trash_empty_all_description = Supprimer définitivement chaque fichier de la corbeille (plan, irréversible)

# draft
trash_empty_detail = Les fichiers mis à la corbeille attendent ici qu’elle soit vidée : restaurez-les depuis leur menu.

# draft
trash_empty_menu = Vider la corbeille…

# draft
trash_empty_title = vider la corbeille

# draft
trash_folder_empty = Ce dossier est vide

# draft
trash_folder_empty_detail = Il ne reste dans la corbeille rien de ce qu’il contenait.

# draft
trash_list = Lister la corbeille

# draft
trash_list_description = Renvoyer les fichiers de la corbeille : le nom de chacun, d’où il vient, où il se trouve et quand il y a été mis

# draft
trash_move_title = mettre à la corbeille

# draft
trash_plugin_description = La corbeille comme emplacement : restaurer ses fichiers, les supprimer définitivement, la vider

# draft
trash_plugin_title = Corbeille

# draft
trash_put = Mettre à la corbeille

# draft
trash_put_description = Mettre des fichiers à la corbeille (plan) : la sélection d’un panneau, ou les éléments donnés (fichiers déposés sur la Corbeille)

# draft
trash_restore = Restaurer depuis la corbeille

# draft
trash_restore_description = Remettre des fichiers de la corbeille là d’où ils viennent (plan) : la sélection du panneau de la corbeille, ou les éléments donnés

# draft
trash_restore_title = restaurer depuis la corbeille

# draft
trash_title = Corbeille
    .gender = feminine
    .definite = la Corbeille
    .de = de la Corbeille

# draft
trash_allow = Autoriser Skwir à afficher la corbeille

# draft
trash_allow_description = Ouvrir la page Accès complet au disque des Réglages Système, où un Mac permet à Skwir de lire la corbeille

# draft
trash_empty_locked = { $count ->
        [one] Un élément est verrouillé : il est supprimé aussi.
       *[other] { $count } éléments sont verrouillés : ils sont supprimés aussi.
    }

# draft
trash_needs_access = Skwir a besoin de l’accès complet au disque pour afficher la corbeille. Activez-le pour Skwir dans les Réglages Système, puis rouvrez Skwir.

# draft
trash_open_privacy = Ouvrir les réglages de confidentialité

# draft
trash_origin_unknown = { $count ->
        [one] On ne sait pas d’où vient { $name } : faites-le glisser hors de la corbeille là où vous le voulez.
       *[other] On ne sait pas d’où viennent { $count } de ces fichiers : faites-les glisser hors de la corbeille là où vous les voulez.
    }

# draft
trash_allow_failed = Impossible d’ouvrir Réglages Système : { $error }

# draft
trash_empty_left = { $count ->
        [one] Un élément reste, car seul un administrateur peut le supprimer : videz la corbeille dans le Finder pour le supprimer.
       *[other] { $count } éléments restent, car seul un administrateur peut les supprimer : videz la corbeille dans le Finder pour les supprimer.
    }

# draft
trash_empty_locked_left = Les éléments verrouillés sont supprimés aussi. { $count ->
        [one] Un élément reste, car seul un administrateur peut le supprimer : videz la corbeille dans le Finder pour le supprimer.
       *[other] { $count } éléments restent, car seul un administrateur peut les supprimer : videz la corbeille dans le Finder pour les supprimer.
    }

# draft
trash_only_left = Seul un administrateur peut supprimer ce que contient la corbeille : videz-la dans le Finder pour le supprimer.
