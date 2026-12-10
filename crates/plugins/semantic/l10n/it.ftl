# Italian catalog of skwir-plugin-semantic, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
semantic_contents = Indicizza anche ciò che dicono i testi

# draft
semantic_contents_all = Tutto, fino a { $size }

# draft
semantic_contents_description_first = Le ricerche semantiche trovano i documenti anche per ciò che dice il loro testo.

# draft
semantic_contents_description_more = Attivarlo rilegge tutti i documenti. Ciò che dice ciascuno è conservato nella cache, nello spazio concesso all’indice semantico.

# draft
semantic_contents_first = I primi { $size }

# draft
semantic_contents_kib = Testo letto di ogni documento

# draft
semantic_contents_kib_description_first = Quanta parte del testo di ogni documento leggono le ricerche semantiche.

# draft
semantic_contents_kib_description_more = Leggere di più trova ciò che un documento lungo dice più avanti, e occupa più spazio. Una modifica rilegge tutti i documenti.

# draft
semantic_fell_back = Non è stato possibile ottenere la copia di Skwir ({ $error }): l’originale del modello viene scaricato da { $server }

# draft
semantic_fetch = Scarica il modello delle ricerche semantiche

# draft
semantic_fetch_button = Scarica

# draft
semantic_fetch_description = Scarica il modello di cui le ricerche semantiche (about:) hanno bisogno nella cartella dei dati di Skwir, dal server indicato da `semantic.source`: la copia di Skwir su { $offered } (`skwir`, l’impostazione predefinita; l’originale su { $original } dove non è possibile ottenerla), oppure il solo originale, ridotto qui (`original`). Ogni file viene verificato rispetto alla dimensione e all’hash registrati; nient’altro viene inviato o scaricato. Mostrato in Attività, con Annulla, finché il modello non è al suo posto; le ricerche semantiche rispondono dalla prossima lettura delle cartelle indicizzate (`index.build` le legge subito).

# draft
semantic_fetch_now = Scarica

# draft
semantic_fetch_removing = Il modello delle ricerche semantiche è in fase di rimozione: scaricalo quando la rimozione sarà terminata

# draft
semantic_fetch_stopped = Il download del modello delle ricerche semantiche è stato interrotto

# draft
semantic_fetched = Il modello è al suo posto: le ricerche semantiche rispondono una volta lette le cartelle indicizzate

# draft
semantic_fetching = Download del modello delle ricerche semantiche da { $server }

# draft
semantic_fetching_already = Il modello delle ricerche semantiche è già in fase di download

# draft
semantic_fetching_original = Download dell’originale del modello delle ricerche semantiche da { $server }

# draft
semantic_making = Riduzione del modello delle ricerche semantiche

# draft
semantic_model_absent = Non presente su questo computer: { $size } da { $server }, oppure, dove la copia di Skwir non è disponibile, il suo originale, { $original_size } da { $original }

# draft
semantic_model_absent_alone = Non presente su questo computer: { $size } da { $server }

# draft
semantic_model_absent_original = Non presente su questo computer: { $size } da { $server }, ridotto qui

# draft
semantic_model_fetching = Download in corso: Attività mostra a che punto è

# draft
semantic_model_in_place = Su questo computer

# draft
semantic_model_removing = Rimozione in corso

# draft
semantic_model_replaced = { $path } non contiene più il modello trovato da Skwir

# draft
semantic_model_rows_unread = impossibile leggerne le righe

# draft
semantic_model_unread = Impossibile leggere il modello: { $error }

# draft
semantic_models = Modello

# draft
semantic_models_description_first = Le ricerche semantiche hanno bisogno di questo modello su questo computer.

# draft
semantic_models_description_more = Viene scaricato una sola volta, quando lo chiedi, dal server scelto qui sotto: nient’altro viene inviato o scaricato.

# draft
semantic_models_list = Modello delle ricerche semantiche

# draft
semantic_models_list_description = Il modello di cui le ricerche semantiche (about:) hanno bisogno, come lo elenca la pagina Indice: il suo identificativo, il nome, lo stato (su questo computer, in download, assente, o perché non è stato possibile leggerlo) e se Scarica è proposto, dalla memoria

# draft
semantic_models_name = Modello

# draft
semantic_models_state = Stato

# draft
semantic_no_data_folder = Non c’è una cartella dei dati in cui mettere il modello

# draft
semantic_no_model = Nessun modello per trovare i file in base al significato: scaricalo

# draft
semantic_packs = Modello dell’indice semantico

# draft
semantic_packs_description_first = Le ricerche semantiche ne hanno bisogno su questo computer, dove legge il significato dei nomi e dei testi dei file.

# draft
semantic_packs_description_more = Viene scaricato una sola volta, quando lo chiedi, nella tua cartella dei dati: nient’altro viene inviato o scaricato.

# draft
semantic_packs_list = Modello delle ricerche semantiche su questo computer

# draft
semantic_packs_list_description = Il modello di cui le ricerche semantiche (about:) hanno bisogno, come lo elenca Impostazioni › IA, dalla memoria: il suo identificativo e il nome; se è su questo computer, che cosa fa, la sua dimensione in byte e di chi è la cartella in cui si trova (`place`: own, system o package); altrimenti il suo stato, e se Scarica è proposto

# draft
semantic_packs_name = Modello

# draft
semantic_packs_state = Dove si trova

# draft
semantic_plugin_description = Le ricerche semantiche (about:) trovano i file in base a ciò che dicono i loro nomi, in molte lingue: un indice del significato dei loro nomi, creato da un modello scaricato una sola volta

# draft
semantic_plugin_title = Indice semantico

# draft
semantic_question = Le ricerche semantiche hanno bisogno di un modello, { $size } da { $server }, oppure, dove la copia di Skwir non è disponibile, il suo originale, { $original_size } da { $original }: scaricarlo ora?

# draft
semantic_question_alone = Le ricerche semantiche hanno bisogno di un modello, { $size } da { $server }: scaricarlo ora?

# draft
semantic_question_original = Le ricerche semantiche hanno bisogno di un modello, { $size } da { $server }, ridotto qui: scaricarlo ora?

# draft
semantic_read_now = Leggile ora

# draft
semantic_remove = Rimuovi il modello delle ricerche semantiche

# draft
semantic_remove_asks = Rimuovere { $model } libera { $size } nella tua cartella dei dati: le ricerche semantiche non trovano nulla finché non viene scaricato di nuovo.

# draft
semantic_remove_description = Elimina dalla cartella dei dati di Skwir il modello di cui le ricerche semantiche (about:) hanno bisogno, tramite il suo identificativo come lo elenca `semantic.packs`: prima viene rilasciato, e le ricerche semantiche non trovano nulla finché non viene scaricato di nuovo (`semantic.fetch`). I vettori calcolati con esso restano nella cache, tenuti per quel modello: riutilizzati, e contati nello spazio dell’indice semantico (`semantic.mb`), una volta che viene scaricato di nuovo; la prima esecuzione di un altro modello li rimuove. Mai un modello installato dal sistema o da un pacchetto, né uno in fase di download

# draft
semantic_remove_fetching = Il modello delle ricerche semantiche è in fase di download: rimuovilo quando il download sarà terminato

# draft
semantic_remove_unknown = { $id } non è il modello trovato dalle ricerche semantiche

# draft
semantic_room_full = Spazio esaurito: i file non ancora indicizzati vengono lasciati fuori, e le ricerche semantiche ne percorrono le cartelle; aumenta lo spazio per indicizzarli.

# draft
semantic_room_mb = Spazio per l’indice semantico

# draft
semantic_room_mb_description_first = In megabyte, nella cache.

# draft
semantic_room_mb_description_more = Oltre questo limite, non si legge più nulla per l’indice finché non si libera spazio.

# draft
semantic_section = Indice semantico

# draft
semantic_similar_meaning = Per significato

# draft
semantic_source = Provenienza del modello

# draft
semantic_source_description_first = In entrambi i casi il modello è lo stesso, verificato file per file.

# draft
semantic_source_description_more = Dove la copia di Skwir non è disponibile, l’originale viene scaricato e ridotto qui.

# draft
semantic_source_original = L’originale, { $size } da { $server }, ridotto qui

# draft
semantic_source_skwir = La copia di Skwir, { $size } da { $server }
