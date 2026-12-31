# Italian catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
notes_sync_add = Aggiungi cartella

# draft
notes_sync_agree = Le annotazioni di { $folder } e quelle del suo file di annotazioni coincidono

# draft
notes_sync_agree_many = Le annotazioni di { $count } cartelle e quelle dei loro file di annotazioni coincidono

# draft
notes_sync_cancelled = interrotto prima della fine

# draft
notes_sync_changed_since = { $file } è cambiato da quando è stato letto: sincronizza di nuovo

# draft
notes_sync_command = Sincronizza annotazioni

# draft
notes_sync_command_description = Unisce le annotazioni di una cartella elencata in notes-sync.folders (per il suo `id`, o di ognuna) al suo file di annotazioni, contando i cambiamenti di ogni annotazione, rispetto all’ultima sincronizzazione di questa macchina: un piano che imposta le annotazioni dei file di qui che cambiano, poi scrive il file di annotazioni

# draft
notes_sync_decided_here = { $count ->
        [one] La valutazione o il commento di un file è stato cambiato qui e su un’altra macchina: viene mantenuta la versione di questa macchina.
       *[other] Le valutazioni o i commenti di { $count } file sono stati cambiati qui e su un’altra macchina: vengono mantenute le versioni di questa macchina.
    }

# draft
notes_sync_file = File di annotazioni

# draft
notes_sync_file_description = Il file che conserva le sue annotazioni, creato alla prima sincronizzazione: in una cartella che le tue altre macchine raggiungono

# draft
notes_sync_file_gone = { $file } non c’è, anche se questa cartella è stata sincronizzata con esso: connetti il suo server o collega la sua unità. Per ricominciare da capo, togli la cartella dall’elenco e aggiungila di nuovo.

# draft
notes_sync_file_shared = { $file } è il file di annotazioni di più cartelle: dai a ognuna il suo, in Impostazioni › Etichette e annotazioni

# draft
notes_sync_file_unread = non è stato possibile leggere { $file }: { $error }

# draft
notes_sync_file_wrong = { $file }: { $reason }

# draft
notes_sync_folder = Cartella

# draft
notes_sync_folder_description = La cartella di cui si conservano le annotazioni dei file, compreso tutto ciò che contiene

# draft
notes_sync_folder_gone = la cartella che contiene { $file } non c’è: connetti il suo server o collega la sua unità, poi sincronizza di nuovo

# draft
notes_sync_folders = Annotazioni conservate in un file

# draft
notes_sync_folders_description = Le etichette, le valutazioni e i commenti di ogni cartella, conservati in un file di annotazioni che anche le tue altre macchine raggiungono.

# draft
notes_sync_folders_more = Tienilo in una cartella condivisa da uno strumento di sincronizzazione, nella cartella di un server o in una copia git. La sincronizzazione lo unisce alle annotazioni dei file stessi, qui e su ogni macchina.

# draft
notes_sync_later = { $file } è stato scritto da una versione più recente di Skwir: aggiorna Skwir per sincronizzarlo

# draft
notes_sync_no_folder = Nessuna cartella { $id } ha le sue annotazioni in un file di annotazioni

# draft
notes_sync_no_header = non è un file di annotazioni di Skwir

# draft
notes_sync_none = Nessuna cartella ha le sue annotazioni conservate in un file di annotazioni: aggiungine una in Impostazioni › Etichette e annotazioni

# draft
notes_sync_not_utf8 = non è testo UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_plugin_description = Le etichette, le valutazioni e i commenti di una cartella conservati in un file di annotazioni dove scegli tu (una cartella sincronizzata, la cartella di un server, una copia git), uniti a quelli dei file quando sincronizzi

# draft
notes_sync_plugin_title = Annotazioni su più macchine

# draft
notes_sync_put_back_did = riportato { $file } com’era

# draft
notes_sync_put_back_will = riporta { $file } com’era

# draft
notes_sync_retag_did = date a { $name } le etichette { $tags }, e tolte { $gone }

# draft
notes_sync_retag_will = dai a { $name } le etichette { $tags }, e togli { $gone }

# draft
notes_sync_root_encrypted = { $folder } è su un’unità cifrata o in una cassaforte: un file di annotazioni conterrebbe in chiaro i nomi e le annotazioni dei suoi file

# draft
notes_sync_root_not_read = non è stato possibile leggere { $folder }: { $error }

# draft
notes_sync_root_private = { $folder } è privata: niente al suo interno viene letto

# draft
notes_sync_set_already = { $name } aveva già le annotazioni sincronizzate

# draft
notes_sync_set_did = impostate le annotazioni di { $name } come sincronizzate

# draft
notes_sync_set_will = imposta le annotazioni di { $name } come sincronizzate

# draft
notes_sync_sync_now = Sincronizza ora

# draft
notes_sync_task = Sincronizzazione delle annotazioni di { $folder }

# draft
notes_sync_task_many = Sincronizzazione delle annotazioni di { $count } cartelle

# draft
notes_sync_title = sincronizza le annotazioni di { $folder }

# draft
notes_sync_title_many = sincronizza le annotazioni di { $count } cartelle

# draft
notes_sync_unnamed = { $count ->
        [one] Un nome non è testo UTF-8: un file di annotazioni non può contenere le sue annotazioni.
       *[other] { $count } nomi non sono testo UTF-8: un file di annotazioni non può contenere le loro annotazioni.
    }

# draft
notes_sync_unread = { $count ->
        [one] Non è stato possibile leggere le annotazioni di un file: restano come sono.
       *[other] Non è stato possibile leggere le annotazioni di { $count } file: restano come sono.
    }

# draft
notes_sync_untag_did = tolte da { $name } le etichette { $tags }

# draft
notes_sync_untag_will = togli da { $name } le etichette { $tags }

# draft
notes_sync_write_did = conservate le annotazioni di { $folder } in { $file }

# draft
notes_sync_write_will = conserva le annotazioni di { $folder } in { $file }

# draft
notes_sync_wrong_line = la riga { $line } non contiene le annotazioni di un file
