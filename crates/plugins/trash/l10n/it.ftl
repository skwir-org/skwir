# Italian catalog of skwir-plugin-trash, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
trash_empty = Il cestino è vuoto

# draft
trash_empty_all = Svuota il cestino

# draft
trash_empty_all_description = Elimina definitivamente tutti i file nel cestino (piano, irreversibile)

# draft
trash_empty_detail = I file spostati nel cestino restano qui finché non viene svuotato: ripristinali dal loro menu.

# draft
trash_empty_menu = Svuota cestino…

# draft
trash_empty_title = svuota il cestino

# draft
trash_folder_empty = Questa cartella è vuota

# draft
trash_folder_empty_detail = Non è rimasto nel cestino nulla di ciò che conteneva.

# draft
trash_list = Elenca il cestino

# draft
trash_list_description = Restituisce i file nel cestino: il nome di ciascuno, da dove proviene, dove si trova e quando è stato messo lì

# draft
trash_move_title = sposta nel cestino

# draft
trash_plugin_description = Il cestino come posizione: ripristina i suoi file, eliminali definitivamente, svuotalo

# draft
trash_plugin_title = Cestino

# draft
trash_put = Metti nel cestino

# draft
trash_put_description = Sposta i file nel cestino (piano): la selezione di un riquadro, oppure le voci indicate (file trascinati sul Cestino)

# draft
trash_restore = Ripristina dal cestino

# draft
trash_restore_description = Rimette i file del cestino dove si trovavano (piano): la selezione del riquadro del cestino, oppure le voci indicate

# draft
trash_restore_title = ripristina dal cestino

# draft
trash_title = Cestino
    .gender = masculine
    .definite = il Cestino
    .di = del Cestino
    .in = nel Cestino
    .da = dal Cestino

# draft
trash_allow = Consenti a Skwir di mostrare il cestino

# draft
trash_allow_description = Apri la pagina Accesso completo al disco di Impostazioni di Sistema, dove un Mac consente a Skwir di leggere il cestino

# draft
trash_empty_locked = { $count ->
        [one] Un elemento è bloccato: viene eliminato anch’esso.
       *[other] { $count } elementi sono bloccati: vengono eliminati anch’essi.
    }

# draft
trash_needs_access = Skwir ha bisogno dell’accesso completo al disco per mostrare il cestino. Attivalo per Skwir in Impostazioni di Sistema, poi riapri Skwir.

# draft
trash_open_privacy = Apri le impostazioni della privacy

# draft
trash_origin_unknown = { $count ->
        [one] Non si sa da dove provenga { $name }: trascinalo fuori dal cestino dove vuoi.
       *[other] Non si sa da dove provengano { $count } di questi file: trascinali fuori dal cestino dove vuoi.
    }

# draft
trash_allow_failed = Impossibile aprire Impostazioni di Sistema: { $error }

# draft
trash_empty_left = { $count ->
        [one] Un elemento resta, perché solo un amministratore può eliminarlo: svuota il cestino nel Finder per eliminarlo.
       *[other] { $count } elementi restano, perché solo un amministratore può eliminarli: svuota il cestino nel Finder per eliminarli.
    }

# draft
trash_empty_locked_left = Gli elementi bloccati vengono eliminati anch’essi. { $count ->
        [one] Un elemento resta, perché solo un amministratore può eliminarlo: svuota il cestino nel Finder per eliminarlo.
       *[other] { $count } elementi restano, perché solo un amministratore può eliminarli: svuota il cestino nel Finder per eliminarli.
    }

# draft
trash_only_left = Solo un amministratore può eliminare ciò che contiene il cestino: svuotalo nel Finder per eliminarlo.
