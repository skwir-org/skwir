# Italian catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
notes_sync_add = Aggiungi cartella

# draft
notes_sync_agree = Le annotazioni di { $folder } sono le stesse qui e sulle tue altre macchine

# draft
notes_sync_agree_many = Le annotazioni di { $count } cartelle sono le stesse qui e sulle tue altre macchine

# draft
notes_sync_ask_first = Le annotazioni di { $folder } sono pronte per una prima sincronizzazione con le tue altre macchine

# draft
notes_sync_ask_waits = { $count ->
        [one] Un file in { $folder } ha perso annotazioni fuori da Skwir: rimuoverle anche dalle tue altre macchine?
       *[other] { $count } file in { $folder } hanno perso annotazioni fuori da Skwir: rimuoverle anche dalle tue altre macchine?
    }

# draft
notes_sync_automatic = Sincronizza automaticamente

# draft
notes_sync_automatic_description = Finché Skwir è aperto, le annotazioni cambiate su una macchina cambiano anche sulle altre.

# draft
notes_sync_automatic_more = Quello che cambi viene condiviso pochi secondi dopo, e quello che un’altra macchina ha cambiato viene applicato appena arriva il suo file, senza revisione: la cronologia elenca ogni sincronizzazione e può annullarla. Due cose aspettano che tu le riveda: la prima sincronizzazione di una cartella e le annotazioni scomparse fuori da Skwir.

# draft
notes_sync_automatic_synced = { $machines ->
        [0] Attiva. Ultima sincronizzazione alle { $time }; nessun’altra macchina lo ha ancora fatto.
        [one] Attiva. Ultima sincronizzazione alle { $time }, con un’altra macchina.
       *[other] Attiva. Ultima sincronizzazione alle { $time }, con altre { $machines } macchine.
    }

# draft
notes_sync_cancelled = interrotto prima della fine

# draft
notes_sync_carried_did = ciò che il tuo comando ha inviato è rimasto com’è

# draft
notes_sync_carried_will = lascia com’è ciò che il tuo comando ha inviato

# draft
notes_sync_carry_did = eseguito il tuo comando nella cartella di sincronizzazione

# draft
notes_sync_carry_will = esegui il tuo comando nella cartella di sincronizzazione

# draft
notes_sync_clear_did = rimosse le annotazioni di { $name }

# draft
notes_sync_clear_will = rimuovi le annotazioni di { $name }

# draft
notes_sync_command = Sincronizza annotazioni

# draft
notes_sync_command_description = Unisce le annotazioni di una cartella elencata in notes-sync.folders (per il suo `id`, o di ognuna) a quello che le altre macchine dicono dei suoi file nella cartella di sincronizzazione, mantenendo l’ultimo cambiamento di ogni annotazione: un piano che imposta le annotazioni dei file di qui che cambiano, poi scrive il file di annotazioni di questa macchina

# draft
notes_sync_command_failed = Il comando della cartella di sincronizzazione non è riuscito: { $reason }

# draft
notes_sync_command_setting = Comando da eseguire

# draft
notes_sync_command_setting_description = Eseguito nella cartella di sincronizzazione a ogni sincronizzazione, per uno strumento che non la segue da solo: git, rclone.

# draft
notes_sync_command_setting_more = Skwir scrive il file di questa macchina, esegue il comando, poi legge i file delle altre macchine; al massimo ogni due minuti durante la sincronizzazione automatica. La guida ha righe per git e per WebDAV. Skwir non conserva alcuna password: lo strumento usa le proprie.

# draft
notes_sync_decided = { $count ->
        [one] La valutazione o il commento di un file è stato cambiato qui e su un’altra macchina: viene mantenuto l’ultimo cambiamento.
       *[other] Le valutazioni o i commenti di { $count } file sono stati cambiati qui e su un’altra macchina: vengono mantenuti gli ultimi cambiamenti.
    }

# draft
notes_sync_file_gone = { $file } non c’è, anche se questa cartella è stata sincronizzata con esso: connetti il suo server o collega la sua unità. Per ricominciare da capo, togli la cartella dall’elenco e aggiungila di nuovo.

# draft
notes_sync_file_unread = non è stato possibile leggere { $file }: { $error }

# draft
notes_sync_file_unwritten = non è stato possibile scrivere { $file }: { $error }

# draft
notes_sync_file_wrong = { $file }: { $reason }

# draft
notes_sync_folder = Cartella

# draft
notes_sync_folder_description = La cartella di cui si sincronizzano le annotazioni dei file, compreso tutto ciò che contiene

# draft
notes_sync_folders = Cartelle sincronizzate

# draft
notes_sync_folders_description = Le cartelle i cui file hanno le stesse etichette, valutazioni e commenti sulle tue macchine.

# draft
notes_sync_folders_more = Ogni macchina ha una propria copia della cartella, dove preferisce: ad abbinarne due sono il loro nome e il percorso di un file al loro interno.

# draft
notes_sync_later = { $file } è stato scritto da una versione più recente di Skwir: aggiorna Skwir per sincronizzarlo

# draft
notes_sync_look = Rivedi

# draft
notes_sync_machine_description = Il nome che i file di questa macchina hanno nella cartella di sincronizzazione, creato una volta sola.

# draft
notes_sync_name = Nome su ogni macchina

# draft
notes_sync_name_description = Uguale su ogni macchina; se vuoto, il nome della cartella

# draft
notes_sync_name_shared = Più cartelle si chiamano { $name }: dai a ognuna il proprio nome, in Impostazioni › Etichette e annotazioni

# draft
notes_sync_name_wrong = { $name } non può essere il nome di un file su ogni sistema: dai a { $folder } un altro nome, in Impostazioni › Etichette e annotazioni

# draft
notes_sync_no_folder = Nessuna cartella { $id } è sincronizzata

# draft
notes_sync_no_header = non è un file di annotazioni di Skwir

# draft
notes_sync_no_place = Nessuna cartella di sincronizzazione è scelta: indicane una che le tue altre macchine raggiungono, in Impostazioni › Etichette e annotazioni

# draft
notes_sync_none = Nessuna cartella è sincronizzata: aggiungine una in Impostazioni › Etichette e annotazioni

# draft
notes_sync_not_brought = Il tuo comando non è stato eseguito prima: ciò che le altre macchine hanno cambiato dalla sua ultima esecuzione arriverà con una prossima sincronizzazione.

# draft
notes_sync_not_utf8 = non è testo UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_place = Cartella di sincronizzazione

# draft
notes_sync_place_description = Una cartella che tutte le tue macchine raggiungono, dove ognuna conserva le annotazioni dei suoi file.

# draft
notes_sync_place_gone = la cartella di sincronizzazione { $folder } non c’è: connetti il suo server o collega la sua unità, poi sincronizza di nuovo

# draft
notes_sync_place_more = Quella di uno strumento di sincronizzazione (Syncthing, Nextcloud, Dropbox), quella di un server aperta in Skwir, o una copia git. Ogni macchina vi scrive un proprio file, così due non scrivono mai lo stesso.

# draft
notes_sync_plugin_description = Le etichette, le valutazioni e i commenti delle tue cartelle, gli stessi su tutte le tue macchine, tramite una cartella che condividono: quella di uno strumento di sincronizzazione, quella di un server, una copia git

# draft
notes_sync_plugin_title = Annotazioni su più macchine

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
notes_sync_section = Su più macchine

# draft
notes_sync_set_already = { $name } aveva già le annotazioni sincronizzate

# draft
notes_sync_set_did = impostate le annotazioni di { $name }: { $notes }

# draft
notes_sync_set_will = imposta le annotazioni di { $name }: { $notes }

# draft
notes_sync_settle_did = condivise le annotazioni di { $folder } con le tue altre macchine

# draft
notes_sync_settle_will = condividi le annotazioni di { $folder } con le tue altre macchine

# draft
notes_sync_sync_now = Sincronizza ora

# draft
notes_sync_tags = Anche colori, etichette fissate e categorie

# draft
notes_sync_tags_description = Le tue etichette hanno gli stessi colori, le stesse fissate e le stesse categorie a una sola etichetta su ogni macchina.

# draft
notes_sync_tags_did = dati alle tue etichette i colori, il fissaggio e le categorie delle tue altre macchine

# draft
notes_sync_tags_more = Vanno nella cartella di sincronizzazione insieme alle annotazioni, mantenendo l’ultimo cambiamento di ognuno. Un dizionario di etichette messo in quella cartella e aggiunto su una macchina viene usato su tutte.

# draft
notes_sync_tags_tell_did = condivisi i colori, il fissaggio e le categorie delle tue etichette con le tue altre macchine

# draft
notes_sync_tags_tell_will = condividi i colori, il fissaggio e le categorie delle tue etichette con le tue altre macchine

# draft
notes_sync_tags_will = dai alle tue etichette i colori, il fissaggio e le categorie che hanno sulle tue altre macchine

# draft
notes_sync_task = Sincronizzazione delle annotazioni di { $folder }

# draft
notes_sync_task_many = Sincronizzazione delle annotazioni di { $count } cartelle

# draft
notes_sync_tell_did = rimosse dalle tue altre macchine le annotazioni che { $name } non ha più

# draft
notes_sync_tell_tags_did = tolte da { $name } le etichette { $tags } anche sulle tue altre macchine

# draft
notes_sync_tell_tags_will = togli da { $name } le etichette { $tags } anche sulle tue altre macchine

# draft
notes_sync_tell_will = rimuovi dalle tue altre macchine le annotazioni che { $name } non ha più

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
notes_sync_unsettle_did = mantenute le annotazioni di { $folder } com’erano qui

# draft
notes_sync_unsettle_will = mantieni le annotazioni di { $folder } com’erano qui

# draft
notes_sync_untag_did = tolte da { $name } le etichette { $tags }

# draft
notes_sync_untag_will = togli da { $name } le etichette { $tags }

# draft
notes_sync_untags_did = ridati alle tue etichette i colori, il fissaggio e le categorie che avevano qui

# draft
notes_sync_untags_will = ridai alle tue etichette i colori, il fissaggio e le categorie che avevano qui

# draft
notes_sync_untell_did = ridate a { $name } le sue annotazioni sulle tue altre macchine

# draft
notes_sync_untell_will = ridai a { $name } le sue annotazioni sulle tue altre macchine

# draft
notes_sync_waits = { $count ->
        [one] Un file ha perso annotazioni fuori da Skwir: premi Sincronizza ora per rivederlo.
       *[other] { $count } file hanno perso annotazioni fuori da Skwir: premi Sincronizza ora per rivederli.
    }

# draft
notes_sync_waits_first = { $folder } aspetta la sua prima sincronizzazione: premi Sincronizza ora per rivederla.

# draft
notes_sync_wrong_line = la riga { $line } non contiene le annotazioni di un file
