# Italian catalog of skwir-plugin-cleaners, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
cleaners_cancelled = interrotto prima della fine

# draft
cleaners_clean_up_menu = Indica i pulitori nel menu di una cartella

# draft
cleaners_clean_up_menu_description = Le voci del sottomenu Pulisci di una cartella: trovare duplicati, immagini simili e cartelle vuote sotto la sola cartella selezionata, altrimenti la cartella mostrata quando nulla è selezionato, altrimenti `folder`; ciascuna solo mentre viene letto ciò da cui distingue i file. Risponde dalla memoria

# draft
cleaners_duplicate_mark = Identico a { $kept }, la copia conservata

# draft
cleaners_duplicates = Trova i duplicati da spostare nel cestino

# draft
cleaners_duplicates_description = I file sotto una cartella con lo stesso contenuto (in base al loro hash): di ciascuno viene conservata la copia più vecchia, le altre vengono spostate nel cestino (piano, da esaminare). I collegamenti fisici sono un solo file, mai duplicati; i file vuoti vengono tralasciati

# draft
cleaners_duplicates_empty = { $count ->
        [one] { $count } file vuoto viene tralasciato: tutti i file vuoti sono uguali.
       *[other] { $count } file vuoti vengono tralasciati: tutti i file vuoti sono uguali.
    }

# draft
cleaners_duplicates_kept = { $groups ->
        [one] Viene conservata la copia modificata per prima: { $kept }.
       *[other] Di ogni gruppo di copie viene conservata quella modificata per prima: { $kept }.
    }

# draft
cleaners_duplicates_no_hashes = I duplicati si riconoscono da ciò che contengono i file, che legge il plugin Indice, ed è disattivato: attivalo in Impostazioni, Plugin

# draft
cleaners_duplicates_none = nessun duplicato sotto { $root }

# draft
cleaners_duplicates_none_unread = { $count ->
        [one] nessun duplicato sotto { $root }; { $count } file con la stessa dimensione di un altro non è leggibile
       *[other] nessun duplicato sotto { $root }; { $count } file con la stessa dimensione di altri non sono leggibili
    }

# draft
cleaners_duplicates_title = { $count ->
        [one] sposta { $count } copia duplicata nel cestino
       *[other] sposta { $count } copie duplicate nel cestino
    }

# draft
cleaners_duplicates_unread = { $count ->
        [one] { $count } file con la stessa dimensione di un altro non è leggibile e viene tralasciato.
       *[other] { $count } file con la stessa dimensione di altri non sono leggibili e vengono tralasciati.
    }

# draft
cleaners_duplicates_working = Ricerca di duplicati in { $folder }

# draft
cleaners_empty_folders = Trova le cartelle vuote da spostare nel cestino

# draft
cleaners_empty_folders_description = Le cartelle sotto una cartella che non contengono nulla, nemmeno un file nascosto, o solo cartelle vuote, spostate nel cestino, la più esterna di ciascun gruppo (piano, da esaminare). La cartella stessa, ciò che vi è nascosto e ogni cartella che è una posizione (della barra laterale, propria del desktop, un segnalibro) vengono conservati

# draft
cleaners_empty_folders_working = Ricerca di cartelle vuote in { $folder }

# draft
cleaners_empty_mark = { $inside ->
        [0] Non contiene nulla
        [one] Contiene solo { $inside } cartella vuota
       *[other] Contiene solo { $inside } cartelle vuote
    }

# draft
cleaners_empty_none = nessuna cartella vuota sotto { $root }

# draft
cleaners_empty_places = { $count ->
        [one] { $count } cartella che è una posizione (della barra laterale, propria del tuo desktop, un segnalibro) viene conservata, per quanto vuota.
       *[other] { $count } cartelle che sono posizioni (della barra laterale, proprie del tuo desktop, segnalibri) vengono conservate, per quanto vuote.
    }

# draft
cleaners_empty_title = { $count ->
        [one] sposta { $count } cartella vuota nel cestino
       *[other] sposta { $count } cartelle vuote nel cestino
    }

# draft
cleaners_empty_within = { $count ->
        [one] { $count } cartella vuota al loro interno va con loro.
       *[other] { $count } cartelle vuote al loro interno vanno con loro.
    }

# draft
cleaners_find_duplicates = Trova duplicati

# draft
cleaners_find_empty_folders = Trova cartelle vuote

# draft
cleaners_find_similar_pictures = Trova immagini simili

# draft
cleaners_in_trash = { $folder } è nel cestino

# draft
cleaners_more = { $count ->
        [one] { $count } altro
       *[other] { $count } altri
    }

# draft
cleaners_no_downloads = non c’è una cartella Scaricati

# draft
cleaners_no_trash_there = { $folder } è in una cartella di rete montata da un programma, che non ha un cestino: ciò che uno strumento di pulizia trova va nel cestino

# draft
cleaners_note_three = { $first } { $second } { $third }

# draft
cleaners_note_two = { $first } { $second }

# draft
cleaners_plugin_description = Trova file duplicati, immagini simili, cartelle vuote e vecchi download, e propone di spostarli nel cestino: esamini ciò che ha trovato prima che qualcosa venga spostato

# draft
cleaners_plugin_title = Strumenti di pulizia

# draft
cleaners_root_not_read = non è stato possibile leggere { $folder }: { $error }

# draft
cleaners_root_private = { $root } è privata: niente al suo interno viene esaminato

# draft
cleaners_similar = Trova le immagini simili da spostare nel cestino

# draft
cleaners_similar_description = Le immagini sotto una cartella che si somigliano, in base a un hash del loro aspetto letto dalle miniature: copie ridimensionate, ricodificate o leggermente ritoccate. Di ogni gruppo viene conservata quella con più pixel, poi quella modificata per prima; le altre vengono proposte per il cestino, ciascuna contrassegnata come incerta e tralasciata finché non viene spuntata nella revisione (piano, da esaminare). I collegamenti fisici sono un solo file. distance (da 0 a 16, 10 se omessa) indica in quanti dei 64 bit possono differire due immagini

# draft
cleaners_similar_kept = { $groups ->
        [one] Tra le immagini che si somigliano viene conservata quella con più pixel, poi quella modificata per prima: { $kept }.
       *[other] Di ogni gruppo di immagini che si somigliano viene conservata quella con più pixel, poi quella modificata per prima: { $kept }.
    }

# draft
cleaners_similar_mark = Simile a { $kept }, l’immagine conservata

# draft
cleaners_similar_mark_larger = Simile a { $kept }, l’immagine conservata: ha più pixel

# draft
cleaners_similar_mark_older = Simile a { $kept }, l’immagine conservata: è stata modificata per prima

# draft
cleaners_similar_no_looks = Le immagini simili si riconoscono dal loro aspetto, che legge il plugin Indice, ed è disattivato: attivalo in Impostazioni, Plugin

# draft
cleaners_similar_none = nessuna immagine simile sotto { $root }

# draft
cleaners_similar_none_unread = { $count ->
        [one] nessuna immagine simile sotto { $root }; { $count } immagine non è leggibile
       *[other] nessuna immagine simile sotto { $root }; { $count } immagini non sono leggibili
    }

# draft
cleaners_similar_plain = { $count ->
        [one] { $count } immagine di un solo colore viene tralasciata: il suo aspetto non offre nulla da confrontare.
       *[other] { $count } immagini di un solo colore vengono tralasciate: il loro aspetto non offre nulla da confrontare.
    }

# draft
cleaners_similar_title = { $count ->
        [one] sposta { $count } immagine simile nel cestino
       *[other] sposta { $count } immagini simili nel cestino
    }

# draft
cleaners_similar_too_far = distance deve essere al massimo { $most }

# draft
cleaners_similar_unread = { $count ->
        [one] { $count } immagine non è leggibile e viene tralasciata.
       *[other] { $count } immagini non sono leggibili e vengono tralasciate.
    }

# draft
cleaners_similar_working = Ricerca di immagini simili in { $folder }

# draft
cleaners_stale_downloads = Trova i vecchi download da spostare nel cestino

# draft
cleaners_stale_downloads_description = I file nella tua cartella Scaricati, e nelle sue sottocartelle, non toccati da 90 giorni (o dai giorni indicati, di 24 ore ciascuno): né modificati, né creati, rinominati o spostati lì da allora, qualunque data riportino, spostati nel cestino (piano, da esaminare). Un download ancora in scrittura non viene mai preso

# draft
cleaners_stale_downloads_working = Ricerca di vecchi download in { $folder }

# draft
cleaners_stale_mark = { $days ->
        [one] Non toccato da { $days } giorno
       *[other] Non toccato da { $days } giorni
    }

# draft
cleaners_stale_no_days = older_than_days deve essere almeno 1

# draft
cleaners_stale_none = { $days ->
        [one] niente in { $folder } è più vecchio di un giorno
       *[other] niente in { $folder } è più vecchio di { $days } giorni
    }

# draft
cleaners_stale_note = { $days ->
        [one] I file in { $folder } non toccati da più di un giorno di 24 ore: né modificati, né creati, rinominati o spostati lì da allora, qualunque data riportino.
       *[other] I file in { $folder } non toccati da più di { $days } giorni di 24 ore ciascuno: né modificati, né creati, rinominati o spostati lì da allora, qualunque data riportino.
    }

# draft
cleaners_stale_title = { $count ->
        [one] sposta { $count } vecchio download nel cestino
       *[other] sposta { $count } vecchi download nel cestino
    }

# draft
cleaners_stale_unsure = { $count ->
        [one] { $count } file con una data nel futuro viene tralasciato.
       *[other] { $count } file con una data nel futuro vengono tralasciati.
    }

# draft
cleaners_under_way = { $task } è già in corso: ciò che trova sarà proposto per la revisione al termine
