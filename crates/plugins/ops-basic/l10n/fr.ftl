# French catalog of skwir-plugin-ops-basic, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
ops_basic_clipboard_clear = Oublier les fichiers coupés ou copiés

# draft
ops_basic_clipboard_clear_description = Vider le presse-papiers ; les fichiers coupés restent où ils sont

# draft
ops_basic_content_needs_folder = une image ou un texte se colle sous forme de fichier : ouvrez d’abord un dossier

# draft
ops_basic_copied_into_trash = Des fichiers copiés ne peuvent pas être mis à la corbeille : coupez-les plutôt

# draft
ops_basic_copied_into_trash_move = Des fichiers copiés ne peuvent pas être mis à la corbeille : déplacez-les-y plutôt

# draft
ops_basic_copied_paths = { $count ->
        [1] Chemin copié
        [one] { $count } chemin copié
       *[other] { $count } chemins copiés
    }

# draft
ops_basic_copy = Copier

# draft
ops_basic_copy_description = Retenir la sélection, ou les éléments donnés, pour un collage ultérieur (copie)

# draft
ops_basic_copy_paths = Copier les chemins

# draft
ops_basic_copy_paths_description = Les chemins sélectionnés, ou ceux des éléments donnés, ou sans sélection le dossier affiché, en texte pour le presse-papiers, un par ligne

# draft
ops_basic_cut = Couper

# draft
ops_basic_cut_description = Retenir la sélection, ou les éléments donnés, pour un collage ultérieur (déplacement)

# draft
ops_basic_cut_pasted = Terminer le déplacement des fichiers coupés

# draft
ops_basic_cut_pasted_description = Terminer le déplacement des fichiers coupés ici qu’une autre application a collés en les copiant, en demandant que les originaux partent (Windows) : un plan qui supprime définitivement ceux donnés qui sont encore les fichiers coupés, seulement ce que la coupe contenait quand elle a été faite, tel que c’était alors. Demandé par le presse-papiers du système seul, jamais par un agent ou un script

# draft
ops_basic_end_move_title = { $count ->
        [1] terminer le déplacement de { $name }, collé dans une autre application
       *[other] terminer le déplacement de { $count } éléments, collés dans une autre application
    }

# draft
ops_basic_menu_copy = Copier

# draft
ops_basic_menu_copy_path = Copier le chemin

# draft
ops_basic_menu_copy_paths = Copier les chemins

# draft
ops_basic_menu_cut = Couper

# draft
ops_basic_menu_delete = Supprimer définitivement

# draft
ops_basic_menu_new_file = Nouveau fichier

# draft
ops_basic_menu_new_folder = Nouveau dossier

# draft
ops_basic_menu_open_tab = Ouvrir dans un nouvel onglet

# draft
ops_basic_menu_open_window = Ouvrir dans une nouvelle fenêtre

# draft
ops_basic_menu_paste = Coller

# draft
ops_basic_menu_refresh = Actualiser

# draft
ops_basic_menu_rename = Renommer

# draft
ops_basic_menu_show_in_folder = Afficher dans le dossier

# draft
ops_basic_menu_trash = Mettre à la corbeille

# draft
ops_basic_move_here = Déplacer l’élément ici

# draft
ops_basic_nothing_pasted_here = rien ne peut être collé ici

# draft
ops_basic_nothing_to_paste = rien à coller

# draft
ops_basic_pane_shows_nothing = le panneau n’affiche rien

# draft
ops_basic_paste = Coller

# draft
ops_basic_paste_content = Coller sous forme de fichier

# draft
ops_basic_paste_content_description = Créer un nouveau fichier, dans le dossier que montre le panneau, avec l’image ou le texte du presse-papiers (plan). Demandé par la fenêtre qui l’a lu, jamais par un agent ou un script

# draft
ops_basic_paste_description = Copier ou déplacer le presse-papiers dans le dossier courant (plan) : celui de Skwir, ou les fichiers donnés en `clipboard` ; `move` déplace ce qui a été copié (Déplacer l’élément ici sur un Mac, où les fichiers ne se coupent pas)

# draft
ops_basic_paste_picture = coller une image dans { $folder }

# draft
ops_basic_paste_text = coller un texte dans { $folder }

# draft
ops_basic_path_not_text = Le chemin de { $name } n’est pas un texte que le presse-papiers peut contenir

# draft
ops_basic_plugin_description = Raccourcis clavier par défaut, menu contextuel et presse-papiers

# draft
ops_basic_plugin_title = Opérations de base

# draft
ops_basic_no_file = La sélection n’est pas un fichier : elle ne peut être ni copiée ni déplacée
