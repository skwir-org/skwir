# Italian catalog of skwir-plugin-index, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
index_background = Indicizza in background

# draft
index_background_always = Sempre, finché Skwir è aperto

# draft
index_background_description = Legge le cartelle indicizzate mentre non usi Skwir, così una ricerca per contenuto risponde dall’indice.

# draft
index_background_description_more = Se disattivato, i file vengono letti solo quando lo chiede una ricerca, o quando chiedi di indicizzarli subito.

# draft
index_background_idle = Durante l’inattività

# draft
index_background_off = Disattivato

# draft
index_build = Indicizza ora

# draft
index_build_description = Legge ora le cartelle indicizzate, o quella indicata, qualunque cosa dica l’impostazione dell’indicizzazione in background; in background, terminando a lavoro finito

# draft
index_build_not_indexed = { $folder } non è tra le cartelle indicizzate

# draft
index_folder_as_of = { $folder } · aggiornata al { $when }: { $read ->
        [one] { $read } file letto
       *[other] { $read } file letti
    }, { $unread ->
        [one] { $unread } non letto
       *[other] { $unread } non letti
    }

# draft
index_folder_checked = { $folder } · verificata il { $when }: { $read ->
        [one] { $read } file letto
       *[other] { $read } file letti
    }, { $unread ->
        [one] { $unread } non letto
       *[other] { $unread } non letti
    }

# draft
index_folder_excluded = { $folder } · non indicizzata: tenuta fuori dall’indice da un’esclusione, o da un file marcatore al suo interno

# draft
index_folder_full = { $folder } · non impara più, l’indice è pieno: { $read ->
        [one] { $read } file letto
       *[other] { $read } file letti
    }, { $unread ->
        [one] { $unread } non letto
       *[other] { $unread } non letti
    }

# draft
index_folder_gone = { $folder } · non trovata

# draft
index_folder_private = { $folder } · non indicizzata: è privata

# draft
index_folder_reading = { $folder } · lettura in corso, { $read ->
        [one] { $read } file letto
       *[other] { $read } file letti
    } finora

# draft
index_folder_remote = { $folder } · non indicizzata: su un server, i cui file vengono letti solo su richiesta

# draft
index_folder_unread = { $folder } · non ancora letta

# draft
index_folder_waits = { $folder } · in attesa: { $why }

# draft
index_folders = Cartelle indicizzate

# draft
index_folders_add = Aggiungi cartella…

# draft
index_folders_add_command = Indicizza una cartella

# draft
index_folders_add_command_description = Aggiunge una cartella a quelle lette per le ricerche per contenuto

# draft
index_folders_add_home = La tua cartella personale in sé non viene indicizzata: aggiungi le cartelle al suo interno i cui file cerchi per contenuto

# draft
index_folders_add_not_text = { $folder } non può essere indicizzata: le impostazioni non possono conservarne il nome, che non è testo

# draft
index_folders_add_within = { $folder } è già indicizzata, insieme a { $root }

# draft
index_folders_description_first = I loro file vengono letti una volta, per le ricerche per contenuto.

# draft
index_folders_description_more = Ciò che le esclusioni tengono fuori dall’indice viene tralasciato.

# draft
index_folders_list = Cartelle indicizzate

# draft
index_folders_list_description = Le cartelle indicizzate, come le elenca la pagina Indice: lo stato di ciascuna, e cosa fa l’indicizzazione in background

# draft
index_folders_name = Cartella

# draft
index_folders_note_off = L’indicizzazione in background è disattivata: i file vengono letti quando lo chiede una ricerca, o con «Indicizza ora» nella tavolozza dei comandi.

# draft
index_folders_note_on = Lette in background mentre non usi Skwir. Una ricerca per contenuto in queste cartelle risponde dall’indice.

# draft
index_folders_remove = Smetti di indicizzare una cartella

# draft
index_folders_remove_description = Toglie una cartella da quelle lette per le ricerche per contenuto, e scarta ciò che ne è stato letto

# draft
index_folders_state = Stato

# draft
index_forget = Dimentica l’indice

# draft
index_forget_description = Scarta ciò che è stato letto dalle cartelle indicizzate, o da quella indicata: viene riletto al prossimo passaggio

# draft
index_max_mb = Dimensione massima dei file letti

# draft
index_max_mb_description_first = In megabyte.

# draft
index_max_mb_description_more = Un file più grande non viene letto per l’indice; una ricerca lo legge quando cerca.

# draft
index_pause = Sospendi l’indicizzazione

# draft
index_pause_description = Smette di leggere file per l’indice in background fino alla ripresa

# draft
index_plugin_description = Le ricerche per contenuto trovano parole nei PDF e in qualsiasi file di testo; il testo letto dai file, conservato per le ricerche

# draft
index_plugin_title = Indice

# draft
index_resume = Riprendi l’indicizzazione

# draft
index_resume_description = Legge di nuovo i file per l’indice in background, come dice la sua impostazione

# draft
index_room_mb = Spazio per il testo letto

# draft
index_room_mb_description_first = In megabyte, nella cache.

# draft
index_room_mb_description_more = Oltre questo limite, il testo letto meno di recente viene scartato, e riletto quando serve.

# draft
index_roots_data = Le cartelle indicizzate: { $shape }

# draft
index_status = Stato dell’indice

# draft
index_status_description = Ogni cartella indicizzata: se il suo indice è verificato o a quando risale, i file letti e non letti, le cartelle tralasciate, e se è in corso di lettura

# draft
index_waits_battery = alimentazione a batteria

# draft
index_waits_busy = il computer è occupato

# draft
index_waits_input = stai usando la finestra

# draft
index_waits_memory = la memoria scarseggia

# draft
index_waits_no_idle = il desktop non indica quando sei assente

# draft
index_waits_off = l’indicizzazione è stata disattivata

# draft
index_waits_user = hai sospeso l’indicizzazione

# draft
index_while_closed = Anche quando Skwir è chiuso

# draft
index_while_closed_description = Legge le cartelle indicizzate qualche minuto dopo l’accesso, poi ogni ora, mentre la sessione è inattiva.

# draft
index_while_closed_description_more = Aggiunge una voce al gestore dei servizi del sistema, tolta alla disattivazione. Dove il desktop non indica quando sei assente, non viene letto nulla.

# draft
index_while_closed_failed = Non è stato possibile attivare l’indicizzazione quando Skwir è chiuso: { $error }
