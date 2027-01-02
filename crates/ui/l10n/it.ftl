# Italian catalog of skwir-ui, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
about_close = Chiudi

# draft
about_copied = Copiate la versione di Skwir e il sistema su cui gira

# draft
about_copy_details = Copia i dettagli

# draft
about_debug_build = { $version } (build di debug)

# draft
about_detail = { $label }: { $value }

# draft
about_display = Server grafico

# draft
about_display_forced = { $display }, scala { $scale }, GPUI_X11_SCALE_FACTOR={ $forced }

# draft
about_display_is = { $display }, scala { $scale }

# draft
about_graphics = Grafica

# draft
about_graphics_software = { $graphics } (disegnata dal processore)

# draft
about_language = Lingua

# draft
about_language_draft = { $languages } ({ $draft }: una bozza, non ancora completamente rivista); numeri { $numbers }, date { $dates }

# draft
about_language_is = { $languages }; numeri { $numbers }, date { $dates }

# draft
about_licences = Licenze

# draft
about_named = Informazioni su Skwir

# draft
about_source = Codice sorgente

# draft
about_summary = Un file manager aumentato, per persone e agenti.

# draft
about_system = Sistema

# draft
about_text = { $font } { $px } px ({ $pt } pt) { $source }; dimensioni: interfaccia { $interface }, file { $files }, lettura { $reading }, codice { $code }

# draft
about_text_from = da { $desktop }

# draft
about_text_label = Testo

# draft
about_text_own_size = Dimensione propria di Skwir

# draft
about_text_scaled = { $font } { $px } px ({ $pt } pt) { $source }, scala del testo { $scaling }; dimensioni: interfaccia { $interface }, file { $files }, lettura { $reading }, codice { $code }

# draft
about_version = Versione { $version } · { $licence }

# draft
about_website = Sito web

# draft
activity_actions = { $count ->
        [one] { $count } operazione
       *[other] { $count } operazioni
    }

# draft
activity_announced = { $title } · { $doing }

# draft
activity_announced_heard = Azione avviata: { $title }

# draft
activity_announced_waiting = { $what } · { $why }

# draft
activity_announced_waiting_heard = { $what } { $why }

# draft
activity_announced_waits_turn = { $what } · attende il suo turno

# draft
activity_at_left = { $percent } · { $left }

# draft
activity_cancel = Annulla

# draft
activity_cancel_all = Annulla tutto

# draft
activity_cancel_all_tip = { $count ->
        [1] Annulla 1 operazione
       *[other] Annulla tutte le { $count } operazioni
    }

# draft
activity_cancel_waiting = Annulla quelle in attesa

# draft
activity_card_getting_ready = Preparazione, { $amount }

# draft
activity_card_going_on = In prosecuzione, { $amount }

# draft
activity_card_paused = In pausa a { $amount }

# draft
activity_card_sending = { $sending }, { $amount }

# draft
activity_card_stopping = Interruzione a { $amount }

# draft
activity_dismiss = Ignora

# draft
activity_earlier = In precedenza

# draft
activity_earlier_count = In precedenza ({ $count })

# draft
activity_fold = Riduci nel piè di pagina

# draft
activity_fold_tip = Riduci Attività nel piè di pagina

# draft
activity_getting_ready = preparazione…

# draft
activity_getting_ready_opening = Preparazione…

# draft
activity_how_waiting = { $how } · { $count ->
        [one] { $count } in attesa
       *[other] { $count } in attesa
    }

# draft
activity_into = In { $folders }

# draft
activity_into_more = { $count ->
        [one] { $count } altra cartella
       *[other] { $count } altre cartelle
    }

# draft
activity_left_waiting = { $left } · { $count ->
        [one] { $count } in attesa
       *[other] { $count } in attesa
    }

# draft
activity_name = Attività

# draft
activity_next = { $what } · { $why }

# draft
activity_nothing_under_way = Niente in corso. Ciò che è stato fatto è nella cronologia delle modifiche annullabili.

# draft
activity_pause = Pausa

# draft
activity_pause_all = Metti tutto in pausa

# draft
activity_paused_at = in pausa a { $percent }

# draft
activity_paused_at_opening = In pausa a { $percent }

# draft
activity_percent = { $percent }%

# draft
activity_queue = { $at } di { $of }

# draft
activity_queue_how = { $queue } · { $how }

# draft
activity_resume = Riprendi

# draft
activity_resume_all = Riprendi tutto

# draft
activity_retry = Riprova

# draft
activity_spell_at = { $at } di { $of } · { $percent }

# draft
activity_spell_label = { $at ->
        [one] { $at } di { $of ->
            [one] { $of } operazione
           *[other] { $of } operazioni
        }
       *[other] { $at } di { $of ->
            [one] { $of } operazione
           *[other] { $of } operazioni
        }
    }

# draft
activity_stopped = Interrotta

# draft
activity_stopped_heading = Interrotte

# draft
activity_stopped_title = { $title }: interrotta

# draft
activity_stopping = interruzione…

# draft
activity_stopping_button = Interruzione…

# draft
activity_stopping_opening = Interruzione…

# draft
activity_strip_label = Attività: { $said }

# draft
activity_waiting_count = { $count ->
        [one] { $count } in attesa
       *[other] { $count } in attesa
    }

# draft
activity_waiting_heading = In attesa

# draft
activity_waiting_list = In attesa

# draft
activity_waiting_not_counted = In attesa · { $count ->
        [one] { $count } rapida
       *[other] { $count } rapide
    } non contate

# draft
activity_what_how = { $what } · { $how }

# draft
activity_what_queue_how = { $what } · { $queue } · { $how }

# draft
activity_working = in corso…

# draft
activity_working_opening = In corso…

# draft
address_a_to_z = Dalla A alla Z

# draft
address_a_to_z_said = dalla A alla Z

# draft
address_about = Informazioni su Skwir

# draft
address_above = Sopra { FORM($place, case: "definite") }

# draft
address_at_the_bottom = In basso

# draft
address_auto = Automatico

# draft
address_back_tip = Indietro · tieni premuto o clic destro per la cronologia

# draft
address_buttons = Pulsanti…

# draft
address_buttons_tip = Scegli i pulsanti accanto all’indirizzo: quali viste ne hanno uno e se Su si trova dopo Indietro e Avanti

# draft
address_caption_accessed = Indica se ogni tessera mostra sotto il nome quando è stata letta l’ultima volta

# draft
address_caption_created = Indica se ogni tessera mostra sotto il nome quando è stata creata

# draft
address_caption_deleted = Indica se ogni tessera mostra sotto il nome quando è stata eliminata

# draft
address_caption_dimensions = Indica se ogni tessera mostra sotto il nome le sue dimensioni

# draft
address_caption_duration = Indica se ogni tessera mostra sotto il nome la sua durata

# draft
address_caption_extension = Indica se ogni tessera mostra sotto il nome la sua estensione

# draft
address_caption_folder = Indica se ogni tessera mostra sotto il nome la sua cartella

# draft
address_caption_kind = Indica se ogni tessera mostra sotto il nome il suo genere

# draft
address_caption_matched = Se ogni riquadro dice sotto il nome dove vi sono state trovate le parole di una ricerca

# draft
address_caption_modified = Indica se ogni tessera mostra sotto il nome quando è stata modificata

# draft
address_caption_name = Indica se ogni tessera mostra il suo nome

# draft
address_caption_owner = Indica se ogni tessera mostra sotto il nome il suo proprietario

# draft
address_caption_rating = Indica se ogni tessera mostra sotto il nome la sua valutazione

# draft
address_caption_size = Indica se ogni tessera mostra sotto il nome la sua dimensione

# draft
address_caption_tags = Indica se ogni tessera mostra sotto il nome le sue etichette

# draft
address_caption_taken = Indica se ogni tessera mostra sotto il nome quando è stata scattata

# draft
address_caption_type = Indica se ogni tessera mostra sotto il nome il suo tipo

# draft
address_caption_vcs = Indica se ogni tessera mostra sotto il nome il suo stato in Git

# draft
address_changes_first = Prima le modifiche

# draft
address_changes_first_said = prima le modifiche

# draft
address_changes_last = Per ultime le modifiche

# draft
address_changes_last_said = per ultime le modifiche

# draft
address_collapse_all = Comprimi tutto

# draft
address_collapse_all_tip = Chiudi ogni cartella aperta sul posto

# draft
address_companions = File associati

# draft
address_companions_tip = Elenca anche i file che conservano accanto le note di un altro file (i file ._ di un Mac, i sidecar)

# draft
address_default_buttons = Pulsanti predefiniti

# draft
address_default_buttons_tip = Torna ai pulsanti con cui arriva Skwir

# draft
address_default_levels = Livelli predefiniti

# draft
address_default_size = Dimensione predefinita

# draft
address_direction = Direzione

# draft
address_earliest_pages = prime pagine

# draft
address_earliest_pages_first = Prime pagine per prime

# draft
address_edit_search = Modifica questa ricerca

# draft
address_fewer_levels = Meno livelli (o Ctrl e la rotellina)

# draft
address_folders_above = Cartelle sopra { FORM($folder, case: "definite") }

# draft
address_folders_first = Cartelle per prime

# draft
address_folders_first_tip = Elenca le cartelle prima dei file: in questa cartella se ricorda il suo ordinamento, altrimenti in ogni cartella; se disattivato, le ordina insieme

# draft
address_grid_pack_folders = Mostra affiancati i piccoli gruppi di cartelle

# draft
address_grid_pack_folders_tip = Lascia che i piccoli gruppi condividano una riga quando si raggruppa per cartella

# draft
address_hidden_go_tip = Dove vengono elencati i file e le cartelle nascosti, qualunque sia l’ordinamento: in questa cartella se ricorda il suo ordinamento, altrimenti in ogni cartella

# draft
address_forward_tip = Avanti · tieni premuto o clic destro per la cronologia

# draft
address_grid_fill = Riempi le miniature

# draft
address_grid_fill_tip = Ritaglia le miniature nella griglia per riempire il loro riquadro

# draft
address_group_by = Raggruppa per { $key }

# draft
address_group_by_menu = Raggruppa per

# draft
address_hidden_go_menu = Dove vanno i file nascosti

# draft
address_group_none = Nessuno

# draft
address_group_none_tip = Non raggruppare

# draft
address_group_same = Come l’ordinamento

# draft
address_group_same_tip = Raggruppa in base a ciò per cui i file sono ordinati, nella stessa direzione

# draft
address_hidden = File nascosti

# draft
address_hidden_tip = Mostra i file nascosti

# draft
address_highest = più alta

# draft
address_highest_first = Prima la più alta

# draft
address_in = Contenuto { GENDER($place) ->
        [masculine] { FORM($place, case: "di") }
        [feminine] { FORM($place, case: "di") }
       *[other] di { $place }
    }

# draft
address_larger = Più grande (o Ctrl e la rotellina)

# draft
address_largest = più grande

# draft
address_largest_first = Prima i più grandi

# draft
address_latest_pages = ultime pagine

# draft
address_latest_pages_first = Ultime pagine per prime

# draft
address_layout_member = File in un archivio

# draft
address_layout_preview = Anteprima

# draft
address_layout_split = Divisione

# draft
address_least_relevant = meno pertinenti

# draft
address_least_relevant_first = Prima i meno pertinenti

# draft
address_levels = Livelli

# draft
address_longest = più lunga

# draft
address_longest_first = Prima la più lunga

# draft
address_lowest = più bassa

# draft
address_lowest_first = Prima la più bassa

# draft
address_member_auto = Automatico: sotto i file dell’archivio quando l’anteprima è a destra, alla loro destra quando è in basso

# draft
address_more = Altro

# draft
address_more_levels = Più livelli (o Ctrl e la rotellina)

# draft
address_most_relevant = più pertinenti

# draft
address_most_relevant_first = Prima i più pertinenti

# draft
address_navigation_buttons = Pulsanti di navigazione

# draft
address_new_tab = Nuova scheda

# draft
address_new_window = Nuova finestra

# draft
address_newest = più recente

# draft
address_newest_first = Prima i più recenti

# draft
address_oldest = meno recente

# draft
address_oldest_first = Prima i meno recenti

# draft
address_on_the_right = A destra

# draft
address_one_above = Uno sopra l’altro

# draft
address_palette = Tavolozza dei comandi…

# draft
address_palette_tip = Tavolozza dei comandi

# draft
address_panel_pin = Aggancia il pannello accanto ai file

# draft
address_panes_auto = Automatico: uno sopra l’altro quando la finestra è più alta che larga, altrimenti affiancati

# draft
address_path = Percorso

# draft
address_preview = Anteprima

# draft
address_preview_auto = Automatico: in basso quando la finestra è più alta che larga, altrimenti a destra

# draft
address_preview_floats = Anteprima sopra i file

# draft
address_properties = Proprietà

# draft
address_quick_filters = Filtri rapidi

# draft
address_quick_filters_tip = Offre sopra i file di questo riquadro i generi, gli anni e le etichette, ciascuno con il numero di file, per mostrare solo quelli finché non vengono tolti

# draft
address_quit = Esci

# draft
address_quit_tip = Esci da Skwir

# draft
address_redo = Ripeti

# draft
address_redo_plan = Ripeti { $plan }

# draft
address_remember_folder = Ricorda per questa cartella

# draft
address_remember_folder_dialog_tip = Mostra questa cartella nell’ordine impostato sopra ovunque la mostri una finestra che risponde alla finestra di dialogo di un altro programma, qualunque cosa ricordino le tue finestre, in questa vista in cui il riquadro mostra l’elenco o la griglia, a prescindere da quella del riquadro; se disattivato, prende quella del riquadro

# draft
address_remember_folder_tip = Mostra questa cartella nell’ordine impostato sopra ovunque la mostrino le tue finestre, in questa vista in cui il riquadro mostra l’elenco o la griglia, a prescindere da quella del riquadro; se disattivato, prende quella del riquadro

# draft
address_remember_place = Ricorda per questa posizione

# draft
address_remember_place_dialog_tip = Mostra questa posizione nell’ordine impostato sopra ovunque la mostri una finestra che risponde alla finestra di dialogo di un altro programma, qualunque cosa ricordino le tue finestre, in questa vista in cui il riquadro mostra l’elenco o la griglia, a prescindere da quella del riquadro; se disattivato, prende quella del riquadro

# draft
address_remember_place_tip = Mostra questa posizione nell’ordine impostato sopra ovunque la mostrino le tue finestre, in questa vista in cui il riquadro mostra l’elenco o la griglia, a prescindere da quella del riquadro; se disattivato, prende quella del riquadro

# draft
address_remember_search_tip = L’ordine di una ricerca non viene ricordato: i suoi termini sono ciò che la definisce

# draft
address_remove_kept = Rimuovi dalla barra laterale

# draft
address_search_folder = Cerca in questa cartella e nelle sue sottocartelle

# draft
address_search_place = Cerca { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] in { $place }
    }

# draft
address_settings = Impostazioni…

# draft
address_settings_tip = Impostazioni

# draft
address_shortcuts = Scorciatoie…

# draft
address_shortcuts_tip = Scorciatoie qui

# draft
address_shortest = più breve

# draft
address_shortest_first = Prima la più breve

# draft
address_side_by_side = Affiancati

# draft
address_sidebar = Barra laterale

# draft
address_sidebar_floats = Barra laterale sopra i file

# draft
address_sidebar_pin = Aggancia la barra laterale accanto ai file

# draft
address_size = Dimensione

# draft
address_smaller = Più piccolo (o Ctrl e la rotellina)

# draft
address_smallest = più piccolo

# draft
address_smallest_first = Prima i più piccoli

# draft
address_sort_by = Ordina per { $key }

# draft
address_sort_by_menu = Ordina per

# draft
address_sort_said = { $key }, { $direction }

# draft
address_split = Dividi

# draft
address_terminal = Terminale

# draft
address_timeline = Linea del tempo

# draft
address_timeline_tip = Mostra sotto i file di questo riquadro quando sono cambiati, una barra per ogni giorno, settimana, mese o anno; premendo una barra si mostrano solo i suoi file

# draft
address_under_names_menu = Sotto i nomi

# draft
address_under_names_none = Nessuno

# draft
address_under_names_shown = { $captions }

# draft
address_undo = Annulla

# draft
address_undo_history = Cronologia delle modifiche…

# draft
address_undo_history_tip = Cronologia delle modifiche

# draft
address_undo_once_ended = Annulla { $plan } (al termine)

# draft
address_undo_plan = Annulla { $plan }

# draft
address_up_button = Su

# draft
address_up_button_tip = Se Su si trova dopo Indietro e Avanti: va alla cartella che contiene questa, come fa Alt+Su

# draft
address_up_tip = Su di un livello

# draft
address_view_button_tip = Se la vista { $view } ha un pulsante

# draft
address_view_buttons = Pulsanti delle viste

# draft
address_view_buttons_tip = Se le viste hanno pulsanti accanto all’indirizzo; se disattivato, un solo pulsante, la vista mostrata, apre il menu Vista

# draft
address_view_menu = Ordinamento, file nascosti e zoom

# draft
address_view_menu_of = Vista { $view }, ordinamento, file nascosti e zoom

# draft
address_view_menu_views = Viste, ordinamento, file nascosti e zoom

# draft
address_views = Viste

# draft
address_z_to_a = Dalla Z alla A

# draft
address_z_to_a_said = dalla Z alla A

# draft
address_zoom_default = Predefinito

# draft
bytes_forward_only = La vista esadecimale cerca solo in avanti

# draft
bytes_no_view = nessuna vista dei byte

# draft
bytes_offset_refused = Inserisci un offset decimale o esadecimale

# draft
choose_choices = Scelte

# draft
choose_empty = Niente da scegliere

# draft
choose_needs = { $command } richiede delle scelte o un’origine

# draft
choose_nothing = niente da scegliere

# draft
choose_placeholder = Digita per filtrare

# draft
choose_unreadable = scelte illeggibili

# draft
chooser_accept_folder = Seleziona

# draft
chooser_accept_folders = { $count ->
        [one] Seleziona { $count } cartella
       *[other] Seleziona { $count } cartelle
    }

# draft
chooser_accept_open = Apri

# draft
chooser_accept_open_files = { $count ->
        [one] Apri { $count } file
       *[other] Apri { $count } file
    }

# draft
chooser_accept_save = Salva

# draft
chooser_accept_save_files = { $count ->
        [one] Salva { $count } file
       *[other] Salva { $count } file
    }

# draft
chooser_all_files = Tutti i file

# draft
chooser_cancel = Annulla

# draft
chooser_choose_file = Scegli prima un file

# draft
chooser_choose_folder = Scegli prima una cartella

# draft
chooser_filter = File mostrati

# draft
chooser_folder_forgotten = { $folder } tolta da Cartelle recenti

# draft
chooser_folder_put_back = { $folder } rimessa in Cartelle recenti

# draft
chooser_folder_taken = In { $folder } c’è una cartella chiamata { $name }: scegli un’altra cartella in cui salvare

# draft
chooser_folders_cleared = Cartelle recenti svuotate

# draft
chooser_folders_put_back = Cartelle recenti rimesse

# draft
chooser_name = Nome

# draft
chooser_name_placeholder = Nome del file

# draft
chooser_no_folder = Non esiste la cartella { $folder }

# draft
chooser_no_window_folder = Nessuna delle tue finestre mostra una cartella in cui andare

# draft
chooser_not_given = Impossibile scegliere i file { GENDER($place) ->
        [masculine] { FORM($place, case: "di") }
        [feminine] { FORM($place, case: "di") }
       *[other] di { $place }
    }

# draft
chooser_replace = Sostituire { $name }? In { $folder } c’è già un file con questo nome.

# draft
chooser_replace_several = { $count ->
        [one] Sostituire il file con lo stesso nome già presente in { $folder }?
       *[other] Sostituire i { $count } file con gli stessi nomi già presenti in { $folder }?
    }

# draft
chooser_save_in_folder = Vai a una cartella in cui salvare

# draft
chooser_title_folder = Scegli una cartella

# draft
chooser_title_open = Apri

# draft
chooser_title_save = Salva

# draft
chooser_type_name = Digita un nome con cui salvare

# draft
clashes_cancel = Annulla

# draft
clashes_copy = Copia

# draft
clashes_files_and_folders_for_all = File e cartelle, per tutti

# draft
clashes_files_for_all = File, per tutti

# draft
clashes_folders_for_all = Cartelle, per tutte

# draft
clashes_folders_onto_folders_for_all = Cartelle su cartelle, per tutte

# draft
clashes_for_good = { $folder } si trova in una cartella di rete, che non ha un cestino: ciò che viene sostituito lì viene eliminato definitivamente.

# draft
clashes_keep_both = Mantieni entrambi


# draft
clashes_kept_as = → { $name }

# draft
clashes_kept_as_field = →

# draft
clashes_keys_naming = ↑↓ una riga, ←→ la sua scelta, F2 il nome mantenuto · Invio prosegue, Esc annulla

# draft
clashes_link = Collega

# draft
clashes_merge = Unisci

# draft
clashes_more_waiting = { $count ->
        [one] { $count } altra in attesa
       *[other] { $count } altre in attesa
    }

# draft
clashes_move = Sposta

# draft
clashes_name_label = Mantenuto come

# draft
clashes_name_taken = { $name } è già in uso lì

# draft
clashes_named = Nomi già in uso

# draft
clashes_nothing_copied = Non viene copiato nulla finché non scegli.

# draft
clashes_nothing_linked = Non viene collegato nulla finché non scegli.

# draft
clashes_nothing_moved = Non viene spostato nulla finché non scegli.

# draft
clashes_replace = Sostituisci

# draft
clashes_replace_if_newer = Sostituisci se più recente

# draft
clashes_side_file = file

# draft
clashes_side_file_at = file, { $time }

# draft
clashes_side_folder = cartella

# draft
clashes_side_folder_at = cartella, { $time }

# draft
clashes_side_size = { $size }

# draft
clashes_side_size_at = { $size }, { $time }

# draft
clashes_sides = Il tuo: { $yours } — Lì: { $theirs }

# draft
clashes_sides_theirs_newer = Il tuo: { $yours } — Lì: { $theirs } · più recente

# draft
clashes_sides_yours_newer = Il tuo: { $yours } · più recente — Lì: { $theirs }

# draft
clashes_skip = Salta

# draft
clashes_title = { $count ->
        [one] { $count } nome già presente in { $folder }
       *[other] { $count } nomi già presenti in { $folder }
    }

# draft
clipboard_unread = Non è stato possibile leggere gli appunti: riprova

# draft
clipboard_all_gone = Gli elementi copiati non esistono più

# draft
clipboard_nothing_to_paste = Niente da incollare

# draft
clipboard_some_gone = { $count ->
        [one] { $count } elemento copiato non esiste più
       *[other] { $count } elementi copiati non esistono più
    }

# draft
clipboard_unreachable = { $count ->
        [one] Gli appunti contengono { $count } elemento { $scheme } che Skwir non può raggiungere
       *[other] Gli appunti contengono { $count } elementi { $scheme } che Skwir non può raggiungere
    }

# draft
clipboard_unreachable_remote = { $count ->
        [one] Gli appunti contengono { $count } elemento remoto che Skwir non può raggiungere
       *[other] Gli appunti contengono { $count } elementi remoti che Skwir non può raggiungere
    }

# draft
code_preview_folded = … { $count ->
        [one] { $count } riga
       *[other] { $count } righe
    }

# draft
commands_about = Informazioni su Skwir

# draft
commands_about_description = Mostra la versione e la licenza di Skwir e il sistema su cui gira

# draft
commands_accept = Conferma

# draft
commands_accept_description = Rispondi sì alla domanda posta

# draft
commands_activity = Attività

# draft
commands_activity_cancel_all = Annulla tutte le operazioni

# draft
commands_activity_cancel_all_description = Annulla ogni operazione in corso e ogni operazione in attesa del suo turno: ciò che ciascuna ha fatto resta, annullabile, e ciò che ha lasciato a metà viene ripristinato

# draft
commands_activity_description = Apri Attività sopra la sua striscia nel piè di pagina, con la tastiera, oppure riducila quando ha la tastiera: ciò che è in corso, con Pausa e Annulla, ciò che è in attesa e ciò che è terminato in questa sessione e che la cronologia delle modifiche non conserva (ciò che è fallito, è stato annullato o non si può annullare, e le risposte che non sono di alcuna operazione), con Riprova o Annulla. Resta aperta finché non viene ridotta e si apre da sola quando un’operazione richiesta nella finestra dura a lungo (Apri Attività dopo, 1,5 s per impostazione predefinita) (ADR-114)

# draft
commands_activity_earlier = Mostra In precedenza in Attività

# draft
commands_activity_earlier_description = Espandi In precedenza in fondo ad Attività, oppure riducilo di nuovo: ciò che è terminato in questa sessione e che la cronologia delle modifiche non conserva

# draft
commands_activity_pause_all = Metti in pausa tutte le operazioni

# draft
commands_activity_pause_all_description = Metti in pausa ogni operazione in corso, oppure riprendile tutte quando ognuna è in pausa; ciò che è in attesa resta in attesa

# draft
commands_agent_copies = per un agente, { $command } copia tramite ui.preview_copy, che prima chiede all’utente

# draft
commands_agent_follows_label = per un agente, { $command } segue un collegamento tramite la sua destinazione (`link`), non tramite un’etichetta digitata

# draft
commands_agent_opens_address = per un agente, { $command } apre un indirizzo tramite ui.open_url, che prima chiede all’utente

# draft
commands_ask = Chiedi una riga di testo

# draft
commands_ask_description = Chiedi all’utente una riga di testo ed esegui un comando con essa

# draft
commands_choose = Chiedi una scelta

# draft
commands_choose_description = Chiedi all’utente di scegliere tra delle scelte, date o elencate da un comando, ed esegui quella scelta

# draft
commands_choose_option = Cambia l’opzione

# draft
commands_choose_option_description = Cambia l’opzione della scelta (Usa sempre per…)

# draft
commands_chooser_accept = Rispondi alla finestra di dialogo

# draft
commands_chooser_accept_description = In una finestra che risponde alla finestra di dialogo Apri o Salva di un altro programma: scegli ciò che è selezionato, oppure il nome digitato nella cartella mostrata, come richiesto dal programma

# draft
commands_chooser_cancel = Annulla la finestra di dialogo

# draft
commands_chooser_cancel_description = In una finestra che risponde alla finestra di dialogo Apri o Salva di un altro programma: non scegliere nulla e chiudi la finestra

# draft
commands_chooser_choice = Imposta una scelta della finestra di dialogo

# draft
commands_chooser_choice_description = In una finestra che risponde alla finestra di dialogo di un altro programma: imposta la sua scelta `id` su `value`, true o false per un interruttore, l’id di un’opzione per un elenco

# draft
commands_chooser_clear_folders = Svuota Cartelle recenti

# draft
commands_chooser_filter = Mostra i file di un filtro

# draft
commands_chooser_filter_description = In una finestra che risponde alla finestra di dialogo di un altro programma: mostra i file del filtro `index` del programma (da 0), oppure tutti i file senza di esso

# draft
commands_chooser_forget_folders = Dimentica dove ha scelto il programma

# draft
commands_chooser_forget_folders_description = In una finestra che risponde alla finestra di dialogo di un altro programma: togli `folder` dalle cartelle in cui quel programma ha scelto per ultimo, oppure tutte senza di esso (se non ne resta nessuna, la sua prossima finestra di dialogo parte come quella di un programma che non ha mai scelto da nessuna parte); con `restore`, rimetti le cartelle date, la più recente per prima, e quando ha scelto l’ultima volta (`used`), come fa l’annullamento della rimozione di `folder` (o di tutte), la cui ripetizione la toglie di nuovo; `undo` dice che è un annullamento, detto con la ripetizione

# draft
commands_chooser_last_window = Vai alla cartella dell’ultima finestra

# draft
commands_chooser_last_window_description = In una finestra che risponde alla finestra di dialogo Apri o Salva di un altro programma: vai alla cartella della finestra usata per ultima, la prima delle Schede di Skwir nella barra laterale; Indietro torna dov’era

# draft
commands_close_window = Chiudi finestra

# draft
commands_close_window_description = Chiudi questa finestra e le sue schede, che Riapri scheda chiusa ripristina; l’ultima finestra si chiude come fa il suo pulsante di chiusura, e ciò che è in corso prosegue senza di essa

# draft
commands_columns = Mostra o nascondi una colonna

# draft
commands_columns_description = Mostra o nascondi una delle colonne di dettaglio dell’elenco

# draft
commands_columns_reset = Reimposta le larghezze delle colonne

# draft
commands_columns_reset_description = Dai alle colonne di dettaglio dell’elenco, e a quelle della vista Colonne, le loro larghezze predefinite

# draft
commands_compare_copied = Confronta con il copiato

# draft
commands_compare_copied_description = Indica se gli appunti contengono un testo (un checksum fornito da una pagina di download, una sua parola o tutto), ignorando maiuscole e minuscole

# draft
commands_contents_pin = Anteprima: mantieni aperto il contenuto

# draft
commands_contents_pin_description = Mantieni aperto il contenuto accanto a ciò che si legge, con il contenuto ristretto, oppure lascia che la scelta di una parte lo chiuda

# draft
commands_context_menu = Apri il menu

# draft
commands_context_menu_description = Apri il menu della selezione, oppure della cartella mostrata

# draft
commands_copy_other = Copia nell’altro riquadro

# draft
commands_copy_other_description = Copia la selezione in ciò che mostra l’altro riquadro

# draft
commands_copy_text = Copia

# draft
commands_copy_text_description = Metti un testo negli appunti

# draft
commands_create_here = Nuovo qui…

# draft
commands_create_here_description = Crea ciò che crea la posizione (un’etichetta nella cartella di un’etichetta)

# draft
commands_cursor = Sposta il cursore

# draft
commands_cursor_description = Sposta il cursore dell’elenco dei file (`to`), e con esso la selezione come indica `step`

# draft
commands_cursor_extend_to = { $to ->
        [up] Estendi la selezione in alto
        [down] Estendi la selezione in basso
        [left] Estendi la selezione a sinistra
        [right] Estendi la selezione a destra
        [page_up] Estendi la selezione di una pagina in su
        [page_down] Estendi la selezione di una pagina in giù
        [half_page_up] Estendi la selezione di mezza pagina in su
        [half_page_down] Estendi la selezione di mezza pagina in giù
        [home] Estendi la selezione al primo elemento
        [end] Estendi la selezione all’ultimo elemento
        [here] Estendi la selezione all’elemento sotto il cursore
        [previous] Estendi la selezione all’elemento precedente
       *[next] Estendi la selezione all’elemento successivo
    }

# draft
commands_cursor_family_extend = Estendi la selezione

# draft
commands_cursor_family_extend_paged = Estendi la selezione di una pagina in su o in giù

# draft
commands_cursor_family_go = Vai

# draft
commands_cursor_family_go_paged = Vai una pagina in su o in giù

# draft
commands_cursor_family_move = Sposta il cursore

# draft
commands_cursor_family_move_paged = Sposta il cursore di una pagina in su o in giù

# draft
commands_cursor_family_select = Seleziona

# draft
commands_cursor_family_select_paged = Seleziona una pagina in su o in giù

# draft
commands_cursor_go_to = { $to ->
        [up] Vai in alto
        [down] Vai in basso
        [left] Vai a sinistra
        [right] Vai a destra
        [page_up] Vai una pagina in su
        [page_down] Vai una pagina in giù
        [half_page_up] Vai di mezza pagina in su
        [half_page_down] Vai di mezza pagina in giù
        [home] Vai al primo elemento
        [end] Vai all’ultimo elemento
        [here] Vai all’elemento sotto il cursore
        [previous] Vai all’elemento precedente
       *[next] Vai all’elemento successivo
    }

# draft
commands_cursor_move_to = { $to ->
        [up] Sposta il cursore in alto
        [down] Sposta il cursore in basso
        [left] Sposta il cursore a sinistra
        [right] Sposta il cursore a destra
        [page_up] Sposta il cursore di una pagina in su
        [page_down] Sposta il cursore di una pagina in giù
        [half_page_up] Sposta il cursore di mezza pagina in su
        [half_page_down] Sposta il cursore di mezza pagina in giù
        [home] Sposta il cursore al primo elemento
        [end] Sposta il cursore all’ultimo elemento
        [here] Sposta il cursore all’elemento sotto il cursore
        [previous] Sposta il cursore all’elemento precedente
       *[next] Sposta il cursore all’elemento successivo
    }

# draft
commands_cursor_pick = Scegli o rilascia

# draft
commands_cursor_pick_description = Scegli o rilascia l’elemento sotto il cursore, come il segno di yazi, poi passa al successivo

# draft
commands_cursor_select_to = { $to ->
        [up] Seleziona in alto
        [down] Seleziona in basso
        [left] Seleziona a sinistra
        [right] Seleziona a destra
        [page_up] Seleziona una pagina in su
        [page_down] Seleziona una pagina in giù
        [half_page_up] Seleziona mezza pagina in su
        [half_page_down] Seleziona mezza pagina in giù
        [home] Seleziona fino al primo elemento
        [end] Seleziona fino all’ultimo elemento
        [here] Seleziona solo l’elemento sotto il cursore
        [previous] Seleziona fino all’elemento precedente
       *[next] Seleziona fino all’elemento successivo
    }

# draft
commands_cursor_toggle = Seleziona o deseleziona

# draft
commands_cursor_toggle_description = Seleziona o deseleziona l’elemento sotto il cursore

# draft
commands_dismiss = Annulla

# draft
commands_dismiss_description = Rispondi no alla domanda posta

# draft
commands_dismiss_floating_panel = Chiudi il pannello sopra i file

# draft
commands_dismiss_floating_panel_description = Chiudi la barra laterale, oppure il pannello dell’anteprima, quando si trova sopra i file, e riporta la tastiera al riquadro attivo

# draft
commands_family_preview_page = Anteprima: cambia pagina

# draft
commands_family_preview_zoom = Anteprima: zoom

# draft
commands_family_text_size = Dimensione del testo

# draft
commands_family_zoom = Zoom

# draft
commands_field_complete = Accetta ciò che offre il campo

# draft
commands_field_complete_description = Tra ciò che il campo in cui si scrive offre man mano (un segnaposto iniziato, un segno), sposta l’evidenziazione di `step`, prende la voce indicata da `group` e `item`, oppure quella evidenziata: sostituisce la parte digitata (ADR-137)

# draft
commands_field_edit = Modifica il testo del campo

# draft
commands_field_edit_description = Fa al testo del campo che ha la tastiera ciò che fa una riga del suo menu (`edit`: undo, redo, cut, copy, paste, delete, select_all), come fanno i suoi tasti

# draft
commands_field_reference = Ciò che accetta il campo

# draft
commands_field_reference_description = Mostra sotto il campo in cui si scrive ciò che accetta: segnaposto, termini o segni, ciascuno con il suo significato e ciò che produce qui; una riga scelta viene scritta dove si trova il cursore (ADR-137). Quando è mostrato, F1 mostra i tasti della posizione. Il campo indirizzo lo dice nella sua scheda; `field` (il suo `?`) lo attiva e lo disattiva

# draft
commands_file_chooser_list = Cosa risponde alle finestre Apri e Salva

# draft
commands_file_chooser_list_description = Cosa risponde alle finestre Apri e Salva di altri programmi, come lo elenca Impostazioni: i backend del portale del desktop installati per esse, ciascuno con il `dialogs.choose` che lo sceglie, e quello indicato dalla configurazione. Risponde dalla memoria

# draft
commands_file_chooser_put_back = Ripristina ciò che rispondeva alle finestre Apri e Salva

# draft
commands_file_chooser_put_back_description = Ripristina la configurazione del portale dell’utente com’era prima della scelta `done` (ciò che esegue Annulla di `dialogs.choose`, dalla sua notifica), solo finché il file contiene ciò che quella scelta ha scritto

# draft
commands_file_chooser_set = Scegli cosa risponde alle finestre Apri e Salva

# draft
commands_file_chooser_set_description = Indica `portal` (un backend del portale del desktop, dal nome del suo file .portal; vuoto per nessuno) per le finestre Apri e Salva di altri programmi nella configurazione del portale dell’utente, lasciando le altre righe; ha effetto al riavvio del portale. La notifica offre Annulla

# draft
commands_filter = Filtra…

# draft
commands_filter_description = Filtra la cartella mostrata dal campo indirizzo mentre scrivi, escluse le sottocartelle, partendo da `text` se indicato; ciò che si scrive lì viene cercato solo nella cartella

# draft
commands_find = Trova un nome…

# draft
commands_find_description = Trova un nome nel riquadro mentre lo si scrive, dopo il cursore o prima

# draft
commands_find_next = Trova il nome successivo

# draft
commands_find_next_description = Ripete la ricerca dell’ultimo nome cercato, dopo il cursore (o prima)

# draft
commands_focus_address = Attiva la barra degli indirizzi

# draft
commands_focus_address_description = Modifica il percorso del riquadro attivo

# draft
commands_focus_next_part = Attiva la parte successiva della finestra

# draft
commands_focus_next_part_description = Dà la tastiera alla parte successiva della finestra mostrata: la barra laterale, i file, l’anteprima

# draft
commands_focus_other_pane = Attiva l’altro riquadro

# draft
commands_focus_other_pane_description = Dà la tastiera all’altro riquadro della vista divisa

# draft
commands_focus_pane = Attiva l’elenco dei file

# draft
commands_focus_pane_description = Dà la tastiera al riquadro attivo

# draft
commands_focus_player = Attiva il lettore

# draft
commands_focus_player_description = Dà la tastiera al lettore fissato, altrimenti a quello dell’anteprima; dal lettore, torna ai file

# draft
commands_focus_preview = Attiva l’anteprima

# draft
commands_focus_preview_description = Dà la tastiera all’anteprima, accendendola se è spenta; dall’anteprima, torna ai file

# draft
commands_focus_sidebar = Attiva la barra laterale

# draft
commands_focus_sidebar_description = Dà la tastiera alla barra laterale

# draft
commands_focus_timeline = Attiva la linea temporale

# draft
commands_focus_timeline_description = Dà la tastiera alla linea temporale, aprendola se è chiusa; dalla linea temporale, torna ai file

# draft
commands_folders_hide = Nascondi da Cartelle

# draft
commands_form_complete = Completa la cartella

# draft
commands_form_complete_description = Completa la cartella digitata in Salva come di una finestra: la cartella evidenziata nell’elenco, altrimenti l’inizio che le cartelle da completare hanno in comune, altrimenti la prima di esse; il nome resta invariato

# draft
commands_form_up = Cartella superiore

# draft
commands_form_up_description = In Salva come di una finestra, la cartella sopra quella digitata; il nome resta invariato

# draft
commands_full_width = Attiva o disattiva la lettura a tutta larghezza

# draft
commands_full_width_description = Legge il testo su tutta la larghezza del pannello

# draft
commands_fullscreen_controls = Schermo intero: controlli

# draft
commands_fullscreen_controls_description = Mostra o nasconde la barra sopra l’anteprima a schermo intero

# draft
commands_fullscreen_step = Schermo intero: successivo

# draft
commands_fullscreen_step_description = A schermo intero, mostra l’immagine successiva o precedente del riquadro, oppure gira la pagina

# draft
commands_give_other = Invia all’altro riquadro…

# draft
commands_give_other_description = Chiede cosa fare della selezione in ciò che mostra l’altro riquadro, come fa un trascinamento: spostarla, copiarla o collegarla lì, oppure ciò che offre un plugin (estrarre un archivio)

# draft
commands_grammar_choose = Scegli la grammatica di un linguaggio

# draft
commands_grammar_choose_description = Colora `language` (il suo nome in minuscolo) con `grammar`: auto (come dice Automatico), bat, plain, oppure dove è stata trovata la sua grammatica tree-sitter (skwir, tree-sitter, zed, helix, neovim, system, emacs)

# draft
commands_grammar_folders = Dove sono state cercate le grammatiche

# draft
commands_grammar_folders_description = Dove sono state cercate le grammatiche tree-sitter all’ultima ricerca: ciò che è quasi stato trovato, ciascuno con cosa fare, poi ogni cartella letta e i linguaggi che conteneva

# draft
commands_grid_caption = Mostra o nascondi una didascalia della griglia

# draft
commands_grid_caption_description = Mostra una didascalia sotto ogni nome nella griglia, o non più: le sue etichette o uno dei dettagli dell’elenco, secondo la sua impostazione (ui.grid_caption_tags, ui.grid_caption_size…)

# draft
commands_grid_fill = Attiva o disattiva le miniature riempite

# draft
commands_grid_fill_description = Ritaglia le miniature nella griglia perché riempiano il loro riquadro

# draft
commands_grid_pack_folders = Attiva o disattiva i gruppi di cartelle affiancati

# draft
commands_grid_pack_folders_description = Lascia che i piccoli gruppi di cartelle condividano una riga della griglia

# draft
commands_history_menu = Indietro: cronologia…

# draft
commands_history_menu_description = Elenca la cronologia dietro Indietro, o davanti ad Avanti

# draft
commands_inspect = Azione dell’anteprima

# draft
commands_inspect_description = Esegue qualcosa in un’anteprima strutturata (`action`: search, copy, outline, source, hex…)

# draft
commands_jump = Vai a…

# draft
commands_jump_description = Scrivi nel campo indirizzo; le posizioni a cui si va compaiono per prime

# draft
commands_key_about_close = Chiudi Informazioni

# draft
commands_key_actions_down = Vai all’azione sotto

# draft
commands_key_actions_first = Vai alla prima azione

# draft
commands_key_actions_last = Vai all’ultima azione

# draft
commands_key_actions_left = Vai al tasto a sinistra

# draft
commands_key_actions_open = Cambia il tasto, o aggiungine uno

# draft
commands_key_actions_page_down = Scorri di una pagina in giù tra le azioni

# draft
commands_key_actions_page_up = Scorri di una pagina in su tra le azioni

# draft
commands_key_actions_remove = Rimuovi il tasto

# draft
commands_key_actions_right = Vai al tasto a destra

# draft
commands_key_actions_up = Vai all’azione sopra

# draft
commands_key_adjust_least = Il minimo

# draft
commands_key_adjust_less = Meno, o la scelta precedente

# draft
commands_key_adjust_more = Più, o la scelta successiva

# draft
commands_key_adjust_most = Il massimo

# draft
commands_key_adjust_much_less = Molto meno

# draft
commands_key_adjust_much_more = Molto più

# draft
commands_key_bar_first = Prima barra

# draft
commands_key_bar_last = Ultima barra

# draft
commands_key_bar_next = Barra successiva

# draft
commands_key_bar_next_too = Scegli anche la barra successiva

# draft
commands_key_bar_previous = Barra precedente

# draft
commands_key_bar_previous_too = Scegli anche la barra precedente

# draft
commands_key_bars_earlier = Barre precedenti

# draft
commands_key_bars_later = Barre successive

# draft
commands_key_bars_to_first = Scegli le barre fino alla prima

# draft
commands_key_bars_to_last = Scegli le barre fino all’ultima

# draft
commands_key_case_next = Maiuscole/minuscole successive

# draft
commands_key_case_previous = Maiuscole/minuscole precedenti

# draft
commands_key_exclusions_down = Vai alla cartella sotto

# draft
commands_key_exclusions_first = Vai alla prima categoria

# draft
commands_key_exclusions_last = Vai all’ultima cartella

# draft
commands_key_exclusions_left = Comprimi la categoria, o vai ad essa

# draft
commands_key_exclusions_menu = Apri il menu della cartella

# draft
commands_key_exclusions_open = Attiva o disattiva l’interruttore o la spunta

# draft
commands_key_exclusions_page_down = Scorri di una pagina in giù tra le cartelle

# draft
commands_key_exclusions_page_up = Scorri di una pagina in su tra le cartelle

# draft
commands_key_exclusions_remove = Rimuovi la cartella aggiunta

# draft
commands_key_exclusions_right = Espandi la categoria

# draft
commands_key_exclusions_up = Vai alla cartella sopra

# draft
commands_key_fullscreen_next = Schermo intero: immagine o pagina successiva

# draft
commands_key_fullscreen_previous = Schermo intero: immagine o pagina precedente

# draft
commands_key_in_menu = Un tasto in un menu

# draft
commands_key_in_settings = Un tasto nelle impostazioni

# draft
commands_key_inspect_back = Chiudi il file mostrato

# draft
commands_key_inspect_end = Scorri alla fine

# draft
commands_key_inspect_fold = Comprimi la cartella, o vai ad essa

# draft
commands_key_inspect_larger = Anteprima: testo più grande

# draft
commands_key_inspect_links_close = Smetti di etichettare i collegamenti

# draft
commands_key_inspect_next = File successivo

# draft
commands_key_inspect_page_down = Scorri di una pagina in giù

# draft
commands_key_inspect_page_up = Scorri di una pagina in su

# draft
commands_key_inspect_previous = File precedente

# draft
commands_key_inspect_reset = Anteprima: testo alla sua dimensione

# draft
commands_key_inspect_scroll_down = Scorri in giù

# draft
commands_key_inspect_scroll_up = Scorri in su

# draft
commands_key_inspect_smaller = Anteprima: testo più piccolo

# draft
commands_key_inspect_start = Scorri all’inizio

# draft
commands_key_inspect_unfold = Espandi la cartella

# draft
commands_key_list_left = Precedente nella riga

# draft
commands_key_list_next = Successivo nell’elenco

# draft
commands_key_list_page_down = Una pagina in giù nell’elenco

# draft
commands_key_list_page_up = Una pagina in su nell’elenco

# draft
commands_key_list_previous = Precedente nell’elenco

# draft
commands_key_list_right = Successivo nella riga

# draft
commands_key_map_down = Mappa: sposta in giù

# draft
commands_key_map_left = Mappa: sposta a sinistra

# draft
commands_key_map_next = Mappa: posizione successiva

# draft
commands_key_map_previous = Mappa: posizione precedente

# draft
commands_key_map_right = Mappa: sposta a destra

# draft
commands_key_map_up = Mappa: sposta in su

# draft
commands_key_media_mute = Disattiva o riattiva l’audio

# draft
commands_key_media_play = Riproduci o metti in pausa

# draft
commands_key_media_volume_down = Abbassa il volume

# draft
commands_key_media_volume_up = Alza il volume

# draft
commands_key_model_move_down = Modello: sposta in giù

# draft
commands_key_model_move_left = Modello: sposta a sinistra

# draft
commands_key_model_move_right = Modello: sposta a destra

# draft
commands_key_model_move_up = Modello: sposta in su

# draft
commands_key_model_turn_down = Modello: ruota in giù

# draft
commands_key_model_turn_left = Modello: ruota a sinistra

# draft
commands_key_model_turn_right = Modello: ruota a destra

# draft
commands_key_model_turn_up = Modello: ruota in su

# draft
commands_key_offer_next = Successiva tra le voci offerte dal campo

# draft
commands_key_offer_previous = Precedente tra le voci offerte dal campo

# draft
commands_key_open_named = Apri il file con quel nome

# draft
commands_key_pick = Contrassegna o rimuovi il contrassegno

# draft
commands_key_pick_advance = Contrassegna o rimuovi il contrassegno, poi vai al successivo

# draft
commands_key_player_back = Lettore: indietro di cinque secondi

# draft
commands_key_player_forward = Lettore: avanti di cinque secondi

# draft
commands_key_player_fullscreen = Lettore: schermo intero

# draft
commands_key_player_mute = Lettore: disattiva o riattiva l’audio

# draft
commands_key_player_next = Lettore: traccia successiva

# draft
commands_key_player_previous = Lettore: traccia precedente

# draft
commands_key_player_volume_down = Lettore: abbassa il volume

# draft
commands_key_player_volume_up = Lettore: alza il volume

# draft
commands_key_preview_down = Anteprima: scorri in giù

# draft
commands_key_preview_left = Anteprima: scorri a sinistra, o pagina o immagine precedente

# draft
commands_key_preview_next_track = Anteprima: traccia successiva

# draft
commands_key_preview_previous_track = Anteprima: traccia precedente

# draft
commands_key_preview_right = Anteprima: scorri a destra, o pagina o immagine successiva

# draft
commands_key_preview_up = Anteprima: scorri in su

# draft
commands_key_record_down = Sposta il record in giù

# draft
commands_key_record_up = Sposta il record in su

# draft
commands_key_review_next = Scelta successiva

# draft
commands_key_review_previous = Scelta precedente

# draft
commands_key_search_contents = Cerca nei contenuti…

# draft
commands_key_search_everywhere = Cerca ovunque

# draft
commands_key_settings_page_next = Pagina successiva

# draft
commands_key_settings_page_previous = Pagina precedente

# draft
commands_key_sidebar_down = Vai alla posizione sotto

# draft
commands_key_sidebar_first = Vai alla prima posizione

# draft
commands_key_sidebar_last = Vai all’ultima posizione

# draft
commands_key_sidebar_left = Vai al suo gruppo, o comprimi il gruppo

# draft
commands_key_sidebar_menu = Apri il suo menu

# draft
commands_key_sidebar_move_down = Sposta in giù

# draft
commands_key_sidebar_move_up = Sposta in su

# draft
commands_key_sidebar_open = Apri la posizione, o comprimi il gruppo

# draft
commands_key_sidebar_remove = Rimuovi o nascondi

# draft
commands_key_sidebar_rename = Rinomina

# draft
commands_key_sidebar_right = Espandi il gruppo, o entra in esso

# draft
commands_key_sidebar_tab = Apri la posizione in una nuova scheda

# draft
commands_key_sidebar_up = Vai alla posizione sopra

# draft
commands_key_submenu_back = Indietro dal sottomenu

# draft
commands_key_submenu_change_value = Cambia il valore nel sottomenu

# draft
commands_key_submenu_first = Primo del sottomenu

# draft
commands_key_submenu_last = Ultimo del sottomenu

# draft
commands_key_submenu_next = Successivo nel sottomenu

# draft
commands_key_submenu_next_value = Valore successivo nel sottomenu

# draft
commands_key_submenu_open = Apri il sottomenu

# draft
commands_key_submenu_previous = Precedente nel sottomenu

# draft
commands_key_submenu_previous_value = Valore precedente nel sottomenu

# draft
commands_key_terminal_page_down = Terminale: una pagina in giù

# draft
commands_key_terminal_page_up = Terminale: una pagina in su

# draft
commands_key_terminal_paste_primary = Terminale: incolla l’ultimo testo selezionato

# draft
commands_key_view_buttons = Scegli i pulsanti della riga: quelli delle viste, Su

# draft
commands_key_viewer_next = Visualizzatore: file successivo

# draft
commands_key_viewer_previous = Visualizzatore: file precedente

# draft
commands_key_volume_down = Volume: giù

# draft
commands_key_volume_highest = Volume: massimo

# draft
commands_key_volume_lowest = Volume: minimo

# draft
commands_key_volume_up = Volume: su

# draft
commands_languages = Linguaggi e loro grammatiche

# draft
commands_languages_description = I linguaggi per cui è stata trovata o aggiunta una grammatica, all’ultima ricerca: i file di ciascuno e cosa lo colora, Automatico o scelto, con ciò che si può scegliere; le grammatiche combinate da due fonti sono controllate per prime

# draft
commands_layout = Disponi la finestra

# draft
commands_layout_description = Dove vanno i riquadri divisi, l’anteprima e un file di un archivio

# draft
commands_list_move = Successivo nell’elenco

# draft
commands_list_move_description = Si sposta nell’elenco in cui si scrive (la tavolozza, una scelta, Vai a, l’editor delle etichette, i suggerimenti dell’indirizzo) o a cui si risponde (i nomi già in uso trovati da una copia): di righe che si avvolgono ai bordi, o di una pagina, o fino a un estremo

# draft
commands_map_open = Mappa: apri in Mappe

# draft
commands_map_open_description = Apre la posizione mostrata nelle mappe del desktop

# draft
commands_map_pan = Mappa: scorri

# draft
commands_map_pan_description = Sposta la mappa

# draft
commands_map_point = Mappa: posizione successiva

# draft
commands_map_point_description = Va alla posizione successiva sulla mappa (o alla precedente), con la mappa centrata su di essa

# draft
commands_map_view_fit = Mappa: adatta ai suoi file

# draft
commands_map_view_fit_description = Adatta la vista Mappa ai suoi file

# draft
commands_map_view_search_area = Mappa: cerca le immagini e i video di quest’area

# draft
commands_map_view_search_area_description = Cerca le immagini e i video scattati nell’area mostrata

# draft
commands_map_view_spread = Mappa: distribuisci i file in un punto, o raggruppali

# draft
commands_map_view_spread_description = Distribuisce i file in un punto, o li raggruppa

# draft
commands_maximize_window = Ingrandisci la finestra

# draft
commands_maximize_window_description = Ingrandisce questa finestra, o le restituisce la dimensione che aveva quando è ingrandita

# draft
commands_media_autoplay = Lettore: riproduci alla selezione

# draft
commands_media_autoplay_description = Riproduce subito ciò che è selezionato

# draft
commands_media_continue = Lettore: alla fine di una traccia

# draft
commands_media_continue_description = Cosa si riproduce alla fine di una traccia: niente, la successiva, o una a caso

# draft
commands_media_control = Lettore: controllo

# draft
commands_media_control_description = Riproduce, mette in pausa, si sposta o imposta il volume di ciò che l’anteprima riproduce

# draft
commands_media_escape = Lettore: esci

# draft
commands_media_escape_files_description = Esce dallo schermo intero, altrimenti torna ai file

# draft
commands_media_keep_playing = Lettore: continua a riprodurre mentre navighi

# draft
commands_media_keep_playing_description = Continua a riprodurre quando la selezione si sposta

# draft
commands_media_pin = Lettore: fissa o rilascia questa traccia

# draft
commands_media_pin_description = Continua a riprodurre ciò che è in riproduzione mentre la selezione si sposta, oppure lo rilascia

# draft
commands_media_play = Lettore: riproduci la selezione

# draft
commands_media_play_description = Riproduce ciò che è selezionato senza aprire l’anteprima: la musica nel lettore in fondo al pannello, le tracce selezionate nel loro ordine (le tracce di una scaletta al loro posto, una traccia sola con quelle della cartella attorno); un film nell’anteprima rapida

# draft
commands_media_scrub = Lettore: scorri

# draft
commands_media_scrub_description = Trascina la posizione di riproduzione

# draft
commands_media_step = Lettore: traccia successiva

# draft
commands_media_step_description = Seleziona la traccia successiva o precedente

# draft
commands_menu_activate = Esegui la voce

# draft
commands_menu_close = Chiudi il menu

# draft
commands_menu_collapse = Esci dal sottomenu, o valore precedente

# draft
commands_menu_down = Voce successiva

# draft
commands_menu_expand = Apri il sottomenu, o valore successivo

# draft
commands_menu_first = Prima voce

# draft
commands_menu_last = Ultima voce

# draft
commands_menu_up = Voce precedente

# draft
commands_minimize_window = Riduci a icona la finestra

# draft
commands_minimize_window_description = Nasconde questa finestra finché non viene scelta di nuovo

# draft
commands_mkdir_prompt = Nuova cartella…

# draft
commands_mkdir_prompt_description = Chiede un nome e crea una cartella nella cartella mostrata

# draft
commands_model_pan = Modello: sposta

# draft
commands_model_pan_description = Sposta la vista del modello 3D mostrato, a passi verso destra (dx) e verso il basso (dy)

# draft
commands_model_perspective = Modello: prospettiva

# draft
commands_model_perspective_description = Disegna i modelli 3D in prospettiva, con le parti più vicine più grandi, oppure no

# draft
commands_model_smooth = Modello: ombreggiatura morbida

# draft
commands_model_smooth_description = Ombreggia i modelli 3D in modo morbido tra le facce, oppure ogni faccia in modo piatto

# draft
commands_model_turn = Modello: ruota

# draft
commands_model_turn_description = Gira attorno al modello 3D mostrato, a passi verso destra (dx) e verso il basso (dy)

# draft
commands_models_list = Modelli non in uso

# draft
commands_models_list_description = I modelli su questo computer che nessun plugin attivo usa, come li elenca Impostazioni › IA: di ciascuno l’identificativo, il nome, che cosa fa, la dimensione in byte e di chi è la cartella in cui si trova (`place`: own, system o package). Un modello usato da un plugin attivo compare lì, sulla riga di quel plugin

# draft
commands_models_remove = Rimuovi un modello

# draft
commands_models_remove_description = Elimina un modello dalla cartella dei dati di Skwir, tramite il suo identificativo come lo elenca `packs.list` o l’elenco proprio di un plugin in Impostazioni › IA; il plugin che lo usa prima lo rilascia. Mai un modello installato dal sistema o da un pacchetto, né uno in fase di download

# draft
commands_move_other = Sposta nell’altro riquadro

# draft
commands_move_other_description = Sposta la selezione in ciò che mostra l’altro riquadro

# draft
commands_new_file_prompt = Nuovo file…

# draft
commands_new_file_prompt_description = Chiede un nome e crea un file vuoto (una cartella per un nome che termina con /)

# draft
commands_note = Nota

# draft
commands_note_description = Chiude la nota di un libro, o va a dove si trova

# draft
commands_omnibox_complete = Completa

# draft
commands_omnibox_complete_description = Completa ciò che è digitato nel campo indirizzo: con la parte che i nomi corrispondenti hanno in comune, altrimenti con il suggerimento evidenziato; una cartella completata viene poi elencata

# draft
commands_omnibox_forget = Dimentica il suggerimento

# draft
commands_omnibox_forget_description = Dimentica la ricerca recente evidenziata nei suggerimenti del campo indirizzo

# draft
commands_omnibox_scopes = Dove cercare

# draft
commands_omnibox_scopes_description = Elenca gli ambiti in cui potrebbero cercare le parole del campo indirizzo, o chiude l’elenco

# draft
commands_omnibox_submit = Vai

# draft
commands_omnibox_submit_description = Esegue il suggerimento dell’indirizzo, cerca nella cartella personale, o apre il file che indica

# draft
commands_open_url = Apri un indirizzo

# draft
commands_open_url_description = Apre un indirizzo (http, https, mailto) con l’applicazione del desktop

# draft
commands_palette = Tavolozza dei comandi

# draft
commands_palette_description = Trova un comando ed eseguilo

# draft
commands_parents_menu = Cartelle superiori…

# draft
commands_parents_menu_description = Elenca le cartelle sopra la prima del percorso, dalla radice in giù

# draft
commands_peek = Occhiata

# draft
commands_peek_close = Chiudi l’occhiata

# draft
commands_peek_close_description = Chiude l’anteprima grande

# draft
commands_peek_description = Guarda il file sotto il cursore in un’anteprima grande, che si chiude quando questo comando viene eseguito di nuovo, o quando il suo tasto, tenuto premuto, viene rilasciato

# draft
commands_peek_header = Intestazione nell’occhiata e nel visualizzatore

# draft
commands_peek_header_description = Mostra o nasconde l’intestazione dell’occhiata e del visualizzatore, con i pulsanti che contiene

# draft
commands_plan_cancel = Interrompi l’elaborazione

# draft
commands_plan_cancel_description = Rinuncia al piano che si sta elaborando per quanto richiesto (Esc mentre lo si elabora): la sua risposta viene dimenticata, e ciò che l’aspettava prosegue

# draft
commands_player = Lettore

# draft
commands_player_description = Chiede a ciò che suona, il lettore fissato altrimenti quello dell’anteprima, ciò che dice `request`: `play`, `pause`, `play_pause`, `next`, `previous`, `stop`, `seek_by` alcuni secondi…

# draft
commands_player_volume = Lettore: volume

# draft
commands_player_volume_description = Cambia il volume del lettore fissato

# draft
commands_preview_close = Anteprima: chiudi

# draft
commands_preview_close_description = Chiude l’occhiata, oppure nasconde l’anteprima nel pannello laterale

# draft
commands_preview_contents = Anteprima: indice

# draft
commands_preview_contents_description = Mostra o nasconde l’indice: quello di un documento, i titoli di un’anteprima strutturata

# draft
commands_preview_copy = Anteprima: copia

# draft
commands_preview_copy_description = Copia il testo selezionato, altrimenti ciò che è selezionato (un blocco), altrimenti tutto ciò che mostra l’anteprima

# draft
commands_preview_copy_path = Anteprima: copia il percorso

# draft
commands_preview_copy_path_description = Copia il percorso del file mostrato

# draft
commands_preview_find = Anteprima: trova testo

# draft
commands_preview_find_close = Anteprima: chiudi la ricerca

# draft
commands_preview_find_close_description = Chiude il campo di ricerca dell’anteprima

# draft
commands_preview_find_description = Trova testo in ciò che mostra l’anteprima

# draft
commands_preview_fullscreen = Anteprima: schermo intero

# draft
commands_preview_fullscreen_description = Mostra l’anteprima a schermo intero (un’immagine, pagine, testo, un film), oppure ne esce

# draft
commands_preview_goto = Anteprima: vai a pagina o capitolo…

# draft
commands_preview_goto_description = Digita la pagina da mostrare, o un capitolo di un libro

# draft
commands_preview_header = Intestazione sopra l’anteprima

# draft
commands_preview_header_description = Mostra o nasconde l’icona, il nome, il tipo, la dimensione, la data, la valutazione e le etichette del file sopra il pannello di anteprima

# draft
commands_preview_invoke = Anteprima: esegui con ciò che è mostrato

# draft
commands_preview_invoke_description = Esegue `command` con il file mostrato dall’anteprima, la pagina in cui si trova (`page`) e ciò che vi è selezionato (`selection`) aggiunti ai suoi `args`: ciò che eseguono le voci di un plugin nel menu dell’anteprima e i suoi tasti lì

# draft
commands_preview_match = Anteprima: risultato successivo della ricerca

# draft
commands_preview_match_description = Va al risultato successivo o precedente di ciò che cerca la ricerca

# draft
commands_preview_menu = Menu dell’anteprima

# draft
commands_preview_menu_description = Apre o chiude uno dei menu dell’anteprima

# draft
commands_preview_open_external = Anteprima: apri con un programma esterno

# draft
commands_preview_open_external_description = Apre il file mostrato con l’applicazione del desktop

# draft
commands_preview_page = Anteprima: pagina successiva

# draft
commands_preview_page_description = Va avanti o indietro di una pagina, una sezione o un capitolo

# draft
commands_preview_scroll = Anteprima: scorri

# draft
commands_preview_scroll_description = Sposta ciò che mostra l’anteprima di un passo in su, in giù o di lato; dove sta per intero, Sinistra e Destra vanno alla pagina o sezione prima o dopo, e a schermo intero all’immagine

# draft
commands_preview_seek = Anteprima: sposta la riproduzione

# draft
commands_preview_seek_description = Va avanti o indietro di alcuni secondi in ciò che è in riproduzione

# draft
commands_preview_select_all = Anteprima: seleziona tutto

# draft
commands_preview_select_all_description = Seleziona tutto il testo che mostra l’anteprima

# draft
commands_preview_zoom = Anteprima: zoom

# draft
commands_preview_zoom_description = Ingrandisce o riduce ciò che mostra l’anteprima (un’immagine, una pagina, una mappa, un modello), oppure ingrandisce o riduce il testo di ciò che legge (un libro, un documento)

# draft
commands_printed_pages = Numeri di pagina stampati

# draft
commands_printed_pages_description = Conta le pagine di un libro come stampate, dove le elenca

# draft
commands_properties = Proprietà

# draft
commands_properties_count = Proprietà: conta il contenuto delle cartelle

# draft
commands_properties_count_description = Conta la dimensione, lo spazio occupato, i file e le cartelle di ciò che mostra Proprietà (la selezione, se ne sono selezionati più d’uno), oppure smette di contare con `stop`

# draft
commands_properties_description = Mostra o nasconde le proprietà della selezione (o della cartella mostrata) nel pannello laterale, sopra l’anteprima o da sole; il pannello resta mentre l’anteprima è mostrata

# draft
commands_properties_fold = Proprietà: comprimi un gruppo

# draft
commands_properties_fold_description = Comprime uno dei gruppi di Proprietà, dalla sua chiave (`Checksums`, `Volume`…), oppure lo espande, per ogni elemento d’ora in poi

# draft
commands_quick_filters = Attiva o disattiva i filtri rapidi

# draft
commands_quick_filters_description = Mostra i filtri rapidi sopra i file del riquadro attivo, ovunque si trovi: i loro generi, anni ed etichette, ciascuno con il numero di file; una scelta filtra il riquadro finché non viene tolta

# draft
commands_quit = Esci

# draft
commands_quit_description = Esce, terminando ciò che è in esecuzione senza la finestra oppure interrompendolo

# draft
commands_reader_continuous = Documento: attiva o disattiva lo scorrimento continuo

# draft
commands_reader_continuous_description = Scorre le pagine di un documento come una sola, oppure una alla volta

# draft
commands_reader_drag = Documento: attiva o disattiva il trascinamento per spostare la pagina

# draft
commands_reader_drag_description = Trascina sul testo di una pagina per spostare la pagina, oppure per selezionare il testo

# draft
commands_reader_link = Documento: segui un collegamento

# draft
commands_reader_link_description = Segue uno dei collegamenti di una pagina

# draft
commands_reader_page = Documento: vai alla pagina

# draft
commands_reader_page_cancel = Documento: esci dal campo pagina

# draft
commands_reader_page_cancel_description = Lascia il campo pagina com’era

# draft
commands_reader_page_description = Mostra una pagina di un documento

# draft
commands_reader_page_submit = Documento: mostra la pagina digitata

# draft
commands_reader_page_submit_description = Mostra la pagina digitata

# draft
commands_reader_pointer = Documento: puntatore

# draft
commands_reader_pointer_description = Una pressione, un trascinamento o un rilascio sulla pagina di un documento

# draft
commands_reader_search = Documento: cerca

# draft
commands_reader_search_description = Cerca in un documento ciò che contiene il campo di ricerca

# draft
commands_rename_bulk_case = Cambia maiuscole/minuscole

# draft
commands_rename_bulk_case_description = Sceglie le maiuscole/minuscole successive che Rinomina più elementi dà ai nomi, tornando alle prime dopo le ultime; con `delta`, si sposta di altrettanti stili, fermandosi al primo o all’ultimo

# draft
commands_rename_bulk_next = Campo successivo

# draft
commands_rename_bulk_next_description = Va al campo successivo di Rinomina più elementi

# draft
commands_rename_bulk_prev = Campo precedente

# draft
commands_rename_bulk_prev_description = Va al campo precedente di Rinomina più elementi

# draft
commands_rename_bulk_prompt = Rinomina più elementi…

# draft
commands_rename_bulk_prompt_description = Rinomina insieme gli elementi selezionati

# draft
commands_rename_prompt = Rinomina…

# draft
commands_rename_prompt_description = Rinomina l’elemento selezionato, oppure una posizione della barra laterale nel modo in cui la sua posizione la rinomina

# draft
commands_restart = Riavvia

# draft
commands_restart_description = Esci e riavvia Skwir, con le sue finestre e schede come sono: dopo un aggiornamento, ciò che lo completa. Non mentre sono in corso operazioni

# draft
commands_reveal = Mostra nella cartella

# draft
commands_reveal_description = Mostra un file nella sua cartella, a una riga della sua anteprima

# draft
commands_review_apply = Applica il piano

# draft
commands_review_apply_description = Applica il piano in revisione

# draft
commands_review_cancel = Scarta il piano

# draft
commands_review_cancel_description = Scarta il piano in revisione

# draft
commands_review_choose = Scelta successiva

# draft
commands_review_choose_description = Tra i nomi già in uso trovati da una copia, uno spostamento o un collegamento: la scelta successiva della riga su cui si trova la tastiera, o la precedente con un delta negativo

# draft
commands_review_name = Dai un nome a ciò che viene mantenuto

# draft
commands_review_name_description = Tra i nomi già in uso trovati da una copia, uno spostamento o un collegamento: digita il nome con cui la riga su cui si trova la tastiera mantiene ciò che arriva, accanto a ciò che c’è già

# draft
commands_review_toggle = Mantieni o tralascia il passaggio

# draft
commands_review_toggle_description = Nella revisione di un piano i cui passaggi hanno dei contrassegni: mantiene o tralascia il passaggio su cui si trova la tastiera; Applica applica i passaggi mantenuti

# draft
commands_review_unsure_toggle = Mantieni o tralascia gli incerti

# draft
commands_review_unsure_toggle_description = Nella revisione di un piano i cui passaggi hanno dei contrassegni: tralascia ogni passaggio di cui l’autore è meno sicuro della soglia del piano, oppure li mantiene tutti una volta che nessuno è mantenuto; il pulsante della revisione dice quale delle due cose fa

# draft
commands_search = Cerca…

# draft
commands_search_chip = Menu del chip di ricerca

# draft
commands_search_chip_description = Apre o chiude il menu di un chip di ricerca

# draft
commands_search_description = Cerca nella cartella mostrata e nelle sue sottocartelle dal campo indirizzo, partendo da `text` se indicato; ciò che si scrive lì viene cercato sotto la cartella

# draft
commands_select_group = Seleziona il gruppo

# draft
commands_select_group_description = Seleziona le voci di un gruppo che il riquadro disegna sotto la sua intestazione (ADR-130): il gruppo `group`, contato dalla prima intestazione a partire da 0, altrimenti quello del cursore; con `add`, accanto a ciò che è selezionato. Il clic su un’intestazione e la voce Seleziona questi del suo menu lo eseguono

# draft
commands_settings = Impostazioni…

# draft
commands_settings_adjust = Cambia il valore

# draft
commands_settings_close = Chiudi le impostazioni

# draft
commands_settings_description = Apre le impostazioni, a un’impostazione o a una pagina

# draft
commands_settings_enter = Entra nella pagina

# draft
commands_settings_exclusion = Tasto della pagina Esclusioni

# draft
commands_settings_exclusion_description = Un tasto nell’elenco della pagina Esclusioni: scorre le categorie e le loro cartelle, ne comprime una, attiva o disattiva un interruttore o una spunta, rimuove una cartella aggiunta, apre il menu di una cartella

# draft
commands_settings_exclusion_item = Voce di menu della pagina Esclusioni

# draft
commands_settings_exclusion_item_description = Cosa fa il menu di una riga della pagina Esclusioni: duplicare, modificare, spostare, reimpostare o rimuovere una cartella; rinominare o eliminare una tua categoria, o aggiungerle una cartella

# draft
commands_settings_key = Tasto della pagina Tastiera

# draft
commands_settings_key_description = Un tasto nell’elenco delle azioni della pagina Tastiera: scorri le azioni e i loro tasti, cambiane, aggiungine o rimuovine uno

# draft
commands_settings_move = Sposta il record

# draft
commands_settings_next = Controllo successivo

# draft
commands_settings_page = Pagina successiva

# draft
commands_settings_prev = Controllo precedente

# draft
commands_settings_search = Cerca nelle impostazioni

# draft
commands_shortcuts = Scorciatoie

# draft
commands_shortcuts_description = Elenca i tasti di dove si trova la tastiera

# draft
commands_sidebar_key = Tasto della barra laterale

# draft
commands_sidebar_key_description = Un tasto nella barra laterale: scorri, apri, sposta, rinomina o rimuovi le sue posizioni

# draft
commands_sidebar_place = Organizza una posizione della barra laterale

# draft
commands_sidebar_place_description = Sposta, rinomina, mostra o nascondi una posizione offerta dalla barra laterale

# draft
commands_sidebar_section = Organizza un gruppo della barra laterale

# draft
commands_sidebar_section_description = Sposta, mostra, nascondi o reimposta i gruppi della barra laterale

# draft
commands_slideshow = Anteprima: presentazione

# draft
commands_slideshow_description = Mostra le immagini del riquadro una dopo l’altra a schermo intero, a partire da quella mostrata, oppure metti in pausa

# draft
commands_slideshow_pace = Presentazione: ritmo

# draft
commands_slideshow_pace_description = Per quanti secondi una presentazione mostra ogni immagine

# draft
commands_split = Dividi il riquadro

# draft
commands_split_description = Dividi la finestra in due riquadri, oppure uniscili

# draft
commands_subfolder_menu = Cartelle al suo interno…

# draft
commands_subfolder_menu_description = Elenca le cartelle o le posizioni all’interno di una voce del percorso

# draft
commands_suggest = Suggerimenti per l’indirizzo

# draft
commands_suggest_description = Cosa offre il campo dell’indirizzo per `text`: le sue righe, ciascuna con la sua sezione, il titolo, il dettaglio e l’invocazione eseguita da Invio, e gli intervalli con cui è disegnato il testo

# draft
commands_tag_editor_apply = Applica le etichette

# draft
commands_tag_editor_apply_description = Applica quanto ha cambiato l’editor delle etichette

# draft
commands_tags_prompt = Etichette…

# draft
commands_tags_prompt_description = Modifica le etichette della selezione, o dei file indicati

# draft
commands_terminal = Mostra o nascondi il terminale

# draft
commands_terminal_clear = Terminale: cancella la cronologia

# draft
commands_terminal_clear_description = Dimentica le righe scorse via sopra lo schermo del terminale

# draft
commands_terminal_copy = Terminale: copia

# draft
commands_terminal_copy_description = Copia la selezione del terminale

# draft
commands_terminal_description = Mostra o nascondi il terminale

# draft
commands_terminal_escape = Terminale: Esc

# draft
commands_terminal_escape_description = Smetti di etichettare i collegamenti del terminale, oppure invia Esc al programma in esecuzione

# draft
commands_terminal_links = Terminale: segui un collegamento…

# draft
commands_terminal_links_description = Etichetta i collegamenti del terminale per la tastiera

# draft
commands_terminal_menu = Terminale: menu

# draft
commands_terminal_menu_description = Apri il menu del terminale: copia, incolla, i suoi collegamenti

# draft
commands_terminal_page = Terminale: scorri

# draft
commands_terminal_page_description = Scorri il terminale per pagine

# draft
commands_terminal_paste = Terminale: incolla

# draft
commands_terminal_paste_description = Incolla nel terminale

# draft
commands_terminal_paths = Terminale: digita i percorsi della selezione

# draft
commands_terminal_paths_description = Digita i percorsi dei file selezionati al prompt del terminale, tra virgolette per la sua shell

# draft
commands_terminal_select_all = Terminale: seleziona tutto

# draft
commands_terminal_select_all_description = Seleziona tutto ciò che il terminale mostra e ha conservato

# draft
commands_text_continuous = Scorrimento continuo del testo

# draft
commands_text_continuous_description = Leggi un libro, un documento o un messaggio come un’unica colonna scorrevole, oppure una schermata alla volta

# draft
commands_text_size = Dimensione del testo

# draft
commands_text_size_description = Ingrandisci o riduci una parte della finestra, un passaggio alla volta, oppure torna al 100%: per impostazione predefinita le viste dei file, altrimenti l’interfaccia, la lettura o il codice, come stabilisce la sua impostazione

# draft
commands_timeline = Linea temporale

# draft
commands_timeline_bucket = Barre della linea temporale

# draft
commands_timeline_bucket_description = Cosa conta ogni barra della linea temporale, un giorno, una settimana, un mese o un anno, mentre il riquadro mostra ciò che mostra: per impostazione predefinita il periodo più fine che mostra ogni data

# draft
commands_timeline_cursor = Linea temporale: vai a una barra

# draft
commands_timeline_cursor_description = Sposta la barra della tastiera della linea temporale, oppure estendi le barre scelte

# draft
commands_timeline_date = Linea temporale: quale data

# draft
commands_timeline_date_description = Conta i file sulla linea temporale in base a quando sono stati modificati, creati, aperti l’ultima volta o scattati (l’orologio di un’immagine o di un video)

# draft
commands_timeline_description = Mostra o nascondi la linea temporale sotto i file del riquadro attivo, ovunque si trovi: quando sono cambiati, una barra per ogni periodo, una barra premuta che mostra solo i suoi file

# draft
commands_timeline_list = Linea temporale: elenca le barre scelte

# draft
commands_timeline_list_description = Mostra i file delle barre scelte della linea temporale

# draft
commands_timeline_measure = Linea temporale: file o dimensione

# draft
commands_timeline_measure_description = Rendi le barre della linea temporale alte quanto il loro numero di file, o quanto la loro dimensione

# draft
commands_timeline_pan = Linea temporale: scorri

# draft
commands_timeline_pan_description = Mostra le barre precedenti o successive della linea temporale, quando sono troppe per essere mostrate tutte insieme

# draft
commands_timeline_subtree = Linea temporale: cartelle al suo interno

# draft
commands_timeline_subtree_description = Conta anche i file delle cartelle al suo interno

# draft
commands_toggle_folders = Mostra o nascondi l’albero delle cartelle

# draft
commands_toggle_folders_description = Mostra o nascondi l’albero delle cartelle nella barra laterale, o scegli dove si espande: sotto ogni posizione o in una sezione a sé

# draft
commands_toggle_preview = Mostra o nascondi l’anteprima

# draft
commands_toggle_preview_description = Mostra o nascondi l’anteprima nel pannello laterale; il pannello resta finché sono mostrate le Proprietà

# draft
commands_toggle_sidebar = Mostra o nascondi la barra laterale

# draft
commands_toggle_sidebar_description = Mostra o nascondi la barra laterale

# draft
commands_toolbar_activate = Premi il pulsante

# draft
commands_toolbar_activate_description = Premi il pulsante che ha la tastiera

# draft
commands_toolbar_close = Chiudi il menu

# draft
commands_toolbar_close_description = Chiudi il menu aperto della barra degli strumenti

# draft
commands_toolbar_first = Prima riga

# draft
commands_toolbar_first_description = Dai la tastiera alla prima riga del menu aperto

# draft
commands_toolbar_last = Ultima riga

# draft
commands_toolbar_last_description = Dai la tastiera all’ultima riga del menu aperto

# draft
commands_toolbar_menu = Menu della barra degli strumenti

# draft
commands_toolbar_menu_description = Apri o chiudi Altro, il menu Vista, la scelta dei pulsanti di vista, gli sfondi della vista Mappa, l’ordine della vista Giochi o Altro del lettore fissato (kind: more, view_options, view_buttons, map_backgrounds, games_sort, player)

# draft
commands_toolbar_next = Pulsante successivo

# draft
commands_toolbar_next_description = Dai la tastiera al pulsante successivo

# draft
commands_toolbar_prev = Pulsante precedente

# draft
commands_toolbar_prev_description = Dai la tastiera al pulsante precedente

# draft
commands_toolbar_submenu = Menu dell’anteprima: sottomenu

# draft
commands_toolbar_submenu_description = Apri un sottomenu di Altro dell’anteprima o del menu Vista accanto alla sua riga (`open`, o `here`: quello la cui riga ha la tastiera), torna alla sua riga (`back`), sposta la tastiera lungo le sue righe (`step`, `end`), oppure scegli il valore precedente (`value` -1), successivo (1) o il giro seguente (0) sulla riga di un’impostazione

# draft
commands_type_end = Smetti di digitare per cercare

# draft
commands_type_end_description = Lascia ciò che è stato digitato nell’elenco dei file per raggiungere un file dal nome: la sua etichetta scompare e il carattere successivo inizia un nuovo nome

# draft
commands_undo_history = Cronologia di annullamento

# draft
commands_undo_history_description = Apri o chiudi la cronologia di ciò che Annulla può ripristinare, sopra Annulla del piè di pagina. Ogni azione ha il suo Annulla, una azione annullata il suo Ripeti, che la ripristina da sola quando nulla di fatto dopo di essa ha toccato ciò che ha fatto; altrimenti la cronologia nomina l’azione che l’ha fatto e propone di annullarla insieme a quelle successive (ADR-079, 13)

# draft
commands_up_button = Mostra il pulsante Su

# draft
commands_up_button_description = Mostra Su dopo Indietro e Avanti sulla riga di ogni riquadro, oppure lascialo al percorso e ad Alt+Su

# draft
commands_usage_mode = La mappa Occupazione mostra

# draft
commands_usage_mode_description = Dimensiona i blocchi della mappa Occupazione in base allo spazio o ai file che contengono, oppure colorali in base a quando sono cambiati o ai generi dei loro file

# draft
commands_usage_refresh = Misura di nuovo

# draft
commands_usage_refresh_description = Misura di nuovo ciò che mostra la vista Occupazione

# draft
commands_view = Mostra una vista

# draft
commands_view_button = Mostra o nascondi il pulsante di una vista

# draft
commands_view_button_description = Dai a una vista un pulsante accanto all’indirizzo, oppure toglilo; la vista mostrata mantiene il suo pulsante finché è mostrata

# draft
commands_view_buttons_reset = Pulsanti di vista predefiniti

# draft
commands_view_buttons_reset_description = Dai un pulsante alle viste che mostrano i file come elenco (elenco, griglia, colonne), e a nessun’altra

# draft
commands_view_buttons_shown = Mostra i pulsanti di vista

# draft
commands_view_buttons_shown_description = Mostra i pulsanti delle viste accanto all’indirizzo, oppure un solo pulsante per tutte, la vista mostrata, che apre il menu Vista

# draft
commands_view_description = Mostra i file del riquadro in una vista

# draft
commands_viewer_reveal = Mostra in Skwir

# draft
commands_viewer_reveal_description = Apri in Skwir la cartella del file mostrato dalla finestra di un visualizzatore, con il file selezionato

# draft
commands_viewer_step = Visualizzatore: file successivo

# draft
commands_viewer_step_description = In una finestra del visualizzatore, mostra il file successivo o precedente della sua cartella, o dei file che ha ricevuto

# draft
commands_volume_step = Volume: passaggio

# draft
commands_volume_step_description = Cambia di un passaggio il volume del lettore il cui popup del volume è aperto

# draft
commands_wrap_lines = Vai a capo automatico

# draft
commands_wrap_lines_description = Manda a capo le righe lunghe di un testo secondo il pannello, oppure lasciale proseguire di lato

# draft
commands_zoom = Zoom

# draft
commands_zoom_description = Dimensiona ciò che la vista dimensiona (miniature, righe, la scala di una mappa): ingrandisci, riduci o torna indietro

# draft
count_files = { $count ->
        [one] { $count } file
       *[other] { $count } file
    }

# draft
count_folders = { $count ->
        [one] { $count } cartella
       *[other] { $count } cartelle
    }

# draft
count_items = { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
deleting_already_gone = Già scomparso

# draft
deleting_at_least_empty_folders = Almeno { $folders ->
        [one] { $folders } cartella vuota
       *[other] { $folders } cartelle vuote
    }

# draft
deleting_at_least_files = Almeno { $size } in { $files ->
        [one] { $files } file
       *[other] { $files } file
    }

# draft
deleting_at_least_files_folders = Almeno { $size } in { $files ->
        [one] { $files } file
       *[other] { $files } file
    } e { $folders ->
        [one] { $folders } cartella
       *[other] { $folders } cartelle
    }

# draft
deleting_counting = Conteggio in corso…

# draft
deleting_counting_so_far = Conteggio in corso… finora { $size }

# draft
deleting_deleted_with = { $count ->
        [one] Eliminato con esso:
       *[other] Eliminati con esso:
    }
        { $paths }

# draft
deleting_empty_folders = { $folders ->
        [one] { $folders } cartella vuota
       *[other] { $folders } cartelle vuote
    }

# draft
deleting_files = { $size } in { $files ->
        [one] { $files } file
       *[other] { $files } file
    }

# draft
deleting_files_folders = { $size } in { $files ->
        [one] { $files } file
       *[other] { $files } file
    } e { $folders ->
        [one] { $folders } cartella
       *[other] { $folders } cartelle
    }

# draft
deleting_folder = cartella

# draft
deleting_folder_at_least = almeno { $size } · { $count ->
        [one] { $count } file
       *[other] { $count } file
    }

# draft
deleting_folder_counting = { $count ->
        [one] { $count } file
       *[other] { $count } file
    }…

# draft
deleting_folder_empty = vuota

# draft
deleting_folder_holds = { $size } · { $count ->
        [one] { $count } file
       *[other] { $count } file
    }

# draft
deleting_from_trash = { $count ->
        [one] Eliminare definitivamente { $count } elemento dal cestino? L’operazione non può essere annullata.
       *[other] Eliminare definitivamente { $count } elementi dal cestino? L’operazione non può essere annullata.
    }

# draft
deleting_in_folder = In { $folder }

# draft
deleting_in_trash = Nel cestino

# draft
deleting_in_trash_from = Nel cestino, da { $folder }

# draft
deleting_items = { $count ->
        [one] Eliminare definitivamente { $count } elemento? L’operazione non può essere annullata.
       *[other] Eliminare definitivamente { $count } elementi? L’operazione non può essere annullata.
    }

# draft
deleting_kept = { $count ->
        [one] Eliminare { $count } elemento? Va in { $trash }; Skwir non può rimetterlo a posto.
       *[other] Eliminare { $count } elementi? Vanno in { $trash }; Skwir non può rimetterli a posto.
    }

# draft
deleting_kept_one = Eliminare { $name }? Va in { $trash }; Skwir non può rimetterlo a posto.

# draft
deleting_link = collegamento

# draft
deleting_list = Cosa viene eliminato

# draft
deleting_not_there = non presente

# draft
deleting_noted = { $asked } { $then }.

# draft
deleting_one = Eliminare definitivamente { $name }? L’operazione non può essere annullata.

# draft
deleting_said_and = { $said }, { $fact }

# draft
deleting_said_with = { $count ->
        [one] eliminato con esso: { $names }
       *[other] eliminati con esso: { $names }
    }

# draft
deleting_size = { $size }

# draft
deleting_summary = { $place } · { $held }

# draft
deleting_with_metadata = + metadati

# draft
dnd_cancel = Annulla

# draft
dnd_cannot_drop_here = Non è possibile rilasciare qui i file

# draft
dnd_copy_dragged = { $count ->
        [1] Copia { $name }
       *[other] Copia { $count } elementi
    }

# draft
dnd_copy_here = Copia qui

# draft
dnd_dropped_gone = Gli elementi rilasciati non esistono più

# draft
dnd_link_dragged = { $count ->
        [1] Collega { $name }
       *[other] Collega { $count } elementi
    }

# draft
dnd_link_here = Collega qui

# draft
dnd_move_dragged = { $count ->
        [1] Sposta { $name }
       *[other] Sposta { $count } elementi
    }

# draft
dnd_move_here = Sposta qui

# draft
dnd_no_other_pane = Non c’è un altro riquadro: dividi prima la finestra

# draft
dnd_not_copied_to_trash = Non è possibile copiare i file nel cestino: spostali lì

# draft
dnd_promise_not_written = Ciò che è stato rilasciato non è stato scritto in { $folder }: { $error }

# draft
dock_fullscreen = Schermo intero

# draft
dock_more = Altro

# draft
dock_mute = Silenzia

# draft
dock_next = Traccia successiva

# draft
dock_play_pause = Riproduci / pausa

# draft
dock_play_pause_space = Riproduci / pausa · Spazio

# draft
dock_player_said = Lettore fissato: { $track }

# draft
dock_position = { $position } / { $duration }

# draft
dock_previous = Traccia precedente

# draft
dock_reveal = Mostra questa traccia

# draft
dock_stop = Interrompi e chiudi

# draft
dock_unmute = Riattiva l’audio

# draft
drafts_notice = Questa traduzione è una bozza, non ancora del tutto rivista.

# draft
drafts_use_english = Usa l’inglese

# draft
exclusions_add = Aggiungi…

# draft
exclusions_add_answer = Aggiungi

# draft
exclusions_add_title = Aggiungi un’esclusione

# draft
exclusions_added = { $folder } aggiunto a { $category }

# draft
exclusions_already = Già nell’elenco, in { $category }: Mostralo, anziché una seconda.

# draft
exclusions_asking_title = Lasciare che gli agenti leggano questi file e queste cartelle?

# draft
exclusions_asking_why = Un agente che pilota Skwir, un plugin esterno a Skwir e un modello potrebbero allora elencarli e leggerne il contenuto.

# draft
exclusions_badge_absent = Non su questo computer

# draft
exclusions_badge_changed = Modificata

# draft
exclusions_badge_moved = Spostata qui

# draft
exclusions_badge_yours = Aggiunta da te

# draft
exclusions_beside_placeholder = Cargo.toml, *.csproj

# draft
exclusions_cancel = Annulla

# draft
exclusions_category_about = Le sue esclusioni valgono per ogni ruolo per cui le spunti; i suoi interruttori le disattivano tutte insieme.

# draft
exclusions_category_deleted = Categoria { $category } eliminata: le sue esclusioni sono tornate dov’erano

# draft
exclusions_category_made = Categoria { $category } creata

# draft
exclusions_category_name = Nome

# draft
exclusions_category_placeholder = Lavoro, Macchine virtuali

# draft
exclusions_category_renamed = Categoria { $old } rinominata in { $new }

# draft
exclusions_category_taken = Esiste già una categoria { $category }

# draft
exclusions_category_unnamed = Una categoria ha bisogno di un nome

# draft
exclusions_changed_only = Modificate

# draft
exclusions_choose = Scegli

# draft
exclusions_choose_folder = Scegli una cartella…

# draft
exclusions_copied = { $folder } copiato

# draft
exclusions_copied_builtin = { $folder } copiato: la copia è tua da modificare, quella di Skwir è deselezionata

# draft
exclusions_create = Crea

# draft
exclusions_draft_beside = Indica accanto a quale file o cartella si trova: Cargo.toml, *.csproj

# draft
exclusions_draft_beside_path = Accanto a un file, indica un nome (target), non un percorso

# draft
exclusions_draft_holding = Indica quale file contiene una cartella: .nosearch, CACHEDIR.TAG

# draft
exclusions_draft_pattern = Indica cosa nomina: un nome, un percorso da ~ o /, un glob o regex:…

# draft
exclusions_edit_title = Modifica esclusione

# draft
exclusions_edited = { $folder } modificato

# draft
exclusions_empty_category = Ancora nulla: Aggiungi… mette qui un’esclusione, oppure Sposta in dal menu di una riga

# draft
exclusions_empty_found = Nessuna delle sue esclusioni è mostrata

# draft
exclusions_empty_here = Nulla di ciò che nomina è su questo computer

# draft
exclusions_excluded_from = Escluso da

# draft
exclusions_exposure_more = Gli agenti potranno leggere { $first }, { $second } e altri { $more }.

# draft
exclusions_exposure_one = Gli agenti potranno leggere { $folder }.

# draft
exclusions_exposure_two = Gli agenti potranno leggere { $first } e { $second }.

# draft
exclusions_field_beside = Solo accanto a

# draft
exclusions_field_category = Categoria

# draft
exclusions_field_holding = Che contiene

# draft
exclusions_field_name = Nome

# draft
exclusions_field_pattern = Nome o percorso

# draft
exclusions_field_what = Cos’è

# draft
exclusions_filter_label = Filtra esclusioni

# draft
exclusions_filter_placeholder = Filtra per nome, percorso o cos’è

# draft
exclusions_fold = Comprimi

# draft
exclusions_found = { $count ->
        [1] Un’esclusione corrisponde a { $query }
       *[other] { $count } esclusioni corrispondono a { $query }
    }

# draft
exclusions_heading_count = { $kept ->
        [one] { $kept } di { $total } escluso
       *[other] { $kept } di { $total } esclusi
    }

# draft
exclusions_heading_count_found = { $shown ->
        [one] { $shown } trovato
       *[other] { $shown } trovati
    } su { $total } · { $kept ->
        [one] { $kept } escluso
       *[other] { $kept } esclusi
    }

# draft
exclusions_heading_count_here = { $shown } qui su { $total } · { $kept ->
        [one] { $kept } escluso
       *[other] { $kept } esclusi
    }

# draft
exclusions_heading_said = { $name }, { $kept ->
        [one] { $kept } di { $total } { $role ->
            [searches] escluso dalle ricerche e dalle etichette
            [agents] escluso dagli agenti
           *[index] escluso dall’indice
        }
       *[other] { $kept } di { $total } { $role ->
            [searches] esclusi dalle ricerche e dalle etichette
            [agents] esclusi dagli agenti
           *[index] esclusi dall’indice
        }
    }{ $narrowed ->
        [here] , { $shown } qui
        [found] , { $shown ->
            [one] { $shown } trovato
           *[other] { $shown } trovati
        }
       *[all] {""}
    }{ $folded ->
        [yes] , compressa
       *[no] {""}
    }

# draft
exclusions_hint_add = Invio la aggiunge, con esclusione { $role ->
        [searches] dalle ricerche e dalle etichette
        [agents] dagli agenti
       *[index] dall’indice
    }

# draft
exclusions_hint_save = Invio la salva

# draft
exclusions_hint_show = Invio la mostra nell’elenco

# draft
exclusions_holding = che contiene { $file }

# draft
exclusions_holding_placeholder = .nosearch, CACHEDIR.TAG

# draft
exclusions_index = Ciò che le ricerche lasciano fuori, che risponda un indice o no: { $count ->
        [one] { $count } esclusione
       *[other] { $count } esclusioni
    }. I tuoi segreti restano fuori dagli indici a cui Skwir può chiederlo.

# draft
exclusions_index_open = Esclusioni…

# draft
exclusions_keep_private = Mantieni privato

# draft
exclusions_kind_beside = Nome accanto a un file

# draft
exclusions_kind_holding = Cartelle che contengono un file

# draft
exclusions_kind_pattern = Nome o percorso

# draft
exclusions_kinds_named = Cosa nomina

# draft
exclusions_let_agents_read = Consenti la lettura agli agenti

# draft
exclusions_line_off = { $role ->
        [searches] Non esclusa dalle ricerche e dalle etichette: la sua categoria è disattivata
        [agents] Non esclusa dagli agenti: la sua categoria è disattivata
       *[index] Non esclusa dall’indice: la sua categoria è disattivata
    }

# draft
exclusions_line_off_under = { $off } · { $under }

# draft
exclusions_line_under = { $what } · { $meaning }

# draft
exclusions_list_named = { $role ->
        [searches] Esclusioni dalle ricerche e dalle etichette
        [agents] Esclusioni dagli agenti
       *[index] Esclusioni dall’indice
    }

# draft
exclusions_looking = Ricerca di questi file e cartelle su questo computer…

# draft
exclusions_means = Significa { $means }.

# draft
exclusions_means_here = Significa { $means }, su questo computer.

# draft
exclusions_means_not_here = Significa { $means }, non su questo computer.

# draft
exclusions_menu_add_here = Aggiungi qui un’esclusione…

# draft
exclusions_menu_delete = Elimina

# draft
exclusions_menu_duplicate = Duplica

# draft
exclusions_menu_edit = Modifica…

# draft
exclusions_menu_remove = Rimuovi

# draft
exclusions_menu_rename = Rinomina…

# draft
exclusions_menu_reset = Reimposta

# draft
exclusions_more = Altro

# draft
exclusions_more_tooltip = Altro (tasto Menu)

# draft
exclusions_mounted_kernel = i filesystem del kernel

# draft
exclusions_move_to = Sposta in

# draft
exclusions_moved = { $folder } spostato in { $category }

# draft
exclusions_names_both = File e cartelle

# draft
exclusions_names_files = File

# draft
exclusions_names_folders = Cartelle

# draft
exclusions_names_named = Esclude

# draft
exclusions_never_removed = Le esclusioni di Skwir vengono deselezionate, mai rimosse

# draft
exclusions_new_category = Nuova categoria…

# draft
exclusions_new_category_title = Nuova categoria

# draft
exclusions_none_changed = Non hai modificato nessuna esclusione di Skwir e non ne hai ancora aggiunte.

# draft
exclusions_none_here = Nessuna esclusione qui.

# draft
exclusions_none_match = Nessuna esclusione corrisponde a { $filter }.

# draft
exclusions_only_here = Solo su questo computer

# draft
exclusions_page = Esclusioni

# draft
exclusions_path_and_all = { $path } e tutto ciò che contiene

# draft
exclusions_pattern_placeholder = ~/VMs, node_modules, cmake-build-*, regex:…

# draft
exclusions_privacy = Ciò che agenti, plugin esterni a Skwir e modelli non vedono mai: { $count ->
        [one] { $count } esclusione
       *[other] { $count } esclusioni
    }, i segreti di Skwir e i tuoi.

# draft
exclusions_privacy_open = Esclusioni…

# draft
exclusions_removed = { $folder } rimosso

# draft
exclusions_rename = Rinomina

# draft
exclusions_rename_category_title = Rinomina categoria

# draft
exclusions_reset = { $folder } è tornato come lo fornisce Skwir

# draft
exclusions_reset_tooltip = Reimposta: torna come lo fornisce Skwir

# draft
exclusions_role_agents = Agenti

# draft
exclusions_role_index = L’indice

# draft
exclusions_role_searches = Ricerche ed etichette

# draft
exclusions_save = Salva

# draft
exclusions_show_it = Mostralo

# draft
exclusions_show_them = Mostrale

# draft
exclusions_switch_named = { $category } { $role ->
        [searches] esclusione dalle ricerche e dalle etichette
        [agents] esclusione dagli agenti
       *[index] esclusione dall’indice
    }

# draft
exclusions_switched_off = { $category }: { $role ->
        [searches] esclusione dalle ricerche e dalle etichette disattivata
        [agents] esclusione dagli agenti disattivata
       *[index] esclusione dall’indice disattivata
    }

# draft
exclusions_switched_on = { $category }: { $role ->
        [searches] esclusione dalle ricerche e dalle etichette attivata
        [agents] esclusione dagli agenti attivata
       *[index] esclusione dall’indice attivata
    }

# draft
exclusions_ticked = { $folder }: { $role ->
        [searches] esclusione dalle ricerche e dalle etichette attiva
        [agents] esclusione dagli agenti attiva
       *[index] esclusione dall’indice attiva
    }

# draft
exclusions_ticked_off = { $folder } selezionato; la sua categoria è disattivata per { $role ->
        [searches] le ricerche e le etichette
        [agents] gli agenti
       *[index] l’indice
    }

# draft
exclusions_unfold = Espandi

# draft
exclusions_unreadable = { $count ->
        [one] Non applicata, perché non può essere letta: { $problems }
       *[other] Non applicate, perché non possono essere lette: { $problems }
    }

# draft
exclusions_unreadable_others = { $count ->
        [one] { $count } altra
       *[other] { $count } altre
    }

# draft
exclusions_unticked = { $folder }: { $role ->
        [searches] esclusione dalle ricerche e dalle etichette non più attiva
        [agents] esclusione dagli agenti non più attiva
       *[index] esclusione dall’indice non più attiva
    }

# draft
exclusions_unticked_off = { $folder } deselezionato; la sua categoria è disattivata per { $role ->
        [searches] le ricerche e le etichette
        [agents] gli agenti
       *[index] l’indice
    }

# draft
exclusions_what_placeholder = Macchine virtuali

# draft
finishing_about = Chiusura in corso

# draft
finishing_about_asks = Apri Skwir per rispondere

# draft
finishing_about_paused = { $what }: in pausa

# draft
finishing_about_stopped = { $title }: interrotta

# draft
finishing_about_waiting = In attesa del suo turno

# draft
finishing_about_waits_for_server = In attesa del suo server

# draft
finishing_actions = { $count ->
        [one] { $count } operazione
       *[other] { $count } operazioni
    }

# draft
finishing_title = Chiusura in corso

# draft
finishing_title_asks = Un’operazione richiede una risposta

# draft
finishing_title_count = Chiusura in corso: { $count ->
        [one] { $count } operazione
       *[other] { $count } operazioni
    }

# draft
finishing_title_stopped = Un’operazione si è interrotta

# draft
finishing_title_waits_for_server = In attesa del server

# draft
fonts_system = il carattere di sistema

# draft
form_back = Indietro

# draft
form_cancel = Annulla

# draft
form_choices = Scelte

# draft
form_choose = Scegli…

# draft
form_fewer_options = Meno opzioni

# draft
form_folders = Cartelle

# draft
form_icon_archive = Archivio

# draft
form_icon_bookmark = Segnalibro

# draft
form_icon_calendar = Calendario

# draft
form_icon_code = Codice

# draft
form_icon_comment = Commento

# draft
form_icon_copy = Copia

# draft
form_icon_crop = Ritaglia

# draft
form_icon_cube = Modello 3D

# draft
form_icon_cut = Taglia

# draft
form_icon_document = Documento

# draft
form_icon_external = Apri altrove

# draft
form_icon_eye = Visualizza

# draft
form_icon_file_plus = Nuovo file

# draft
form_icon_filter = Filtra

# draft
form_icon_folder = Cartella

# draft
form_icon_folder_plus = Nuova cartella

# draft
form_icon_globe = Web

# draft
form_icon_grid = Griglia

# draft
form_icon_history = Cronologia

# draft
form_icon_home = Cartella personale

# draft
form_icon_image = Immagine

# draft
form_icon_info = Informazioni

# draft
form_icon_keyboard = Tastiera

# draft
form_icon_layers = Livelli

# draft
form_icon_link = Collegamento

# draft
form_icon_lock = Blocco

# draft
form_icon_mail = Posta

# draft
form_icon_map = Mappa

# draft
form_icon_move = Sposta

# draft
form_icon_music = Musica

# draft
form_icon_network = Rete

# draft
form_icon_none = Nessuna icona

# draft
form_icon_open = Apri

# draft
form_icon_paste = Incolla

# draft
form_icon_pin = Fissa

# draft
form_icon_play = Riproduci

# draft
form_icon_plugin = Plugin

# draft
form_icon_power = Alimentazione

# draft
form_icon_printer = Stampante

# draft
form_icon_reading = Lettura

# draft
form_icon_refresh = Aggiorna

# draft
form_icon_rename = Rinomina

# draft
form_icon_search = Cerca

# draft
form_icon_settings = Impostazioni

# draft
form_icon_shelf = Mensola

# draft
form_icon_shuffle = Casuale

# draft
form_icon_sliders = Regola

# draft
form_icon_sort = Ordina

# draft
form_icon_star = Stella

# draft
form_icon_tag = Etichetta

# draft
form_icon_terminal = Terminale

# draft
form_icon_trash = Cestino

# draft
form_icon_usage = Occupazione del disco

# draft
form_icon_video = Video

# draft
form_icon_volume = Audio

# draft
form_icon_warning = Avviso

# draft
form_icons = Icone

# draft
form_icons_filter = Filtra icone

# draft
form_icons_filter_label = Filtra le icone

# draft
form_icons_own = Di Skwir

# draft
form_icons_theme = Del desktop

# draft
form_keys = Invio per confermare, Esc per annullare

# draft
form_more_options = Altre opzioni ({ $count })

# draft
form_nothing_matches = Nessuna corrispondenza

# draft
form_pair_add = Aggiungi

# draft
form_pair_name = Nome

# draft
form_pair_name_of = { $field }: nome

# draft
form_pair_remove = Rimuovi

# draft
form_pair_value = Valore

# draft
form_pair_value_of = { $field }: valore

# draft
form_required = { $field } *

# draft
form_rows_shown = { $first }–{ $last } di { $count }: le frecce scorrono oltre

# draft
form_save_in_folder = Salvato nella cartella { $folder }, con il nome { $name }

# draft
form_save_named = Con il nome { $name }

# draft
form_save_no_folder = Non esiste la cartella { $path }

# draft
form_save_refused = Impossibile salvare { $name }: { $why }

# draft
form_save_there_already = { $name } esiste già: salvando verrà chiesto se sostituirlo

# draft
form_save_whole_path = Digita il percorso completo della cartella, dalla radice o da ~

# draft
form_secret_forget = Dimentica

# draft
form_secret_kept = Conservata: digitane un’altra per sostituirla

# draft
form_secret_not_set = Non impostato

# draft
form_suggestions = Suggerimenti

# draft
form_type_to_filter = Digita per filtrare

# draft
form_unfold_folders = Cartelle

# draft
form_waiting_keys = Esc per annullare

# draft
format_dimensions = { $width } × { $height }

# draft
format_facts = { $first } · { $then }

# draft
format_left_few_seconds = mancano pochi secondi

# draft
format_left_hours = mancano circa { $hours } h

# draft
format_left_hours_minutes = mancano circa { $hours } h { $minutes } min

# draft
format_left_minutes = mancano circa { $minutes } min

# draft
format_left_more_than_a_day = manca più di un giorno

# draft
format_left_seconds = mancano circa { $seconds } s

# draft
format_number = { $count }

# draft
format_speed = { $size }/s

# draft
format_today = Oggi { $time }

# draft
format_took_hours = { $hours } h

# draft
format_took_hours_minutes = { $hours } h { $minutes } min

# draft
format_took_minutes = { $minutes } min

# draft
format_took_minutes_seconds = { $minutes } min { $seconds } s

# draft
format_took_seconds = { $seconds } s

# draft
format_weekday_time = { $weekday } { $time }

# draft
format_yesterday = Ieri { $time }

# draft
fullscreen_controls = Controlli

# draft
fullscreen_kept_on = Visione di un film o di una presentazione

# draft
fullscreen_slideshow_ended = La presentazione è terminata all’ultima immagine

# draft
fullscreen_slideshow_pictures = Una presentazione mostra immagini

# draft
glyphs_missing = Nessun carattere installato ha le lettere di alcuni testi qui, quindi appaiono come riquadri. Installa { $font } per leggerli: la guida di Skwir indica il suo pacchetto su ogni sistema.

# draft
glyphs_missing_letter = Nessun carattere installato ha le lettere di alcuni testi qui (la prima è { $letter }), quindi appaiono come riquadri. Installa un carattere che le abbia: la guida di Skwir indica i pacchetti di Noto su ogni sistema.

# draft
grid_caption_accessed_description = Sotto ogni nome nella griglia, quando è stato letto l’ultima volta, come lo conserva il sistema.

# draft
grid_caption_accessed_title = Ultimo accesso sotto i nomi

# draft
grid_caption_created_description = Sotto ogni nome nella griglia, quando è stato creato, dove il sistema lo conserva.

# draft
grid_caption_created_title = Creazione sotto i nomi

# draft
grid_caption_deleted_description = Sotto ogni nome nella griglia, quando è stato messo nel cestino, dove sono elencati i file del cestino.

# draft
grid_caption_deleted_title = Eliminazione sotto i nomi

# draft
grid_caption_dimensions_description = Sotto ogni nome nella griglia, la dimensione di un’immagine in pixel, dove un plugin la legge.

# draft
grid_caption_dimensions_title = Dimensioni sotto i nomi

# draft
grid_caption_duration_description = Sotto ogni nome nella griglia, quanto dura un suono o un film, dove un plugin lo legge.

# draft
grid_caption_duration_title = Durata sotto i nomi

# draft
grid_caption_folder_description = Sotto ogni nome nella griglia, la cartella in cui si trova, dove sono elencati file di molte cartelle: una ricerca, un’etichetta, la Mensola, Recenti.

# draft
grid_caption_folder_title = Cartella sotto i nomi

# draft
grid_caption_kind_description = Sotto ogni nome nella griglia, che genere di file è, come Immagine o Documento.

# draft
grid_caption_kind_title = Genere sotto i nomi

# draft
grid_caption_matched_description = Sotto ogni nome della griglia, in una ricerca di parole nei file, dove sono state trovate nel documento: la prima pagina, diapositiva o il primo capitolo che le contiene.

# draft
grid_caption_matched_title = Corrispondenza sotto i nomi

# draft
grid_caption_modified_description = Sotto ogni nome nella griglia, quando è cambiato l’ultima volta.

# draft
grid_caption_modified_title = Modifica sotto i nomi

# draft
grid_caption_owner_description = Sotto ogni nome nella griglia, a chi appartiene.

# draft
grid_caption_owner_title = Proprietario sotto i nomi

# draft
grid_caption_rating_description = Sotto ogni nome nella griglia, le stelle assegnate, dove sono conservate le sue annotazioni.

# draft
grid_caption_rating_title = Valutazione sotto i nomi

# draft
grid_caption_size_description = Sotto ogni nome nella griglia, la dimensione del file o quanti file contiene una posizione.

# draft
grid_caption_size_title = Dimensione sotto i nomi

# draft
grid_caption_tags_description = Sotto ogni nome nella griglia, una riga delle sue etichette, quante ne stanno, poi dei puntini.

# draft
grid_caption_tags_more = L’immagine resta quindi libera.

# draft
grid_caption_tags_title = Etichette sotto i nomi

# draft
grid_caption_taken_description = Sotto ogni nome nella griglia, quando è stata scattata una foto o girato un film, secondo l’orologio della sua fotocamera, dove un plugin lo legge.

# draft
grid_caption_taken_title = Data di ripresa sotto i nomi

# draft
grid_caption_type_description = Sotto ogni nome nella griglia, il tipo di ogni file, ad esempio documento PDF.

# draft
grid_caption_type_title = Tipo sotto i nomi

# draft
grid_caption_vcs_description = Sotto ogni nome nella griglia, ciò che Git dice di esso in un repository: modificato, in stage, nuovo, in conflitto o ignorato.

# draft
grid_caption_vcs_title = Stato Git sotto i nomi

# draft
history_being_put_back = Ripristino in corso…

# draft
history_being_undone = Annullamento in corso…

# draft
history_empty = Ancora nulla da annullare

# draft
history_go_to = Vai a { $title }

# draft
history_held_done = Annulla prima { $title }: ha toccato ciò che questa azione ha fatto

# draft
history_held_for_good = { $title } ha eliminato definitivamente ciò che questa azione aveva fatto

# draft
history_held_running = { $title } è in corso e tocca ciò che questa azione ha fatto

# draft
history_held_undone = Ripeti prima { $title }: ha toccato ciò che questa azione ha fatto

# draft
history_held_waiting = { $title } è in attesa del suo turno e tocca ciò che questa azione ha fatto

# draft
history_name = Cronologia annullamenti

# draft
history_never = Non può essere annullata

# draft
history_no_longer = Non più nella cronologia

# draft
history_nothing_to_undo = Nulla da annullare

# draft
history_once_ended = Verrà annullata al termine

# draft
history_redo = Ripeti

# draft
history_row_heard_state = { $title }, { $state }

# draft
history_row_heard_state_why = { $title }, { $state }, { $why }

# draft
history_row_heard_why = { $title }, { $why }

# draft
history_state_running = in corso

# draft
history_state_undone = annullata

# draft
history_state_waiting = in attesa

# draft
history_undo = Annulla

# draft
history_undo_footer = Annulla

# draft
history_undo_tip = Annulla { $title }

# draft
history_undo_tip_once = Annulla { $title } (al termine)

# draft
history_undo_with = { $count ->
        [1] Annulla entrambe
       *[other] Annulla con { $count } successive
    }

# draft
history_undone_already = Già annullata

# draft
history_view_copy_hash = Copia hash

# draft
history_view_copy_short_hash = Copia hash breve

# draft
history_view_copy_summary = Copia riepilogo

# draft
history_view_ref_current = { $name } (attivo)

# draft
history_view_ref_remote = { $name } (remoto)

# draft
history_view_ref_tag = etichetta { $name }

# draft
history_view_refs = { $names }

# draft
history_view_the_hash = l’hash del commit

# draft
history_view_the_short_hash = l’hash breve del commit

# draft
history_view_the_summary = il riepilogo del commit

# draft
history_with_keys = { $tip } ({ $keys })

# draft
icons_badge_pause = Pausa

# draft
icons_badge_paused_tip = In pausa · clic per riprodurre

# draft
icons_badge_play = Riproduci

# draft
icons_badge_playing_tip = In riproduzione · clic per mettere in pausa

# draft
icons_plays_paused = in pausa

# draft
icons_plays_playing = in riproduzione

# draft
icons_too_large = L’icona supera il limite di { $size } per l’anteprima

# draft
inspector_cell_said = { $column }: { $cell }

# draft
inspector_chapter_refused = Inserisci un numero di capitolo da 1 a { $last }

# draft
inspector_collapse_all = Comprimi tutto

# draft
inspector_expand_all = Espandi tutto

# draft
inspector_find = Trova…

# draft
inspector_find_hex = Testo o esadecimale: 00 ff 7a

# draft
inspector_find_hint = Invio per il risultato successivo

# draft
inspector_full_width = Larghezza piena

# draft
inspector_go_to_chapter = Vai al capitolo

# draft
inspector_hex_row = { $cells }

# draft
inspector_history_heading = { $names } · { $day }

# draft
inspector_history_names = { $names }

# draft
inspector_jump = Vai al byte con offset

# draft
inspector_lines = { $count ->
        [one] { $count } riga
       *[other] { $count } righe
    }

# draft
inspector_lines_so_far = { $count ->
        [one] { $count } riga
       *[other] { $count } righe
    }…

# draft
inspector_next_page = Pagina successiva · ]

# draft
inspector_next_page_name = Pagina successiva

# draft
inspector_next_section = Sezione successiva · ]

# draft
inspector_next_section_name = Sezione successiva

# draft
inspector_no_earlier_match = Nessun risultato precedente in questo capitolo

# draft
inspector_no_label = Nessun collegamento ha questa etichetta

# draft
inspector_no_link = Nessun collegamento in vista

# draft
inspector_no_match = Nessun risultato in questa sezione

# draft
inspector_page_printed_refused = Inserisci un numero di pagina stampato nel libro, da { $first } a { $last }

# draft
inspector_previous_page = Pagina precedente · [

# draft
inspector_previous_page_name = Pagina precedente

# draft
inspector_previous_section = Sezione precedente · [

# draft
inspector_previous_section_name = Sezione precedente

# draft
inspector_text_size = Dimensione del testo

# draft
inspector_text_size_default = Come nelle Impostazioni

# draft
inspector_too_deep = Apri direttamente quel file per guardare più a fondo

# draft
inspector_unit_chapters = Capitoli

# draft
inspector_unpacked = { $size } estratti

# draft
inspector_wrap_lines = A capo automatico

# draft
keep_tabs_asked_setting = Se Skwir ha chiesto, la prima volta che sei uscito con più schede aperte, di riaprirle la volta successiva

# draft
keep_tabs_close = Chiudi

# draft
keep_tabs_close_keys = Invio per mantenere e chiudere

# draft
keep_tabs_detail = Skwir aprirà le finestre e le schede che lasci aperte a ogni avvio. Puoi cambiarlo in Impostazioni › Generale › Avvio.

# draft
keep_tabs_keep_and_close = Mantieni e chiudi

# draft
keep_tabs_keep_and_quit = Mantieni ed esci

# draft
keep_tabs_question = { $count ->
        [one] Mantenere la tua scheda per la prossima volta?
       *[other] Mantenere le tue { $count } schede per la prossima volta?
    }

# draft
keep_tabs_quit = Esci

# draft
keep_tabs_quit_keys = Invio per mantenere e uscire

# draft
keymap_anywhere = Ovunque

# draft
keymap_choose = { $title }…

# draft
keymap_conditions = { $conditions }

# draft
keymap_flag_choosing = mentre la finestra risponde alla finestra di dialogo di un altro programma

# draft
keymap_flag_completes = mentre ciò che si scrive può essere completato

# draft
keymap_flag_creates = dove si possono creare nuove posizioni

# draft
keymap_flag_dir = su una cartella

# draft
keymap_flag_drops = dove si possono rilasciare file

# draft
keymap_flag_empty = nulla di selezionato

# draft
keymap_flag_file = su un file

# draft
keymap_flag_filtered = filtrato per nome

# draft
keymap_flag_floats = mentre un pannello è aperto sopra i file

# draft
keymap_flag_folder = in una cartella

# draft
keymap_flag_folders = nell’albero delle cartelle

# draft
keymap_flag_labelling = mentre i collegamenti hanno un’etichetta

# draft
keymap_flag_lists = mentre il suo elenco è visibile

# draft
keymap_flag_offers = mentre un campo propone una voce da scegliere

# draft
keymap_flag_opens = dove Invio ha un effetto proprio della posizione

# draft
keymap_flag_package = su un pacchetto

# draft
keymap_flag_place = su un’etichetta o un’altra posizione

# draft
keymap_flag_planning = mentre si elabora un piano

# draft
keymap_flag_plays = mentre è mostrato un video o un audio tra questi

# draft
keymap_flag_reference = in un campo che indica cosa accetta

# draft
keymap_flag_refs = dove la rimozione lascia i file dove sono

# draft
keymap_flag_restores = nel cestino

# draft
keymap_flag_search = in una ricerca

# draft
keymap_flag_selection = con una selezione

# draft
keymap_flag_single = un elemento selezionato

# draft
keymap_flag_split = vista divisa

# draft
keymap_flag_sweep = selezionando mentre il cursore si sposta

# draft
keymap_flag_typing = mentre si digita un nome per trovare un file

# draft
keymap_flag_unplayed = nello sguardo rapido o nel visualizzatore di file prima della riproduzione

# draft
keymap_flag_walks = nello sguardo rapido o nel visualizzatore di file

# draft
keymap_go_home = Vai alla tua cartella personale

# draft
keymap_go_to = Vai a { $folder }

# draft
keymap_key_alt = Alt

# draft
keymap_key_backspace = Backspace

# draft
keymap_key_ctrl = Ctrl

# draft
keymap_key_delete = Canc

# draft
keymap_key_end = Fine

# draft
keymap_key_enter = Invio

# draft
keymap_key_escape = Esc

# draft
keymap_key_fn = Fn

# draft
keymap_key_function = F{ $number }

# draft
keymap_key_home = Inizio

# draft
keymap_key_insert = Ins

# draft
keymap_key_menu = Menu

# draft
keymap_key_page_down = PagGiù

# draft
keymap_key_page_up = PagSu

# draft
keymap_key_shift = Maiusc

# draft
keymap_key_space = Spazio

# draft
keymap_key_super = Super

# draft
keymap_key_tab = Tab

# draft
keymap_not = non { $condition }

# draft
keymap_place_about = Informazioni su Skwir

# draft
keymap_place_activity = Attività

# draft
keymap_place_address = Barra degli indirizzi

# draft
keymap_place_bulk = Rinomina in blocco

# draft
keymap_place_bulk_case = Maiuscole e minuscole della rinomina in blocco

# draft
keymap_place_choose = Scelta da un elenco

# draft
keymap_place_chooser = Finestra di dialogo di un altro programma

# draft
keymap_place_confirm = Finestre di conferma

# draft
keymap_place_form = Moduli

# draft
keymap_place_fullscreen = Anteprima a schermo intero

# draft
keymap_place_image = Anteprima dell’immagine

# draft
keymap_place_inspector = Anteprime strutturate

# draft
keymap_place_map = Anteprima della mappa

# draft
keymap_place_media = Lettore multimediale

# draft
keymap_place_member = Un file mostrato da un archivio o da un messaggio

# draft
keymap_place_members = File di un archivio o di un messaggio

# draft
keymap_place_menu = Menu contestuale

# draft
keymap_place_modal = Finestre di dialogo

# draft
keymap_place_model = Anteprima del modello 3D

# draft
keymap_place_palette = Tavolozza dei comandi

# draft
keymap_place_pane = Elenco dei file

# draft
keymap_place_peek = Sguardo rapido

# draft
keymap_place_player = Lettore fissato

# draft
keymap_place_preview = Documenti e anteprime strutturate

# draft
keymap_place_preview_find = Ricerca nell’anteprima

# draft
keymap_place_reader = Lettore di documenti

# draft
keymap_place_review = Revisione del piano

# draft
keymap_place_settings = Impostazioni

# draft
keymap_place_shortcuts = Riepilogo delle scorciatoie

# draft
keymap_place_sidebar = Barra laterale

# draft
keymap_place_slideshow = Immagine a schermo intero

# draft
keymap_place_tag_editor = Editor delle etichette

# draft
keymap_place_terminal = Terminale

# draft
keymap_place_text = Testo nell’anteprima

# draft
keymap_place_timeline = Linea del tempo

# draft
keymap_place_toolbars = Barre degli strumenti

# draft
keymap_place_view_buttons = Pulsanti della vista

# draft
keymap_place_viewer = Visualizzatore di file

# draft
keymap_place_volume = Volume

# draft
keymap_place_with_conditions = { $place } ({ $conditions })

# draft
keymap_places = { $places }

# draft
keymap_view = Vista { $view }

# draft
keymap_views = Viste

# draft
keys_add_anywhere = Ovunque nella finestra

# draft
keys_add_tip = Aggiungi tasti

# draft
keys_anywhere = Ovunque

# draft
keys_arg_is_a_number = { $argument } è un numero

# draft
keys_arg_needed = { $argument } è obbligatorio

# draft
keys_arg_unreadable = { $argument }: { $error }

# draft
keys_back_to_list = Torna all’elenco

# draft
keys_cancel = Annulla

# draft
keys_chip_conditions = { $conditions }. { $tip }

# draft
keys_chip_default = Fai clic per modificare o rimuovere.

# draft
keys_chip_hidden = Non lo esegue più: una tua scorciatoia ha preso questi tasti. Fai clic per ripristinare.

# draft
keys_chip_yours = Tua. Fai clic per modificare o rimuovere.

# draft
keys_choose_first = Scegli prima cosa eseguono i tasti

# draft
keys_edit_as_records = Modifica come record

# draft
keys_esc_is_a_key = Anche Esc è un tasto qui: Annulla è a un clic di distanza.

# draft
keys_filter = Filtra per azione o tasti

# draft
keys_find = Trova per tasti

# draft
keys_find_clear = Cancella

# draft
keys_found_place = Tastiera: { $place }

# draft
keys_free = Libera questi tasti

# draft
keys_heading_add = Nuovi tasti per { $action } · { $place }

# draft
keys_heading_change = { $keys } per { $action } · { $place }

# draft
keys_heading_find = Trova le azioni di un tasto

# draft
keys_heading_reset = Ripristina i tasti di Skwir per { $action } · { $place }

# draft
keys_heading_restore = { $keys } non esegue più { $action } · { $place }

# draft
keys_inside = Tasti nelle finestre di dialogo e nei menu ({ $count })

# draft
keys_needs_a_key = { $action } richiede un tasto: assegnane prima un altro

# draft
keys_needs_a_key_in = { $action } richiede un tasto in { $place }: assegnane prima un altro

# draft
keys_new_another = Un altro comando

# draft
keys_new_arguments = I suoi argomenti

# draft
keys_new_cancel = Annulla

# draft
keys_new_keys = I tasti

# draft
keys_new_optional = facoltativo

# draft
keys_new_press = Premi i tasti…

# draft
keys_new_runs = Cosa eseguono i tasti

# draft
keys_new_save = Salva

# draft
keys_new_shortcut = Nuova scorciatoia…

# draft
keys_new_where = Dove funzionano

# draft
keys_no_action_matches = Nessuna azione corrisponde a { $filter }.

# draft
keys_no_changed_matches = Nessun tasto da te modificato corrisponde a { $filter }.

# draft
keys_no_shortcut_matches = Nessuna scorciatoia corrisponde a { $filter }.

# draft
keys_none_changed = Non hai ancora modificato alcun tasto.

# draft
keys_none_has_keys = Nessuna azione ha questi tasti.

# draft
keys_not_kept = Questi tasti non possono essere mantenuti

# draft
keys_note_besides = { $keys } esegue ancora { $action } in { $place }.

# draft
keys_note_deeper = In { $place }, { $keys } esegue ancora { $action }: i tasti propri di una posizione hanno la precedenza.

# draft
keys_note_deeper_many = { $count ->
       *[other] { $keys } esegue ancora ciò che esegue in { $count } posizioni che lo assegnano da sé ({ $some }): i tasti propri di una posizione hanno la precedenza.
    }

# draft
keys_note_deeper_more = { $count ->
        [one] { $count } altra
       *[other] altre { $count }
    }

# draft
keys_note_elsewhere = Altrove, { $keys } esegue ancora { $action }.

# draft
keys_note_fields = In un campo di testo, { $keys } continua a digitare: un campo mantiene i suoi caratteri.

# draft
keys_note_has = Ha già { $keys } qui.

# draft
keys_note_lost = { $keys } smette anche di eseguire { $action } ({ $place }).

# draft
keys_note_replaces = { $keys } esegue ora { $action } ({ $place }): la tua scorciatoia la sostituisce lì.

# draft
keys_note_typing = Una lettera assegnata nell’elenco dei file smette di digitare un nome per saltarvi; poi / trova un nome.

# draft
keys_note_waiting = La tua scorciatoia { $action } attende su { $keys } il suo plugin: quando tornerà, verrà eseguita la più recente delle due.

# draft
keys_note_waiting_goes = La tua scorciatoia { $action }, in attesa su { $keys } del suo plugin, viene rimossa: la tua prende questi tasti lì.

# draft
keys_press_again = Premi di nuovo

# draft
keys_press_first = Premi prima i tasti

# draft
keys_press_next = poi il tasto successivo…

# draft
keys_press_prompt = Premi i tasti…

# draft
keys_press_to_find = Premi i tasti da cercare…

# draft
keys_remove = Rimuovi questi tasti

# draft
keys_reset_detail = I suoi tasti tornano a quelli di Skwir e le tue scorciatoie che li avevano presi vengono rimosse.

# draft
keys_reset_save = Ripristina i tasti di Skwir

# draft
keys_reset_tip = Ripristina i tasti di Skwir

# draft
keys_restore = Ripristina

# draft
keys_restore_freed = Hai liberato questi tasti. Il ripristino li restituisce.

# draft
keys_restore_hider = La tua scorciatoia per { $action } ha preso questi tasti. Il ripristino la rimuove.

# draft
keys_save = Salva

# draft
keys_search_commands = Cerca comandi

# draft
keys_show_all = Tutte le azioni

# draft
keys_show_changed = Modificate da te

# draft
keys_show_changed_count = Modificate da te ({ $count })

# draft
keys_show_keyed = Con tasti

# draft
keys_then_another = Poi un altro tasto

# draft
keys_type_placeholder = ctrl-shift-n, oppure g h per un tasto dopo l’altro

# draft
keys_type_them = Digitali

# draft
keys_waiting = { $count ->
        [1] Una delle tue scorciatoie attende un plugin disattivato: tornerà con esso.
       *[other] { $count } delle tue scorciatoie attendono plugin disattivati: torneranno con essi.
    }

# draft
keys_without_keys = Senza tasti

# draft
layout_close_left = Chiudi il riquadro sinistro

# draft
layout_close_lower = Chiudi il riquadro inferiore

# draft
layout_close_right = Chiudi il riquadro destro

# draft
layout_close_upper = Chiudi il riquadro superiore

# draft
layout_not_member = { $value } non è una posizione valida per l’anteprima di un file in un archivio

# draft
layout_not_panes = { $value } non è un modo valido di disporre i riquadri

# draft
layout_not_preview = { $value } non è una posizione valida per l’anteprima

# draft
layout_split_rows = Dividi i riquadri uno sopra l’altro

# draft
layout_split_side = Dividi i riquadri affiancati

# draft
leaving_editing_close = Termina la modifica e chiudi

# draft
leaving_editing_detail = Skwir cifra ciò che vi salvi solo finché è in esecuzione. Salva prima le modifiche e chiudi l’applicazione: ciò che vi viene salvato dopo va perso.

# draft
leaving_editing_keys = Invio per terminare la modifica

# draft
leaving_editing_question = Ancora in modifica: { $files }

# draft
leaving_editing_quit = Termina la modifica ed esci

# draft
links_inside_folder = { $path } è una cartella di { $container }

# draft
links_inside_missing = { $container } non contiene { $path }

# draft
links_inside_out = Questo collegamento porta fuori da { $container }

# draft
links_inside_unlisted = Questo collegamento indica un file all’interno di { $container }, i cui file non sono elencati qui per seguirlo

# draft
links_no_anchor = { $file } non contiene { $anchor }

# draft
links_no_file = Quel collegamento non indica un file

# draft
links_not_there = { $name } non è presente

# draft
links_nowhere = Questo collegamento non porta a nulla che si possa aprire

# draft
links_only_addresses = Da qui si aprono solo i collegamenti web e di posta

# draft
links_open_failed = Impossibile aprire il collegamento: { $error }

# draft
links_to_page = Pagina { $page }

# draft
list_column_accessed_description = Mostra quando ogni elemento è stato letto l’ultima volta, come lo conserva il sistema.

# draft
list_column_created_description = Mostra quando ogni elemento è stato creato, dove il sistema lo conserva.

# draft
list_column_deleted_description = Mostra quando ogni file è stato messo nel cestino, dove si elencano i file del cestino.

# draft
list_column_dimensions_description = Mostra la dimensione delle immagini in pixel, dove un plugin la legge.

# draft
list_column_duration_description = Mostra la durata di suoni e film, dove un plugin la legge.

# draft
list_column_folder_description = Mostra la cartella in cui si trova ogni file, dove sono elencati file di molte cartelle: una ricerca, un’etichetta, la Mensola, Recenti.

# draft
list_column_folder_more = È l’ultima colonna a cedere il posto.

# draft
list_column_kind_description = Mostra che genere di file è ciascuno, ad esempio Immagine o Documento.

# draft
list_column_matched_description = In una ricerca di parole nei file, mostra dove sono state trovate in ogni documento: la prima pagina, diapositiva o il primo capitolo che le contiene, e in quanti altri ci sono.

# draft
list_column_modified_description = Mostra quando ogni elemento è cambiato l’ultima volta.

# draft
list_column_owner_description = Mostra a chi appartiene ogni elemento.

# draft
list_column_rating_description = Mostra le stelle assegnate a ogni file, dove sono conservate le sue annotazioni.

# draft
list_column_rating_more = È la prima colonna a cedere il posto in un riquadro stretto.

# draft
list_column_size_description = Mostra la dimensione dei file.

# draft
list_column_taken_description = Mostra quando sono state scattate le foto e girati i film, secondo l’orologio della loro fotocamera, dove un plugin lo legge.

# draft
list_column_type_description = Mostra il tipo di ogni file, ad esempio documento PDF.

# draft
list_column_vcs_description = Mostra ciò che Git dice di ogni file in un repository: modificato, in stage, nuovo, in conflitto o ignorato, e di una cartella ciò che contiene.

# draft
list_header_ascending = { $label } ▲

# draft
list_header_descending = { $label } ▼

# draft
list_type_place = Posizione

# draft
loading_cancel = Annulla

# draft
loading_cancel_back = Interrompi l’apertura e torna indietro

# draft
loading_cancel_home = Interrompi l’apertura e vai alla cartella personale

# draft
loading_disconnect = Disconnetti

# draft
loading_disconnect_tip = Rilascia il server, come fa Espelli nella barra laterale

# draft
loading_go_back = Indietro

# draft
loading_go_back_tip = Indietro

# draft
loading_go_home = Vai alla Cartella personale

# draft
loading_go_home_tip = Vai alla cartella personale

# draft
loading_location = Caricamento della posizione…

# draft
loading_location_read = Caricamento della posizione… { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
loading_not_answering = { $name } non risponde…

# draft
loading_opening = Apertura { GENDER($place) ->
        [masculine] { FORM($place, case: "di") }
        [feminine] { FORM($place, case: "di") }
       *[other] di { $place }
    }…

# draft
loading_partly_failed = Non è stato possibile leggere una parte di questa posizione: { $error }

# draft
loading_searching = Ricerca in corso…

# draft
map_background = Sfondo della mappa

# draft
map_file_tiles_failed = Impossibile leggere le tessere della mappa di questo file: { $error }

# draft
map_holds = { $holds }

# draft
map_holds_areas = { $count ->
        [one] { $count } area
       *[other] { $count } aree
    }

# draft
map_holds_lines = { $count ->
        [one] { $count } linea
       *[other] { $count } linee
    }

# draft
map_holds_nothing = Nulla con una posizione

# draft
map_holds_places = { $count ->
        [one] { $count } luogo
       *[other] { $count } luoghi
    }

# draft
map_manage_backgrounds = Gestisci sfondi…

# draft
map_manage_backgrounds_tip = Gestisci sfondi

# draft
map_no_streets = Le strade non sono disegnate su questo sfondo della mappa; un altro può mostrarle

# draft
map_open_external = Apri in Mappe

# draft
map_open_failed = Nessuna applicazione apre le posizioni sulla mappa: { $error }

# draft
map_point_end = Fine

# draft
map_point_of = { $name }, { $index } di { $count }

# draft
map_point_picture = Immagine

# draft
map_point_place = Luogo

# draft
map_point_said = { $point }, { $at }

# draft
map_point_start = Inizio

# draft
map_point_stop = Sosta

# draft
map_point_track = Traccia

# draft
map_said = Mappa: { $name }

# draft
map_said_holds = { $holds }. PagGiù e PagSu vanno da un luogo all’altro, le frecce spostano la mappa, i tasti dello zoom la ingrandiscono o riducono, Ctrl+0 la adatta di nuovo

# draft
map_tiles_failed = Impossibile caricare le tessere della mappa: { $error }

# draft
map_tiles_not_a_picture = la tessera non è un’immagine

# draft
map_view_area = Quest’area

# draft
map_view_area_tip = Cerca le immagini e i video di questa cartella e delle sue sottocartelle realizzati nell’area mostrata

# draft
map_view_figure = Mappa

# draft
map_view_figure_said = { $said }. PagGiù e PagSu vanno da un luogo all’altro

# draft
map_view_fit = Adatta la mappa ai suoi file · Inizio

# draft
map_view_gather = Raggruppa di nuovo in un conteggio i file di uno stesso luogo

# draft
map_view_nothing = Nulla qui dice dove si trova

# draft
map_view_nothing_detail = Nessuna immagine o traccia di questa posizione ha una posizione geografica. Le immagini ne conservano una quando la fotocamera sapeva dove si trovava.

# draft
map_view_placed = { $placed ->
        [one] { $placed } file posizionato
       *[other] { $placed } file posizionati
    }

# draft
map_view_placed_without = { $placed ->
        [one] { $placed } file posizionato
       *[other] { $placed } file posizionati
    } · { $without } senza posizione

# draft
map_view_placing = Posizionamento… { $placed ->
        [one] { $placed } file posizionato
       *[other] { $placed } file posizionati
    } · { $looked ->
        [one] { $looked } di { $candidates } esaminato
       *[other] { $looked } di { $candidates } esaminati
    }

# draft
map_view_search_subfolders = Cerca nelle sottocartelle

# draft
map_view_spread = Distribuisci attorno a un luogo i file realizzati lì, nell’ordine in cui sono stati ripresi

# draft
map_view_subfolders = Sottocartelle

# draft
map_view_subfolders_tip = Mostra anche le immagini e le tracce delle sottocartelle

# draft
media_audio_tracks = Audio

# draft
media_autoplay = Riproduci alla selezione

# draft
media_continue_tip = Al termine di una traccia: { $mode }

# draft
media_continue_title = Al termine di una traccia

# draft
media_keep_playing = Continua a riprodurre durante la navigazione

# draft
media_mute = Silenzia

# draft
media_muted = Silenziato

# draft
media_next_track = Traccia successiva

# draft
media_play_pause = Riproduci / pausa

# draft
media_position = Posizione

# draft
media_position_of = { $position } di { $duration }

# draft
media_previous_track = Traccia precedente

# draft
media_speed = Velocità di riproduzione

# draft
media_speed_value = { $speed }×

# draft
media_subtitles = Sottotitoli

# draft
media_subtitles_off = Disattivati

# draft
media_unmute = Riattiva audio

# draft
media_volume = Volume

# draft
media_volume_level = Volume · { $percent }%

# draft
media_volume_muted = Volume · disattivato

# draft
media_volume_percent = { $percent }%

# draft
menu_check_unknown = Non ancora noto

# draft
menu_close_tab = Chiudi scheda

# draft
menu_copied_link = l’indirizzo del collegamento

# draft
menu_copied_path = il percorso

# draft
menu_copy_link = Copia indirizzo del collegamento

# draft
menu_copy_path = Copia percorso

# draft
menu_field_copy = Copia

# draft
menu_field_cut = Taglia

# draft
menu_field_delete = Elimina

# draft
menu_field_paste = Incolla

# draft
menu_field_redo = Ripeti

# draft
menu_field_select_all = Seleziona tutto

# draft
menu_field_undo = Annulla

# draft
menu_follow_link = Segui collegamento

# draft
menu_follow_link_tab = Segui collegamento in una nuova scheda

# draft
menu_follow_link_to = Segui collegamento a { $target }

# draft
menu_group_fold = Comprimi

# draft
menu_group_fold_others = Comprimi gli altri

# draft
menu_group_only = Mostra solo questi

# draft
menu_group_select = Seleziona questi

# draft
menu_group_unfold = Espandi

# draft
menu_group_unfold_all = Espandi tutti

# draft
menu_hide_properties = Nascondi proprietà

# draft
menu_name = Menu contestuale

# draft
menu_new_tab = Nuova scheda

# draft
menu_place_down = Sposta giù

# draft
menu_place_eject = Espelli

# draft
menu_place_hide = Nascondi dalla barra laterale

# draft
menu_place_open = Apri

# draft
menu_place_open_tab = Apri in una nuova scheda

# draft
menu_place_open_window = Apri in una nuova finestra

# draft
menu_place_remove = Rimuovi dalla barra laterale

# draft
menu_place_rename = Rinomina…

# draft
menu_place_up = Sposta su

# draft
menu_preview_copy = Copia

# draft
menu_preview_find = Trova…

# draft
menu_preview_select_all = Seleziona tutto

# draft
menu_properties = Proprietà

# draft
menu_reopen_tab = Riapri scheda chiusa

# draft
menu_reset_widths = Ripristina larghezze

# draft
menu_restore = Ripristina

# draft
menu_tab_to_window = Sposta in una nuova finestra

# draft
menu_tag_add = Aggiungi l’etichetta { $tag }

# draft
menu_tag_remove = Rimuovi l’etichetta { $tag }

# draft
menu_terminal_clear = Cancella la cronologia

# draft
menu_terminal_copy = Copia

# draft
menu_terminal_paste = Incolla

# draft
menu_terminal_select_all = Seleziona tutto

# draft
model_loading = Caricamento…

# draft
model_perspective = Prospettiva

# draft
model_said = Modello 3D: { $name }

# draft
model_said_holds = { $count ->
        [one] { $count } triangolo
       *[other] { $count } triangoli
    }. Le frecce lo ruotano, Maiusc e le frecce lo spostano, i tasti dello zoom lo ingrandiscono o lo riducono, Ctrl+0 lo mostra com’era all’apertura

# draft
model_smooth = Ombreggiatura morbida

# draft
model_too_large = Troppo grande perché questa GPU lo disegni

# draft
model_unreadable = Impossibile leggere il modello

# draft
nav_menu_more = { $count ->
        [one] { $count } altro: aprilo
       *[other] { $count } altri: aprilo
    }

# draft
nav_menu_nothing_inside = Nessun contenuto

# draft
nav_menu_unreadable = Impossibile leggere { $name }: { $error }

# draft
note_popover_go = Vai alla nota

# draft
omnibox_as_you_type = Mentre digiti

# draft
omnibox_as_you_type_of = Mentre digiti: { $shown } di { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
omnibox_depth_below = Questa cartella e le sue sottocartelle

# draft
omnibox_depth_below_label = E sottocartelle

# draft
omnibox_depth_chosen = { $depth }, selezionato

# draft
omnibox_depth_here = Solo questa cartella

# draft
omnibox_depth_here_label = Questa cartella

# draft
omnibox_enter_searches = Invio cerca

# draft
omnibox_footer_nothing = Un percorso (/ o ~), una posizione o parole da filtrare; > per un comando.

# draft
omnibox_footer_nothing_keys = Un percorso (/ o ~), una posizione o parole da filtrare; { $keys } cerca nelle cartelle sottostanti; > per un comando.

# draft
omnibox_footer_scope = Invio cerca lì.

# draft
omnibox_footer_scoped_below = Le parole cercano lì e nelle cartelle sottostanti; Backspace toglie l’ambito, @ elenca gli altri; > per un comando.

# draft
omnibox_footer_scoped_depths = Le parole filtrano ciò che è mostrato; Backspace toglie l’ambito, @ elenca gli altri; > per un comando.

# draft
omnibox_footer_scoped_here = Le parole filtrano questa cartella; Backspace toglie l’ambito, @ elenca gli altri; > per un comando.

# draft
omnibox_footer_scopes = Invio cerca lì; Esc mantiene l’ambito.

# draft
omnibox_footer_waits = { $waits } { $hints }

# draft
omnibox_found = { $count ->
        [one] { $count } trovato
       *[other] { $count } trovati
    }

# draft
omnibox_go_to = Vai a { $text }

# draft
omnibox_help_command = Un comando, per nome, nella tavolozza

# draft
omnibox_help_path = Un percorso; Tab completa i nomi

# draft
omnibox_help_place = Una posizione, tramite il suo indirizzo

# draft
omnibox_help_scope = Dove cercano le parole: la cartella superiore, la cartella personale, un’etichetta…

# draft
omnibox_help_words = Cerca dove indica l’ambito; filtrano subito la cartella

# draft
omnibox_help_words_label = parole

# draft
omnibox_hint_completes = { $keys } completa

# draft
omnibox_hint_escape = Esc torna indietro

# draft
omnibox_hint_files = Invio va ai file

# draft
omnibox_hint_home = { $keys } cerca nella cartella personale

# draft
omnibox_hint_opens = { $keys } apre un file

# draft
omnibox_hint_searches = Invio cerca

# draft
omnibox_hint_searches_folder = { $keys } su una cartella cerca al suo interno

# draft
omnibox_hint_writes = Invio lo scrive

# draft
omnibox_hint_writes_or = Invio o { $keys } lo scrive

# draft
omnibox_hints = { $hints }.

# draft
omnibox_keys_completes = Invio · { $keys }

# draft
omnibox_keys_enter = Invio

# draft
omnibox_keys_forgets = Invio · { $keys } lo dimentica

# draft
omnibox_keys_opens = Invio · { $keys } apre

# draft
omnibox_keys_searches = Invio · { $keys } cerca al suo interno

# draft
omnibox_keys_waits = Invio attende

# draft
omnibox_keys_writes = Invio · { $keys } scrive

# draft
omnibox_no_folder = { $path } parte dalla cartella mostrata, ma nessuna cartella è mostrata

# draft
omnibox_no_home = La cartella personale non è nota

# draft
omnibox_not_there = { $name } non esiste

# draft
omnibox_placeholder_filter = Filtra { $scope } o digita un percorso

# draft
omnibox_placeholder_filter_any = Un percorso, una posizione o parole da filtrare

# draft
omnibox_placeholder_search = Cerca { $scope } e sottocartelle o digita un percorso

# draft
omnibox_placeholder_search_any = Un percorso, una posizione o parole da cercare

# draft
omnibox_reading = Lettura di { $folder }…

# draft
omnibox_row_named = { $title }, { $detail }

# draft
omnibox_scope_above = La cartella superiore

# draft
omnibox_scope_disk = Ogni cartella, tramite l’indice del sistema dove presente

# draft
omnibox_scope_shown = La cartella mostrata

# draft
omnibox_suggestions = Suggerimenti

# draft
omnibox_token_filtering = Filtro di { $scope }

# draft
omnibox_token_searching = Ricerca in { $scope } e sottocartelle

# draft
omnibox_waits = Solo una ricerca può dire { $what }.

# draft
omnibox_waits_keys = Solo una ricerca può dire { $what }: { $keys }.

# draft
omnibox_whole_disk = Intero disco

# draft
outline_close = Chiudi indice

# draft
outline_empty = Nessun indice

# draft
outline_pin = Mantieni indice aperto

# draft
palette_about = Informazioni su Skwir

# draft
palette_asks = { $command } · { $argument }

# draft
palette_columns_reset = Reimposta le larghezze delle colonne

# draft
palette_command_palette = Tavolozza dei comandi

# draft
palette_commands = Comandi

# draft
palette_contents_pin = Anteprima: mantieni indice aperto

# draft
palette_filter = Filtra…

# draft
palette_find = Trova un nome…

# draft
palette_find_backward = Trova un nome prima del cursore…

# draft
palette_find_next = Trova il nome successivo

# draft
palette_find_previous = Trova il nome precedente

# draft
palette_focus_address = Attiva barra degli indirizzi

# draft
palette_focus_next_part = Attiva la parte successiva della finestra

# draft
palette_focus_other_pane = Attiva l’altro riquadro

# draft
palette_focus_pane = Attiva elenco dei file

# draft
palette_focus_player = Attiva il lettore

# draft
palette_focus_preview = Attiva l’anteprima

# draft
palette_focus_sidebar = Attiva barra laterale

# draft
palette_focus_timeline = Attiva la linea temporale

# draft
palette_full_width = Attiva/disattiva lettura a tutta larghezza

# draft
palette_grid_fill = Attiva/disattiva miniature riempite

# draft
palette_grid_pack_folders = Attiva o disattiva i gruppi di cartelle affiancati

# draft
palette_history_menu = Indietro: cronologia…

# draft
palette_history_menu_forward = Avanti: cronologia…

# draft
palette_in_submenu = { $submenu } › { $item }

# draft
palette_inspect_auto = Anteprima: presentazione predefinita

# draft
palette_inspect_hex = Anteprima: esadecimale

# draft
palette_inspect_links = Anteprima: segui un collegamento…

# draft
palette_inspect_source = Anteprima: sorgente / visualizzato

# draft
palette_inspect_turn = Anteprima: 3D / immagine

# draft
palette_inspect_whole = Anteprima: anteprima completa

# draft
palette_jump = Vai a…

# draft
palette_label = Comando

# draft
palette_layout_member_auto = File in un archivio: posiziona automaticamente

# draft
palette_layout_member_bottom = File in un archivio: in basso

# draft
palette_layout_member_right = File in un archivio: a destra

# draft
palette_layout_panes_auto = Riquadri: disponi automaticamente

# draft
palette_layout_panes_column = Riquadri: uno sopra l’altro

# draft
palette_layout_panes_row = Riquadri: affiancati

# draft
palette_layout_preview_auto = Anteprima: posiziona automaticamente

# draft
palette_layout_preview_bottom = Anteprima: in basso

# draft
palette_layout_preview_right = Anteprima: a destra

# draft
palette_map_open = Mappa: apri in Mappe

# draft
palette_map_view_fit = Mappa: adatta ai suoi file

# draft
palette_map_view_search_area = Mappa: cerca le immagini e i video di quest’area

# draft
palette_map_view_spread = Mappa: distribuisci i file in un unico punto o raggruppali

# draft
palette_media_autoplay = Lettore: riproduci alla selezione

# draft
palette_media_continue_next = Lettore: riproduci la traccia successiva al termine di una

# draft
palette_media_continue_off = Lettore: interrompi al termine di una traccia

# draft
palette_media_continue_shuffle = Lettore: riproduzione casuale

# draft
palette_media_keep_playing = Lettore: continua a riprodurre durante la navigazione

# draft
palette_media_next = Lettore: traccia successiva

# draft
palette_media_pin = Lettore: fissa o rilascia questa traccia

# draft
palette_media_play = Lettore: riproduci la selezione

# draft
palette_media_previous = Lettore: traccia precedente

# draft
palette_mkdir_prompt = Nuova cartella…

# draft
palette_model_perspective = Modello: prospettiva

# draft
palette_model_smooth = Modello: ombreggiatura morbida

# draft
palette_name = Tavolozza dei comandi

# draft
palette_new_file_prompt = Nuovo file…

# draft
palette_none = Nessun comando corrispondente

# draft
palette_peek = Sbircia

# draft
palette_placeholder = Digita un comando

# draft
palette_player_play_pause = Lettore: riproduci o metti in pausa

# draft
palette_player_stop = Lettore: interrompi e rilascia

# draft
palette_preview_close = Anteprima: chiudi

# draft
palette_preview_contents = Anteprima: indice

# draft
palette_preview_copy = Anteprima: copia

# draft
palette_preview_copy_path = Anteprima: copia percorso

# draft
palette_preview_find = Anteprima: trova testo

# draft
palette_preview_fullscreen = Anteprima: schermo intero

# draft
palette_preview_goto = Anteprima: vai a pagina o capitolo…

# draft
palette_preview_match_next = Anteprima: risultato successivo della ricerca

# draft
palette_preview_match_previous = Anteprima: risultato precedente della ricerca

# draft
palette_preview_open_external = Anteprima: apri con un’altra applicazione

# draft
palette_preview_page_next = Anteprima: pagina successiva

# draft
palette_preview_page_previous = Anteprima: pagina precedente

# draft
palette_preview_seek_back = Anteprima: indietro di cinque secondi

# draft
palette_preview_seek_forward = Anteprima: avanti di cinque secondi

# draft
palette_preview_select_all = Anteprima: seleziona tutto

# draft
palette_preview_zoom_actual = Anteprima: dimensione reale (100%)

# draft
palette_preview_zoom_in = Anteprima: ingrandisci

# draft
palette_preview_zoom_out = Anteprima: riduci

# draft
palette_preview_zoom_reset = Anteprima: adatta

# draft
palette_preview_zoom_width = Anteprima: adatta alla larghezza

# draft
palette_properties = Attiva/disattiva proprietà

# draft
palette_quick_filters = Attiva/disattiva filtri rapidi

# draft
palette_quit = Esci

# draft
palette_reader_continuous = Documento: attiva/disattiva scorrimento continuo

# draft
palette_reader_drag = Documento: attiva/disattiva trascinamento per spostare la pagina

# draft
palette_rename_bulk_prompt = Rinomina più elementi…

# draft
palette_rename_prompt = Rinomina…

# draft
palette_restart = Riavvia Skwir

# draft
palette_search = Cerca…

# draft
palette_setting = Impostazioni: { $page } › { $setting }

# draft
palette_setting_in_section = Impostazioni: { $page } › { $section } › { $setting }

# draft
palette_settings = Impostazioni…

# draft
palette_settings_keyboard = Impostazioni: Scorciatoie da tastiera

# draft
palette_settings_plugins = Impostazioni: Plugin

# draft
palette_sidebar_section_reset = Barra laterale: mostra ogni gruppo al suo posto

# draft
palette_slideshow = Anteprima: presentazione

# draft
palette_split = Dividi riquadro

# draft
palette_split_other = Dividi riquadro nell’altro senso

# draft
palette_tags_prompt = Etichette…

# draft
palette_terminal = Attiva/disattiva terminale

# draft
palette_terminal_clear = Terminale: cancella la cronologia

# draft
palette_terminal_copy = Terminale: copia

# draft
palette_terminal_links = Terminale: segui un collegamento…

# draft
palette_terminal_paste = Terminale: incolla

# draft
palette_terminal_paths = Terminale: digita i percorsi della selezione

# draft
palette_terminal_select_all = Terminale: seleziona tutto

# draft
palette_text_continuous = Anteprima: attiva/disattiva scorrimento continuo del testo

# draft
palette_text_size_files_in = Testo dei file: più grande

# draft
palette_text_size_files_out = Testo dei file: più piccolo

# draft
palette_text_size_files_reset = Testo dei file: 100%

# draft
palette_timeline = Linea del tempo

# draft
palette_toggle_folders = Mostra o nascondi l’albero delle cartelle

# draft
palette_toggle_preview = Attiva/disattiva anteprima

# draft
palette_toggle_sidebar = Attiva/disattiva barra laterale

# draft
palette_up_button = Attiva/disattiva il pulsante Su

# draft
palette_usage_mode_age = Occupazione: colore per età

# draft
palette_usage_mode_files = Occupazione: blocchi per file

# draft
palette_usage_mode_size = Occupazione: blocchi per dimensione

# draft
palette_usage_mode_types = Occupazione: colore per genere

# draft
palette_view_buttons_shown = Attiva/disattiva pulsanti di vista

# draft
palette_wrap_lines = Anteprima: a capo automatico

# draft
palette_zoom_in = Ingrandisci

# draft
palette_zoom_out = Riduci

# draft
palette_zoom_reset = Reimposta zoom

# draft
palettes_black = Nero

# draft
palettes_paper = Carta

# draft
palettes_skwir = Skwir

# draft
palettes_slate = Ardesia

# draft
pane_cursor_cannot_go = ui.cursor non può andare a { $to }

# draft
pane_no_match = Nessuna corrispondenza

# draft
pane_typed_no_match = { $sought }: nessuna corrispondenza

# draft
placeholder_companions = Qui solo file accessori

# draft
placeholder_companions_detail = Conservano le annotazioni di altri file: la cartella .ts di TagSpaces, i file ._ di un Mac, i file collaterali XMP. Mostrarli attiva Mostra file accessori in Impostazioni (Etichette e note), per ogni cartella.

# draft
placeholder_denied = Non hai il permesso di aprire questa cartella

# draft
placeholder_drop = Trascina qui i file.

# draft
placeholder_drop_or_make = Trascina qui i file oppure premi { $keys } per una nuova cartella.

# draft
placeholder_empty = Questa cartella è vuota

# draft
placeholder_failed = Impossibile aprire questa posizione

# draft
placeholder_filter_empty = Qui nulla è { $filter }. Premi Invio nella barra degli indirizzi per cercare anche nelle cartelle al suo interno.

# draft
placeholder_filtered = Nascosti dai filtri

# draft
placeholder_go_home = Vai alla Cartella personale

# draft
placeholder_gone = Questa cartella non esiste più

# draft
placeholder_hidden = Qui solo file nascosti

# draft
placeholder_hidden_show = Mostra i file nascosti per vederli.

# draft
placeholder_hidden_show_keys = Mostra i file nascosti per vederli ({ $keys }).

# draft
placeholder_left = Questa cartella non è più disponibile

# draft
placeholder_lens_empty = Qui nulla è { $filter }. I filtri restano quando passi ad altre cartelle e ricerche, finché non li togli nella barra degli indirizzi.

# draft
placeholder_looking = Ricerca nelle cartelle qui…

# draft
placeholder_looking_detail = Le cartelle che portano a { $filter } compaiono man mano che vengono trovate.

# draft
placeholder_name_empty = Qui nessun nome contiene { $filter }. Premi Invio nella barra degli indirizzi per cercare anche nelle cartelle al suo interno.

# draft
placeholder_nothing = Qui non c’è nulla

# draft
placeholder_program_filtered = Nessun file per { $filter } qui

# draft
placeholder_program_filtered_all_detail = Il programma richiede { $filter }. Scegli { $all } nella barra per vedere tutti i file.

# draft
placeholder_program_filtered_detail = Il programma richiede { $filter }. Scegli Tutti i file nella barra per vedere tutti i file.

# draft
placeholder_reading = Lettura dei dettagli dei file…

# draft
placeholder_reading_detail = I file che { $filter } mantiene compaiono man mano che vengono letti.

# draft
placeholder_reading_files = Lettura dei dettagli di { $count ->
        [one] un file
       *[other] { $count } file
    }…

# draft
placeholder_reopen_detail = Questa cartella si trova lì, e tornerà a essere mostrata qui appena sarà di nuovo disponibile.

# draft
placeholder_retry = Riprova

# draft
placeholder_show_all_files = Mostra tutti i file

# draft
placeholder_show_companions = Mostra file nascosti e accessori

# draft
placeholder_show_everything = Mostra tutto

# draft
placeholder_show_hidden = Mostra file nascosti

# draft
placeholder_up = Vai alla cartella superiore

# draft
planning_cancel = Annulla

# draft
planning_working_out = { $command }: calcolo delle modifiche…

# draft
player_cannot_play = Questa traccia non può essere riprodotta qui

# draft
player_continue_next = Riproduci successivo

# draft
player_continue_shuffle = Casuale

# draft
player_continue_stop = Interrompi

# draft
player_no_file = { $path } non è un file riproducibile

# draft
player_nothing_selected = Nessuna selezione da riprodurre

# draft
player_playlists_empty = Queste scalette non elencano tracce riproducibili qui

# draft
player_stop = Interrompi e rilascia

# draft
player_title_artist = { $title } · { $artist }

# draft
preview_back_five = Indietro di cinque secondi

# draft
preview_broken_link = Nulla alla destinazione del collegamento

# draft
preview_close = Chiudi anteprima

# draft
preview_close_find = Chiudi ricerca

# draft
preview_close_member = Chiudi

# draft
preview_contents = Indice

# draft
preview_continuous = Scorrimento continuo

# draft
preview_converted_gone = Il file convertito non esiste più

# draft
preview_copied_path = Percorso copiato

# draft
preview_copy_path = Copia percorso

# draft
preview_count_by = Conta per

# draft
preview_drag_moves = Trascina per spostare la pagina

# draft
preview_each_picture_for = Ogni immagine per

# draft
preview_facts = { $type_name } · { $size } · { $date }

# draft
preview_facts_size_date = { $size } · { $date }

# draft
preview_facts_type_date = { $type_name } · { $date }

# draft
preview_facts_type_size = { $type_name } · { $size }

# draft
preview_find = Trova

# draft
preview_fit = Adatta

# draft
preview_fit_width = Adatta alla larghezza

# draft
preview_forward_five = Avanti di cinque secondi

# draft
preview_fullscreen = Schermo intero

# draft
preview_go_to_page = Vai alla pagina

# draft
preview_hex = Visualizza come esadecimale

# draft
preview_hide_header = Nascondi intestazione

# draft
preview_invalid_image = Immagine di anteprima non valida

# draft
preview_invalid_picture = immagine non valida

# draft
preview_large_file = File grande

# draft
preview_larger_text = Testo più grande

# draft
preview_loading = Caricamento…

# draft
preview_loading_content = Caricamento…

# draft
preview_member_missing = Il membro estratto non è presente

# draft
preview_member_outside = Un membro è stato scritto fuori dalla sua directory

# draft
preview_more = Altro

# draft
preview_next_match = Risultato successivo

# draft
preview_next_picture = Immagine successiva

# draft
preview_none = Nessuna anteprima

# draft
preview_nothing_shown = Nulla da mostrare

# draft
preview_nothing_shows = Nulla mostra questo file

# draft
preview_nothing_to_peek = niente da sbirciare

# draft
preview_number = { $number }

# draft
preview_of_total = / { $total }

# draft
preview_open_external = Apri con un’altra applicazione

# draft
preview_page_field = Pagina

# draft
preview_panel = Anteprima

# draft
preview_panel_said = { $name }, { $facts }

# draft
preview_peek_fullscreen_keys = Spazio o Esc per chiudere · frecce per spostarsi · F schermo intero

# draft
preview_peek_keys = Spazio o Esc per chiudere · frecce per spostarsi

# draft
preview_peek_player_keys = Spazio riproduci/pausa · frecce per spostarsi · M silenzia · F schermo intero · Esc esci

# draft
preview_peek_player_seek_keys = Spazio riproduci/pausa · Sinistra e Destra per avanzare o tornare indietro · Su e Giù per cambiare file · M silenzia · F schermo intero · Esc esci

# draft
preview_peek_player_walk_keys = Spazio riproduci/pausa · frecce per cambiare file · M silenzia · F schermo intero · Esc esci

# draft
preview_peek_said = { $facts }. { $hint }

# draft
preview_picture_reader_failed = il lettore dell’immagine ha avuto un errore

# draft
preview_pixels_said = { $width } × { $height } pixel

# draft
preview_player_said = Lettore: { $name }

# draft
preview_previous_match = Risultato precedente

# draft
preview_previous_picture = Immagine precedente

# draft
preview_printed_pages = Pagine stampate

# draft
preview_properties = Proprietà

# draft
preview_results = { $count ->
        [one] { $count } risultato
       *[other] { $count } risultati
    }

# draft
preview_shown_as_written = Mostrato come scritto: { $error }

# draft
preview_slideshow = Presentazione

# draft
preview_slideshow_pace = { $seconds } s

# draft
preview_slideshow_pause = Metti in pausa la presentazione

# draft
preview_slideshow_play = Avvia la presentazione

# draft
preview_smaller_text = Testo più piccolo

# draft
preview_source = Sorgente

# draft
preview_source_tip = Il testo del file, come scritto

# draft
preview_stand_in_every = { $name } troverebbe ogni file: indica una parte del nome

# draft
preview_stand_in_gone = Il file che rappresenta la cartella non esiste più

# draft
preview_stand_in_path = { $name } è un percorso: indica il nome di un file

# draft
preview_stand_in_twice = { $name } è elencato due volte

# draft
preview_stand_ins = File mostrati per le cartelle…

# draft
preview_too_many_pixels = Troppo grande per l’anteprima ({ $width } × { $height } pixel, più di { $megapixels ->
        [one] { $megapixels } megapixel
       *[other] { $megapixels } megapixel
    })

# draft
preview_turn = 3D

# draft
preview_turn_tip = Il modello ruotato in 3D o la sua immagine

# draft
preview_unavailable = Anteprima non disponibile

# draft
preview_video_at = { $seconds } s

# draft
preview_video_at_of = { $seconds } s / { $total } s

# draft
preview_video_still = Fotogramma del video · { $width } × { $height }

# draft
preview_viewer_reveal = Mostra in Skwir

# draft
preview_volume_device = Dispositivo

# draft
preview_volume_filesystem = File system

# draft
preview_volume_free = Libero

# draft
preview_volume_free_gist = { $free } liberi

# draft
preview_volume_free_of = { $free } di { $total }

# draft
preview_volume_mounted_at = Montato in

# draft
preview_volume_name = Volume

# draft
preview_volume_read_only = Sola lettura

# draft
preview_volume_read_only_value = Nulla al suo interno può cambiare

# draft
preview_whole = Anteprima completa

# draft
preview_whole_tip = Tutto questo file, oltre la dimensione a cui si limita un’anteprima

# draft
preview_zoom = Zoom e adattamento

# draft
preview_zoom_fit = Adatta

# draft
preview_zoom_in = Ingrandisci

# draft
preview_zoom_out = Riduci

# draft
preview_zoom_percent = { $percent }%

# draft
preview_zoom_width = Larghezza

# draft
profile_distance_kilometres = { $kilometres } km

# draft
profile_distance_metres = { $metres } m

# draft
profile_length_planned = Pianificato: { $length }

# draft
profile_metres = { $metres } m

# draft
profile_readout = { $along } · { $altitude }

# draft
profile_readout_ground = { $along } · { $altitude } dal suolo

# draft
profile_readout_takeoff = { $along } · { $altitude } dal decollo

# draft
prompt_ask_needs = ui.ask richiede un comando e un campo

# draft
prompt_cancel = Annulla

# draft
prompt_confirm_keys = Invio per confermare, Esc per annullare

# draft
prompt_delete = Elimina

# draft
prompt_describe_acts = il describe di ui.ask viene eseguito mentre il testo viene digitato, prima che sia data risposta: { $command } fa più che rispondere

# draft
prompt_describe_no_command = il describe di ui.ask non indica alcun comando

# draft
prompt_describe_unknown = il describe di ui.ask indica un comando sconosciuto: { $command }

# draft
prompt_find = Trova

# draft
prompt_find_placeholder = Parte di un nome (maiuscole: distinzione esatta)

# draft
prompt_finish_in_background = Termina in background

# draft
prompt_go = Vai

# draft
prompt_keep_window = Mantieni la finestra

# draft
prompt_offset_placeholder = Offset (decimale o esadecimale 0x)

# draft
prompt_ok = OK

# draft
prompt_password_placeholder = Password

# draft
prompt_quit_keys = Invio per terminare in background

# draft
prompt_remember = Ricorda nel portachiavi

# draft
prompt_replace = Sostituisci

# draft
prompt_stop_and_quit = Interrompi ed esci

# draft
prompt_working_out = Valutazione dell’effetto in corso…

# draft
properties_access = Permessi

# draft
properties_access_change = Cambia

# draft
properties_access_of = Permessi di { $what }

# draft
properties_access_placeholder = Come li accetta chmod: 644, u+x, go-w, a=rX

# draft
properties_accessed = Ultimo accesso

# draft
properties_accessed_folder_tip = Quando è stata elencata l’ultima volta, per quanto il sistema lo registri: la maggior parte lo registra di rado o mai, per risparmiare l’unità.

# draft
properties_accessed_tip = Quando è stato letto l’ultima volta, per quanto il sistema lo registri: la maggior parte lo registra di rado o mai, per risparmiare l’unità.

# draft
properties_add = Aggiungi…

# draft
properties_agree = Allineale

# draft
properties_album = Album

# draft
properties_allow_running = Consenti esecuzione

# draft
properties_also_inside = Anche tutto il contenuto

# draft
properties_append_only = Solo aggiunta

# draft
properties_append_only_value = Può solo crescere

# draft
properties_artist = Artista

# draft
properties_at_least = Almeno { $size }

# draft
properties_at_least_stopped = Almeno { $size }, interrotto

# draft
properties_audio_tracks = Tracce audio

# draft
properties_beside = Accanto a

# draft
properties_beside_it = Accanto

# draft
properties_by_the_drive = Dall’unità

# draft
properties_can_run = Può eseguire

# draft
properties_change = Cambia…

# draft
properties_changed = Cambiato

# draft
properties_changed_tip = Quando è cambiato per l’ultima volta qualcosa che lo riguarda: il contenuto o ciò che lo descrive (nome, permessi, proprietario, etichette).

# draft
properties_changes = Può cambiare

# draft
properties_comment = Commento

# draft
properties_comment_placeholder = Un commento su questo elemento (vuoto lo rimuove)

# draft
properties_comment_save = Salva

# draft
properties_companion_of = { $name }

# draft
properties_companion_of_gone = { $name }, che non esiste più

# draft
properties_compressed = Compresso

# draft
properties_contains = Contiene

# draft
properties_contains_nothing = Niente

# draft
properties_copied = Copiato: { $what }

# draft
properties_copy_link = Copia

# draft
properties_count = Conta

# draft
properties_count_again = Conta di nuovo

# draft
properties_count_stop = Interrompi

# draft
properties_created = Creato

# draft
properties_created_tip = Quando è stato creato su questa unità: per una copia è il momento della copia, che può essere successivo a Modificato.

# draft
properties_deleted = Eliminato

# draft
properties_deleted_from = Eliminato da

# draft
properties_deleted_tip = Quando è stato messo nel cestino, come lo ha registrato il cestino.

# draft
properties_detail_gist = { $label }: { $value }

# draft
properties_differs_in = Diverso in

# draft
properties_dimensions = Dimensioni

# draft
properties_dimensions_value = { $width } × { $height } px

# draft
properties_downloaded_from = Scaricato da

# draft
properties_downloaded_from_what = scaricato da

# draft
properties_drive_read_only = L’unità è di sola lettura

# draft
properties_drives_inside = { $count ->
        [one] { $count } unità montata all’interno
       *[other] { $count } unità montate all’interno
    }

# draft
properties_drives_read_only = Un’unità su cui si trovano è di sola lettura

# draft
properties_duration = Durata

# draft
properties_edit = Modifica…

# draft
properties_encrypted = Cifrato

# draft
properties_exact_size = { $size } ({ $bytes ->
       *[other] { $bytes } byte
    })

# draft
properties_files_and_folders = { $files ->
        [one] { $files } file
       *[other] { $files } file
    }, { $folders ->
        [one] { $folders } cartella
       *[other] { $folders } cartelle
    }

# draft
properties_folder = Cartella

# draft
properties_folders_and_files = { $folders ->
        [one] { $folders } cartella
       *[other] { $folders } cartelle
    }, { $files ->
        [one] { $files } file
       *[other] { $files } file
    }

# draft
properties_found_on = Trovato su

# draft
properties_found_on_what = trovato su

# draft
properties_from_plugin = da { $plugin }

# draft
properties_give_to_group = Assegna { $what } al gruppo

# draft
properties_group = Gruppo

# draft
properties_group_can = Il gruppo può

# draft
properties_group_may = Cosa può fare il gruppo con { $what }

# draft
properties_hard_links = Collegamenti fisici

# draft
properties_immutable = Immutabile

# draft
properties_immutable_value = Nessuno può modificarlo, rinominarlo o eliminarlo

# draft
properties_in_all = In totale

# draft
properties_kept_in = Conservato in

# draft
properties_lead_comment = Commento: { $gist }

# draft
properties_lead_deleted_from = Eliminato da { $gist }

# draft
properties_lead_downloaded_from = Scaricato da { $gist }

# draft
properties_lead_field = { $field }: { $gist }

# draft
properties_lead_found_on = Trovato su { $gist }

# draft
properties_lead_lasts = Dura { $gist }

# draft
properties_lead_modified = Modificato { $gist }

# draft
properties_lead_on = Su { $gist }

# draft
properties_lead_owned_by = Di proprietà di { $gist }

# draft
properties_level_create = Crea ed elimina elementi

# draft
properties_level_list = Solo elenco degli elementi

# draft
properties_level_none = Nessuno

# draft
properties_level_open = Apri elementi

# draft
properties_level_read = Lettura

# draft
properties_level_read_write = Lettura e scrittura

# draft
properties_level_write_only = Solo scrittura

# draft
properties_links_to = Collegato a

# draft
properties_mixed = Vari

# draft
properties_modified = Modificato

# draft
properties_modified_folder_tip = Quando un nome al suo interno è stato aggiunto, rimosso o rinominato per l’ultima volta; non quando è cambiato un file al suo interno.

# draft
properties_modified_tip = Quando il suo contenuto è cambiato per l’ultima volta. Una copia, o un file estratto, può mantenere la data dell’originale.

# draft
properties_name = Nome

# draft
properties_named_id = { $name } ({ $id })

# draft
properties_no = No

# draft
properties_not_counted = Non conteggiati

# draft
properties_now = Attuale

# draft
properties_of_which = Di cui

# draft
properties_on_disk = Su disco

# draft
properties_open_link = Apri

# draft
properties_others_can = Gli altri possono

# draft
properties_others_may = Cosa possono fare gli altri con { $what }

# draft
properties_owner = Proprietario

# draft
properties_owner_can = Il proprietario può

# draft
properties_owner_changes = Solo il proprietario può cambiare chi può usarlo

# draft
properties_owner_changes_them = Solo il proprietario può cambiare chi può usarli

# draft
properties_owner_may = Cosa può fare il proprietario con { $what }

# draft
properties_pages = Pagine

# draft
properties_pages_gist = { $count ->
        [one] { $count } pagina
       *[other] { $count } pagine
    }

# draft
properties_path = Percorso

# draft
properties_path_not_text = Il percorso non è testo che gli appunti possano contenere

# draft
properties_rating = Valutazione

# draft
properties_read_only = Sola lettura

# draft
properties_read_only_value = Non può essere modificato

# draft
properties_restore_to_change = Ripristinalo per cambiare chi può usarlo

# draft
properties_runs_everyone = Tutti

# draft
properties_runs_group = Il suo gruppo

# draft
properties_runs_group_others = Il suo gruppo e gli altri

# draft
properties_runs_no_one = Nessuno

# draft
properties_runs_others = Gli altri

# draft
properties_runs_owner = Il suo proprietario

# draft
properties_runs_owner_group = Il suo proprietario e il gruppo

# draft
properties_runs_owner_others = Il suo proprietario e gli altri

# draft
properties_selected = Selezionati

# draft
properties_set_by_you = impostato da te

# draft
properties_setgid = Viene eseguito come il suo gruppo

# draft
properties_setgid_folder = I nuovi elementi assumono il gruppo della cartella

# draft
properties_setuid = Viene eseguito come il suo proprietario, chiunque lo avvii

# draft
properties_setuid_folder = Set-user-ID

# draft
properties_show_folder = Mostra

# draft
properties_size = Dimensione

# draft
properties_so_far = { $size } finora…

# draft
properties_special = Speciale

# draft
properties_sticky = Solo il proprietario di un elemento può rinominarlo o eliminarlo

# draft
properties_stop_running = Impedisci esecuzione

# draft
properties_subtitles = Sottotitoli

# draft
properties_suggested_by = suggerimento di { $model } · { $confidence }%

# draft
properties_tags = Etichette

# draft
properties_target_items = { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
properties_target_named = { $name }

# draft
properties_total_size = Dimensione totale

# draft
properties_track_title = Titolo

# draft
properties_type = Tipo

# draft
properties_unknown = Sconosciuto

# draft
properties_unlisted = { $count ->
        [one] Non è stato possibile elencare { $count } cartella
       *[other] Non è stato possibile elencare { $count } cartelle
    }

# draft
properties_unread = { $count ->
        [one] Non è stato possibile leggere { $count } elemento
       *[other] Non è stato possibile leggere { $count } elementi
    }

# draft
properties_unreadable = Illeggibili

# draft
properties_value_list = { $items }

# draft
properties_yes = Sì

# draft
quick_filters_alike = { $count ->
       *[other] tutti i { $count } file sono uguali
    }

# draft
quick_filters_alike_kind = { $count ->
       *[other] tutti i { $count } file sono { $kind }
    }

# draft
quick_filters_alike_kind_year = { $count ->
       *[other] tutti i { $count } file sono { $kind } del { $year }
    }

# draft
quick_filters_alike_one = un file

# draft
quick_filters_alike_one_kind = un file ({ $kind })

# draft
quick_filters_alike_one_kind_year = un file ({ $kind }, { $year })

# draft
quick_filters_alike_one_year = un file ({ $year })

# draft
quick_filters_alike_year = { $count ->
       *[other] tutti i { $count } file sono del { $year }
    }

# draft
quick_filters_all_archive = archivi

# draft
quick_filters_all_audio = musica e audio

# draft
quick_filters_all_document = documenti

# draft
quick_filters_all_folder = cartelle

# draft
quick_filters_all_font = font

# draft
quick_filters_all_hidden = Tutti i file qui sono nascosti dai filtri

# draft
quick_filters_all_image = immagini

# draft
quick_filters_all_presentation = presentazioni

# draft
quick_filters_all_program = programmi

# draft
quick_filters_all_spreadsheet = fogli di calcolo

# draft
quick_filters_all_text = testo e codice

# draft
quick_filters_all_video = video

# draft
quick_filters_counting = Conteggio dei file…

# draft
quick_filters_in_tag = In { $tag }

# draft
quick_filters_kind = Genere

# draft
quick_filters_modified = Modificato

# draft
quick_filters_modified_in = Modificato nel { $year }

# draft
quick_filters_no_files = Nessun file qui

# draft
quick_filters_nothing = Niente da filtrare

# draft
quick_filters_nothing_alike = Niente da filtrare: { $alike }

# draft
quick_filters_one_archive = archivio

# draft
quick_filters_one_audio = audio

# draft
quick_filters_one_document = documento

# draft
quick_filters_one_folder = cartella

# draft
quick_filters_one_font = font

# draft
quick_filters_one_image = immagine

# draft
quick_filters_one_presentation = presentazione

# draft
quick_filters_one_program = programma

# draft
quick_filters_one_spreadsheet = foglio di calcolo

# draft
quick_filters_one_text = testo

# draft
quick_filters_one_video = video

# draft
quick_filters_only_folders = Nessun file qui, solo cartelle

# draft
quick_filters_reading = Lettura dei dettagli di { $count ->
        [one] { $count } file
       *[other] { $count } file
    }…

# draft
quick_filters_tag_tip = { $tag } · Alt+clic: nessuno etichettato così

# draft
quick_filters_with = Con

# draft
reader_find_field = Trova nel documento…

# draft
reader_invalid_bitmap = bitmap del documento non valida

# draft
reader_match_of = { $at } / { $count }

# draft
reader_match_of_most = { $at } / { $count }+

# draft
reader_next_page = Pagina successiva

# draft
reader_no_match = Nessuna corrispondenza

# draft
reader_page_printed_refused = Inserisci un numero di pagina stampato nel documento, da { $first } a { $last }

# draft
reader_page_refused = Inserisci un numero di pagina da 1 a { $last }

# draft
reader_page_waits = Pagina { $number }…

# draft
reader_previous_page = Pagina precedente

# draft
reader_said_page = Pagina { $page } di { $pages }

# draft
reader_searching = Ricerca in corso…

# draft
reader_unit_pages = Pagine

# draft
records_add_accept = Aggiungi

# draft
records_choice_rows_one = ({ $first }, …)

# draft
records_choice_rows = ({ $first }, { $second }, …)

# draft
records_count = { $count }

# draft
records_edit = Modifica

# draft
records_edit_title = Modifica { $record }

# draft
records_file_not_text = { $file } non è stato aggiunto: le impostazioni non possono conservarne il nome, che non è testo

# draft
records_filter = Filtro

# draft
records_filter_label = Filtra l’elenco

# draft
records_found_of = { $found } di { $count }

# draft
records_group_count = { $count }

# draft
records_keyring_failed = Il portachiavi non l’ha conservato: { $error }

# draft
records_keyring_kept = Il portachiavi ha conservato un segreto del record rimosso: { $error }

# draft
records_keyring_label = skwir: { $record } ({ $setting })

# draft
records_keyring_not_forgotten = Il portachiavi non ha dimenticato il segreto: { $error }

# draft
records_keyring_not_given_back = Il portachiavi ha conservato un segreto di un record non salvato: { $error }

# draft
records_none_found = Nessuno trovato

# draft
records_not_saved_closed = { $record } non è stato salvato in { $setting }: { $error }

# draft
records_none_match = Nessuna corrispondenza per { $filter }

# draft
records_none_yet = Ancora nessuno

# draft
records_remove = Rimuovi

# draft
records_remove_confirm = Fai di nuovo clic per rimuovere

# draft
records_save = Salva

# draft
records_show_all = Mostra tutti i { $count }

# draft
records_show_fewer = Mostra meno

# draft
reference_item = { $written }, { $says }

# draft
reference_item_gives = { $written }, { $says }, { $gives }

# draft
reference_tip = Cosa accetta

# draft
reference_tip_keys = Cosa accetta · { $keys }

# draft
renamebulk_cancel = Annulla

# draft
renamebulk_case = Maiuscole e minuscole

# draft
renamebulk_case_lower = minuscolo

# draft
renamebulk_case_sentence = Solo la prima parola con la maiuscola

# draft
renamebulk_case_title = Ogni Parola Con La Maiuscola

# draft
renamebulk_case_unchanged = Invariato

# draft
renamebulk_case_upper = MAIUSCOLO

# draft
renamebulk_dialog = Rinomina in blocco

# draft
renamebulk_keys = Tab cambia campo · Invio rinomina (annullabile) · Esc annulla

# draft
renamebulk_keys_case = Tab cambia campo · { $case } cambia maiuscole e minuscole · Invio rinomina (annullabile) · Esc annulla

# draft
renamebulk_keys_case_reference = Tab cambia campo · { $case } cambia maiuscole e minuscole · { $reference } mostra cosa accetta un campo · Invio rinomina (annullabile) · Esc annulla

# draft
renamebulk_keys_reference = Tab cambia campo · { $reference } mostra cosa accetta un campo · Invio rinomina (annullabile) · Esc annulla

# draft
renamebulk_more = { $count ->
        [one] … { $count } altro
       *[other] … { $count } altri
    }

# draft
renamebulk_no_changes = Nessuna modifica ai nomi

# draft
renamebulk_regex = Regex

# draft
renamebulk_regex_placeholder = Facoltativo: un pattern sull’intero nome

# draft
renamebulk_rename = Rinomina

# draft
renamebulk_replacement = Sostituzione

# draft
renamebulk_replacement_placeholder = Facoltativo: cosa diventa ogni corrispondenza, $1 per il suo primo gruppo

# draft
renamebulk_selection_changed = La selezione è cambiata dall’apertura: riapri la finestra

# draft
renamebulk_start = Inizio

# draft
renamebulk_template = Modello

# draft
renamebulk_title = { $count ->
        [one] Rinomina 1 elemento
       *[other] Rinomina { $count } elementi
    }

# draft
restart_dialog = Skwir non può riavviarsi mentre un altro programma attende la risposta alla sua finestra Apri o Salva: rispondi prima

# draft
restart_editing = Skwir non può riavviarsi mentre un file cifrato è in modifica: termina prima la modifica

# draft
restart_no_program = Skwir non sa dove si trova il suo programma: esci e avvialo tu

# draft
restart_not_kept = Skwir non può conservare le sue finestre per un riavvio: { $error }

# draft
restart_under_way = Skwir non può riavviarsi mentre sono in corso operazioni: riavvialo quando saranno terminate

# draft
restart_viewer = Skwir non può riavviarsi mentre è aperta una finestra del visualizzatore: chiudila prima

# draft
review_agent_asks = Agisce senza un piano da esaminare: consentilo solo questa volta, oppure rifiuta e l’agente ne sarà informato.

# draft
review_agent_hint = Invio lo consente una volta, Esc rifiuta

# draft
review_agent_stopped_waiting = L’agente ha smesso di attendere: non è stato eseguito nulla

# draft
review_all_left_out = Tutti i passaggi sono tralasciati, perché ciò su cui agiscono è cambiato dopo la creazione del piano: scarta il piano

# draft
review_all_left_out_hint = Tutti i passaggi sono tralasciati, perché ciò su cui agiscono è cambiato: Esc scarta

# draft
review_allow = Consenti

# draft
review_apply = Applica

# draft
review_apply_hint = Invio applica (annullabile), Esc scarta

# draft
review_cancel = Annulla

# draft
review_cannot_apply = Impossibile applicare: risolvi prima i conflitti

# draft
review_checking = Verifica in corso…

# draft
review_checking_steps = Verifica di ogni passaggio…

# draft
review_clashes_cancelled_copy = Annullato: nulla è stato copiato

# draft
review_clashes_cancelled_link = Annullato: nulla è stato collegato

# draft
review_clashes_cancelled_move = Annullato: nulla è stato spostato

# draft
review_clashes_stopped_waiting = Ha smesso di attendere: non è stato fatto nulla

# draft
review_connect = Connetti

# draft
review_connection_asks = Non viene inviato nulla al server finché non rispondi.

# draft
review_connection_cancelled = Annullato: nessuna connessione effettuata

# draft
review_connection_hint = Invio connette, Esc annulla

# draft
review_connection_stopped_waiting = Ha smesso di attendere: nessuna connessione effettuata

# draft
review_copy_anyway = Copia comunque

# draft
review_copy_stopped_waiting = La copia ha smesso di attendere: nulla è stato copiato

# draft
review_discard = Scarta

# draft
review_discarded = Proposta scartata: { $title }

# draft
review_has_conflicts = Questa proposta ha conflitti; scartala o risolvili

# draft
review_keep_unsure = Mantieni gli incerti

# draft
review_kept = { $kept ->
        [one] { $kept } passaggio mantenuto
       *[other] { $kept } passaggi mantenuti
    } su { $count }

# draft
review_kept_and_waiting = { $kept ->
        [one] { $kept } passaggio mantenuto
       *[other] { $kept } passaggi mantenuti
    } su { $count } · in attesa: { $waiting }

# draft
review_leave_out_unsure = Tralascia gli incerti

# draft
review_mark_percent = { $percent }%

# draft
review_marked_hint = Spazio mantiene o tralascia un passaggio, Invio applica ciò che è mantenuto (annullabile), Esc scarta

# draft
review_names_taken = { $count ->
        [one] { $count } nome già in uso: sceglierai cosa farne quando verrà applicato (mostrato qui come entrambi mantenuti, cartelle unite).
       *[other] { $count } nomi già in uso: sceglierai cosa farne quando verranno applicati (mostrato qui come entrambi mantenuti, cartelle unite).
    }

# draft
review_none_unsure = Nessun passaggio che puoi mantenere o tralasciare è incerto

# draft
review_note_then_names_taken = { $said } { $asked }

# draft
review_nothing_kept = Tutti i passaggi sono tralasciati: spuntane uno per applicare, o scarta il piano

# draft
review_nothing_kept_hint = Nessun passaggio mantenuto da applicare: Spazio ne mantiene uno, Esc scarta

# draft
review_nothing_kept_unsure_hint = Nessun passaggio mantenuto da applicare: { $keys } mantiene gli incerti, Spazio ne mantiene uno, Esc scarta

# draft
review_proposed = Proposta: { $title }

# draft
review_proposes = { $who } propone: { $title }

# draft
review_refuse = Rifiuta

# draft
review_refused = Rifiutato: l’agente è stato informato

# draft
review_room_asks = Non viene copiato nulla finché non rispondi.

# draft
review_room_cancelled = Annullato: nulla è stato copiato

# draft
review_room_hint = Invio copia comunque, Esc annulla

# draft
review_step_already_done = già fatto

# draft
review_step_conflict = { $change } — { $reason }

# draft
review_step_conflicts = conflitto

# draft
review_step_left_out = tralasciato

# draft
review_step_left_out_line = { $change } — { $reason }

# draft
review_step_mark_said = { $reason } (certezza: { $percent }%)

# draft
review_step_pending = in sospeso

# draft
review_step_pending_for_good = in sospeso, non annullabile

# draft
review_step_said = { $step }, { $status }

# draft
review_steps = { $count ->
        [one] { $count } passaggio
       *[other] { $count } passaggi
    }

# draft
review_steps_and_waiting = { $count ->
        [one] { $count } passaggio
       *[other] { $count } passaggi
    } · in attesa: { $waiting }

# draft
review_steps_group = Passaggi, { $kept ->
        [one] { $kept } mantenuto
       *[other] { $kept } mantenuti
    } su { $count }

# draft
review_waiting = In attesa: { $waiting }

# draft
review_within = In { $folder }

# draft
search_bar_advanced_tip = Parte della ricerca che nessun chip contiene

# draft
search_bar_all_of = Tutte le etichette di { $category }

# draft
search_bar_chip = { $facet }: { $value }

# draft
search_bar_depth_below = La ricerca guarda anche nelle sottocartelle · solo questa cartella

# draft
search_bar_depth_below_keys = La ricerca guarda anche nelle sottocartelle · solo questa cartella ({ $keys })

# draft
search_bar_depth_folder = Le parole filtrano solo questa cartella · si cercano anche le sue sottocartelle

# draft
search_bar_depth_folder_keys = Le parole filtrano solo questa cartella · si cercano anche le sue sottocartelle ({ $keys })

# draft
search_bar_depth_here = La ricerca guarda solo in questa cartella · anche le sue sottocartelle

# draft
search_bar_depth_here_keys = La ricerca guarda solo in questa cartella · anche le sue sottocartelle ({ $keys })

# draft
search_bar_depth_listed = { $pill } · cercato come elencato

# draft
search_bar_edit = Modifica…

# draft
search_bar_edit_address = Modifica l’indirizzo come testo

# draft
search_bar_edit_search = Modifica la ricerca come testo

# draft
search_bar_facets_folder = Filtra questa cartella per nome, genere, data, dimensione o etichetta

# draft
search_bar_facets_search = Restringi la ricerca per nome, genere, data, dimensione, etichetta o contenuto

# draft
search_bar_filter = Filtro

# draft
search_bar_folder_tip = { $pill } · solo questa cartella, non una ricerca

# draft
search_bar_lens_tip = { $pill } · mantenuto quando vai in altre cartelle e ricerche, finché non viene rimosso

# draft
search_bar_not_tagged = Senza etichetta

# draft
search_bar_remove = Rimuovi

# draft
search_bar_remove_pill = Rimuovi { $pill }

# draft
search_bar_tag = Etichetta

# draft
search_bar_typed = { $text }

# draft
sequence_nothing_follows = Qui nulla segue questi tasti

# draft
sequence_then = poi

# draft
session_chooser_setting = La vista, l’anteprima e le dimensioni delle finestre che rispondono alle finestre Apri e Salva di altri programmi, e la vista di quelle che chiedono immagini o video

# draft
session_place_names_setting = I nomi dati nella barra laterale alle posizioni che offre, che ogni finestra usa

# draft
session_setting = Vista, divisione, anteprima e linea temporale dell’ultima finestra

# draft
settings_activity_opens = Apri Attività automaticamente

# draft
settings_activity_opens_description = Attività si apre sopra il piè di finestra, sopra i file, con l’avanzamento di un’operazione, la sua velocità e i suoi pulsanti, quando un’operazione richiesta nella finestra dura a lungo.

# draft
settings_activity_opens_description_more = La sua freccia la ripiega nel piè di finestra finché ciò che è in corso non termina; la prossima operazione lunga la riapre. Se disattivata, si apre solo dalla striscia del piè di finestra, o con Ctrl+Shift+J.

# draft
settings_activity_unfold = Apri Attività dopo

# draft
settings_activity_unfold_description = Per quanto tempo gira un’operazione richiesta prima che si apra Attività.

# draft
settings_activity_unfold_description_more = Fino ad allora, e per ciò che è più rapido, la striscia del piè di finestra mostra come procede.

# draft
settings_add_folder_choose = Aggiungi

# draft
settings_after_restart = Si applica dopo il riavvio

# draft
settings_all_default = Ogni impostazione ha già il suo valore predefinito.

# draft
settings_automatic = Automatico

# draft
settings_browse = Sfoglia…

# draft
settings_browse_choose = Scegli

# draft
settings_buttons_for_views = Mostra i pulsanti delle viste

# draft
settings_buttons_for_views_data = Le viste a cui è dato un pulsante accanto all’indirizzo (true) o il cui pulsante è stato tolto (false), per id; ogni altra ha un pulsante se mostra i file così come sono elencati (list, grid, columns)

# draft
settings_buttons_for_views_description = Mostra un pulsante per ogni vista accanto all’indirizzo: elenco, griglia, colonne e ogni altra vista a cui è dato un pulsante nel menu dei pulsanti.

# draft
settings_buttons_for_views_description_more = Se disattivato, un solo pulsante le rappresenta tutte: mostra la vista in uso e apre il menu Vista, come in un riquadro troppo stretto per contenerle; un clic destro su di esso permette comunque di scegliere i pulsanti.

# draft
settings_cards = Schede a riquadri

# draft
settings_cards_description = Disegna i riquadri, le parti dell’anteprima e il terminale come schede sulla cornice della finestra, separate da uno spazio anziché da linee.

# draft
settings_cards_description_more = La barra laterale, le schede e i pulsanti della finestra poggiano sulla cornice. Quando la finestra è divisa, la riga superiore del riquadro attivo è sottolineata e l’altro riquadro è un po’ più scuro. Lo spazio tra due schede è il bordo da trascinare. Se disattivato, le aree della finestra sono separate da linee, come nelle versioni precedenti.

# draft
settings_choice_now_said = { $choice }, ora { $now }

# draft
settings_choices = Scelte

# draft
settings_choices_none = Nessuna scelta contiene ciò che hai digitato

# draft
settings_chooser_folders_kept_state = Le cartelle in cui ogni programma ha scelto per ultima, tramite la finestra che risponde ai suoi dialoghi Apri o Salva, per id del programma ("" per uno senza): le ultime dieci, dalla più recente (folders), e quando ha scelto l’ultima volta (used, secondi dal 1970)

# draft
settings_close = Chiudi

# draft
settings_code_appearance = Chiaro o scuro

# draft
settings_code_appearance_description = Disegna i file sorgente e il codice nei documenti in chiaro o in scuro.

# draft
settings_code_appearance_description_more = Automatico segue il tema di Skwir; Chiaro o Scuro mantiene il codice nel tema scelto qui sotto per quell’aspetto, con la sua barra laterale, la selezione e lo sfondo, qualunque aspetto abbia Skwir.

# draft
settings_code_dark_theme = Tema scuro

# draft
settings_code_dark_theme_description = I colori dei file sorgente e del codice nei documenti quando il codice è disegnato in scuro: mentre Skwir ha un aspetto scuro, o sempre quando Chiaro o scuro qui sopra è impostato su Scuro.

# draft
settings_code_dark_theme_description_more = Predefinito è il tema del codice della tavolozza scelta in Colori da, dove ne ha uno per quell’aspetto, altrimenti quello di Skwir, sul suo sfondo scuro; un tema porta con sé sfondo, grassetto e corsivo. I temi che hai aggiunto a bat, nella sua cartella dei temi, seguono quelli di bat.

# draft
settings_code_engine = Automatico usa

# draft
settings_code_engine_description = Quale grammatica colora un linguaggio lasciato su Automatico qui sotto quando lo conoscono sia bat sia una grammatica tree-sitter.

# draft
settings_code_engine_description_more = Con bat per primo, lo colora la grammatica di bat, o una che hai aggiunto a bat o a Sublime Text; con Tree-sitter per primo, la grammatica tree-sitter. Un linguaggio che ne conosce una sola è colorato da quella. Tree-sitter colora ciò che l’anteprima contiene per intero; un file più lungo è colorato da bat, altrimenti è mostrato senza colori.

# draft
settings_code_font = Font del codice

# draft
settings_code_font_description = Il font dei file sorgente e di testo, del codice nei documenti, della vista dei byte e del terminale, in cui ogni lettera ha la stessa larghezza.

# draft
settings_code_font_description_more = Automatico è il font a spaziatura fissa del tuo desktop, come lo legge Font da, altrimenti quello di Skwir.

# draft
settings_code_light_theme = Tema chiaro

# draft
settings_code_light_theme_description = I colori dei file sorgente e del codice nei documenti quando il codice è disegnato in chiaro: mentre Skwir ha un aspetto chiaro, o sempre quando Chiaro o scuro qui sopra è impostato su Chiaro.

# draft
settings_code_light_theme_description_more = Predefinito è il tema del codice della tavolozza scelta in Colori da, dove ne ha uno per quell’aspetto, altrimenti quello di Skwir, sul suo sfondo chiaro; un tema porta con sé sfondo, grassetto e corsivo. I temi che hai aggiunto a bat, nella sua cartella dei temi, seguono quelli di bat.

# draft
settings_code_text_size = Dimensione del testo del codice

# draft
settings_code_text_size_description = La dimensione dei file sorgente e di testo, della vista dei byte e del terminale; 100% è la dimensione del font a spaziatura fissa del tuo desktop, se ne indica una.

# draft
settings_code_text_size_now = La dimensione dei file sorgente e di testo, della vista dei byte e del terminale; 100% è la dimensione del font a spaziatura fissa del tuo desktop, se ne indica una, ora { $points } pt.

# draft
settings_code_theme_more = i temi che hai aggiunto a bat

# draft
settings_colors_from = Colori da

# draft
settings_colors_from_description = Da dove Skwir prende i suoi colori: quelli del tuo desktop o una delle tavolozze di Skwir.

# draft
settings_colors_from_description_more = Automatico legge i colori che il tuo desktop scrive per le sue applicazioni (quelli di Mandara), altrimenti quelli propri del tuo desktop (la combinazione di colori di Plasma, la tavolozza di LXQt, il tema di Omarchy, il tema GTK indicato da GNOME, MATE, Cinnamon o Xfce), altrimenti i colori di GTK (il suo tema, con il tuo foglio di stile GTK sopra, dove una shell del desktop come Noctalia, Caelestia o Dux Shell scrive i suoi colori), altrimenti la combinazione di colori di qt6ct, qt5ct, qtengine o hyprqt6engine; GTK o Qt legge solo quelli di quel toolkit. Una tavolozza mantiene il proprio colore d’accento e porta i colori del codice e del terminale, ciascuno in un aspetto chiaro e in uno scuro. Più contrasto, quando il tuo desktop lo chiede, è seguito qualunque cosa sia scelta.

# draft
settings_colors_from_macos = Da dove Skwir prende i suoi colori: quelli di macOS o una delle tavolozze di Skwir.

# draft
settings_colors_from_macos_more = Automatico adotta i colori con cui macOS disegna le sue finestre, con il colore d’accento che hai scelto e il suo Aumenta contrasto. Una tavolozza mantiene il proprio colore d’accento e porta i colori del codice e del terminale, ciascuno in un aspetto chiaro e in uno scuro. Aumenta contrasto è seguito qualunque cosa sia scelta.

# draft
settings_colors_from_windows = Da dove Skwir prende i suoi colori: il colore d’accento di Windows o una delle tavolozze di Skwir.

# draft
settings_colors_from_windows_more = Automatico adotta i colori di Skwir con il colore d’accento che hai scelto nelle impostazioni di Windows, o i colori di un tema a contrasto elevato finché ne è attivo uno. Una tavolozza mantiene il proprio colore d’accento e porta i colori del codice e del terminale, ciascuno in un aspetto chiaro e in uno scuro. L’esigenza di più contrasto di un tema a contrasto elevato è seguita qualunque cosa sia scelta.

# draft
settings_contents_pinned = Mantieni aperto l’indice

# draft
settings_contents_pinned_description = Mantieni aperto accanto a un documento o a un libro il suo indice mentre leggi, con il testo o le pagine ristretti per fare spazio.

# draft
settings_contents_pinned_description_more = Se disattivato, si apre sopra ciò che leggi e si chiude appena scegli una parte. Anche la puntina in cima all’indice lo cambia.

# draft
settings_dark = Scuro

# draft
settings_dates = Date

# draft
settings_dates_description = Le date descrittive si leggono come Oggi 14:02, martedì 09:30 o 12 mar, con l’ora esatta in un suggerimento.

# draft
settings_dates_description_more = ISO mostra ovunque 2026-03-12 14:02.

# draft
settings_dates_friendly = Descrittive

# draft
settings_dates_iso = ISO 8601

# draft
settings_diagram_colors = Colori dei diagrammi

# draft
settings_diagram_colors_description = Disegna i diagrammi Mermaid di un documento nei colori di Mermaid o in quelli di Skwir.

# draft
settings_diagram_colors_description_more = Quelli di Mermaid sono il suo tema chiaro, come lo mostra GitHub, o quello scuro quando Skwir è scuro. I colori che un diagramma si dà da sé vengono mantenuti in entrambi i casi.

# draft
settings_diagram_colors_mermaid = Quelli di Mermaid

# draft
settings_diagram_colors_skwir = Quelli di Skwir

# draft
settings_dialog = Impostazioni

# draft
settings_dialog_follows = Le finestre di dialogo seguono le tue finestre

# draft
settings_dialog_follows_description = Quando torni a una finestra di dialogo Apri o Salva da una finestra di Skwir, la finestra di dialogo va alla cartella di quella finestra, a meno che tu non vi abbia aperto un’altra cartella, selezionato dei file o digitato un filtro.

# draft
settings_dialog_follows_description_more = Indietro torna dov’era la finestra di dialogo. Ctrl+G ci va, che questa opzione sia attiva o no.

# draft
settings_differ = { $count ->
        [one] { $count } impostazione è diversa dal valore predefinito. I plugin restano attivi o disattivi come sono.
       *[other] { $count } impostazioni sono diverse dai valori predefiniti. I plugin restano attivi o disattivi come sono.
    }

# draft
settings_does_nothing = Qui non ha effetto. { $why }.

# draft
settings_drafts_told_state = Le lingue la cui traduzione è stata indicata come bozza

# draft
settings_drag_image = File trascinati

# draft
settings_drag_image_description = Come appaiono più file mentre li trascini.

# draft
settings_drag_image_description_more = Ventaglio mette quello che hai preso davanti ad altri due che sporgono dietro; Pila ne dispone altri due sotto, ciascuno un po’ più in basso; Mosaico ne affianca fino a quattro, con l’ultimo quadrato che indica quanti ne restano; Singolo mostra solo quello che hai preso. Un badge li conta, tranne nel mosaico. Un solo file è sempre la sua immagine.

# draft
settings_drag_image_fan = Ventaglio

# draft
settings_drag_image_mosaic = Mosaico

# draft
settings_drag_image_pile = Pila

# draft
settings_drag_image_single = Singolo

# draft
settings_edit_as_text = Modifica come testo

# draft
settings_fewer_settings = Meno impostazioni

# draft
settings_file = File delle impostazioni

# draft
settings_file_at = { $path }. Elenca solo ciò che differisce dai valori predefiniti.

# draft
settings_file_chooser = Dialoghi Apri e Salva

# draft
settings_file_chooser_already = I dialoghi Apri e Salva degli altri programmi sono già { $chooser }

# draft
settings_file_chooser_already_desktop = Il desktop sceglie già chi risponde ai dialoghi Apri e Salva degli altri programmi

# draft
settings_file_chooser_applies = Ha effetto quando il portale del desktop si riavvia, al prossimo accesso

# draft
settings_file_chooser_chosen = Dialoghi Apri e Salva degli altri programmi: { $chooser }, dal prossimo avvio del portale del desktop

# draft
settings_file_chooser_chosen_desktop = Il desktop sceglie chi risponde ai dialoghi Apri e Salva degli altri programmi, dal prossimo avvio del portale del desktop

# draft
settings_file_chooser_description = Chi risponde ai dialoghi Apri e Salva degli altri programmi, quelli che chiedono un dialogo al desktop: le finestre di Skwir o i dialoghi di un altro programma.

# draft
settings_file_chooser_description_more = Il portale del desktop lo legge all’avvio: una modifica ha effetto al prossimo accesso. I programmi che disegnano i propri dialoghi li mantengono.

# draft
settings_file_chooser_failed = Chi risponde ai dialoghi Apri e Salva è invariato: { $error }

# draft
settings_file_chooser_linked = Gestito da un altro programma: la configurazione del tuo portale è un collegamento a { $target }, che Skwir lascia com’è. Scegli lì

# draft
settings_file_chooser_not_installed = Qui non si può scegliere Skwir: il suo file del portale non è installato

# draft
settings_file_chooser_pending = Modificato dopo l’avvio del portale del desktop: ha effetto al suo prossimo avvio, al prossimo accesso

# draft
settings_file_chooser_put_back = Chi rispondeva ai dialoghi Apri e Salva degli altri programmi è ripristinato, dal prossimo avvio del portale del desktop

# draft
settings_file_chooser_put_back_gone = Quella scelta di chi risponde ai dialoghi Apri e Salva è già stata annullata

# draft
settings_file_chooser_reading = Lettura della configurazione del portale del desktop…

# draft
settings_file_chooser_refused = Nessuno: il portale del desktop non mostra alcun dialogo

# draft
settings_file_chooser_unnamed = Come sceglie il desktop

# draft
settings_files_opacity = Opacità dello sfondo dei file

# draft
settings_files_opacity_description = Quanto i file e il terminale nascondono ciò che sta dietro la finestra; al 100% lo nascondono.

# draft
settings_files_text_size = Dimensione del testo dei file

# draft
settings_files_text_size_description = Quanto grandi sono scritti nomi e dettagli nell’elenco, nella griglia, nelle colonne e nella bacheca; 100% è la dimensione dell’interfaccia.

# draft
settings_files_text_size_more = Righe ed etichette crescono con il testo, mentre icone e immagini mantengono la dimensione dello zoom.

# draft
settings_files_text_size_now = Quanto grandi sono scritti nomi e dettagli nell’elenco, nella griglia, nelle colonne e nella bacheca; 100% è la dimensione dell’interfaccia, ora { $points } pt.

# draft
settings_folder_preview_add_name = Aggiungi nome

# draft
settings_folder_preview_file = Mostra un README o una copertina

# draft
settings_folder_preview_file_description = Nell’anteprima, mostra una cartella tramite un file al suo interno che dice cosa contiene: il suo README, o la copertina di un album o di una cartella di foto.

# draft
settings_folder_preview_file_description_more = Il file mostrato è il primo dei nomi qui sotto che la cartella contiene. La scheda, il conteggio e Proprietà restano quelli della cartella; la × lascia il file e mostra il conteggio della cartella. Se disattivato, l’anteprima di una cartella dice quanti elementi contiene.

# draft
settings_folder_preview_name = Nome

# draft
settings_folder_preview_name_description = Il nome di un file, o un modello in cui * sta per qualsiasi carattere

# draft
settings_folder_preview_names = Nomi

# draft
settings_folder_preview_names_description = I file cercati, il primo per primo: un nome, o un modello in cui * sta per qualsiasi carattere (cover.* trova cover.jpg e cover.png).

# draft
settings_folder_preview_names_description_more = Maiuscole e minuscole sono ignorate. Una cartella è mostrata tramite il file del primo nome che contiene e che Skwir può visualizzare in anteprima; un file di cui non può mostrare l’anteprima è saltato in favore del successivo trovato.

# draft
settings_folders = Albero delle cartelle

# draft
settings_folders_description = Dove la barra laterale espande un albero di cartelle.

# draft
settings_folders_description_more = Sotto ogni posizione, ogni posizione che è una cartella si espande dove si trova: la cartella home, Documenti, un’unità, un server. In una sezione a sé, una sezione Cartelle contiene la cartella home, le unità e i server, ciascuno espandibile.

# draft
settings_folders_everywhere = Riapri le cartelle su altre unità e server

# draft
settings_folders_everywhere_description = All’avvio, riapri anche le cartelle lasciate espanse nella barra laterale su altre unità e su server già connessi.

# draft
settings_folders_everywhere_description_more = Leggerle può riattivare unità in sospensione. Se disattivato, tornano compresse e si riaprono come erano state lasciate appena la loro unità o il loro server viene aperto.

# draft
settings_folders_follow = Espandi fino alla cartella mostrata

# draft
settings_folders_follow_description = Con l’albero sotto ogni posizione, espandi la posizione che contiene la cartella mostrata dai file, fino a quella cartella, anche quando la posizione è compressa.

# draft
settings_folders_follow_description_more = Se disattivato, le cartelle seguono i file solo sotto una posizione che hai espanso.

# draft
settings_folders_off = Disattivato

# draft
settings_folders_places = Sotto ogni posizione

# draft
settings_folders_section = In una sezione a sé

# draft
settings_font = Font

# draft
settings_font_description = Il font dei menu, degli elenchi, delle barre e dei dialoghi di Skwir.

# draft
settings_font_description_more = Automatico è quello del tuo desktop, come lo legge Font da, altrimenti quello di Skwir, Inter.

# draft
settings_font_more = i font installati

# draft
settings_font_not_drawn = Questo font non può essere disegnato

# draft
settings_fonts_from = Font da

# draft
settings_fonts_from_description = Da dove Skwir legge i font che l’Automatico di un’impostazione dei font indica, e le loro dimensioni.

# draft
settings_fonts_from_now_read = Ora { $font } a { $points } pt, dimensioni lette da { $from }.

# draft
settings_fonts_from_now_usual = Ora { $font } a { $points } pt, la dimensione consueta del sistema, perché nessun desktop ne indica una.

# draft
settings_fonts_from_system = Automatico è il font di sistema, alla dimensione con cui scrivono le sue applicazioni; Di Skwir usa i font forniti con Skwir, Inter e JetBrains Mono, alla stessa dimensione.

# draft
settings_fonts_from_system_now = Automatico è il font di sistema, alla dimensione con cui scrivono le sue applicazioni; Di Skwir usa i font forniti con Skwir, Inter e JetBrains Mono, alla stessa dimensione. { $now }

# draft
settings_fonts_from_toolkits = Automatico legge le impostazioni proprie del tuo desktop, altrimenti quelle di GTK, altrimenti quelle di Qt. Di Skwir usa i font forniti con Skwir, Inter e JetBrains Mono, alle dimensioni che legge Automatico. GTK o Qt legge solo le impostazioni di quel toolkit, per quando i due indicano font diversi.

# draft
settings_fonts_from_toolkits_now = Automatico legge le impostazioni proprie del tuo desktop, altrimenti quelle di GTK, altrimenti quelle di Qt. Di Skwir usa i font forniti con Skwir, Inter e JetBrains Mono, alle dimensioni che legge Automatico. GTK o Qt legge solo le impostazioni di quel toolkit, per quando i due indicano font diversi. { $now }

# draft
settings_fonts_from_windows = Automatico è il font dell’interfaccia di Windows, alla dimensione con cui scrivono le sue nuove applicazioni, moltiplicata per la Dimensione del testo delle sue impostazioni di accessibilità; Di Skwir usa i font forniti con Skwir, Inter e JetBrains Mono, alla stessa dimensione.

# draft
settings_fonts_from_windows_now = Automatico è il font dell’interfaccia di Windows, alla dimensione con cui scrivono le sue nuove applicazioni, moltiplicata per la Dimensione del testo delle sue impostazioni di accessibilità; Di Skwir usa i font forniti con Skwir, Inter e JetBrains Mono, alla stessa dimensione. { $now }

# draft
settings_found_on = { $page } › { $section }

# draft
settings_full_path = Mostra il percorso completo

# draft
settings_full_path_description = Mostra l’intero percorso di una cartella sopra i suoi file, dalla radice, ogni cartella con il proprio nome: / › home › qualcuno › Documenti › 2026.

# draft
settings_full_path_description_more = Se disattivato, parte dalla cartella più profonda della barra laterale che la contiene, con il nome che ha nella barra laterale: Documenti › 2026, il nome di un’unità per una cartella su un’unità.

# draft
settings_grammar_added = { $program }: { $grammar }

# draft
settings_grammar_added_problem = { $detail } · { $grammar } di { $program }: { $problem }

# draft
settings_grammar_automatic = Automatico ({ $now })

# draft
settings_grammar_being_checked = { $grammar }, in verifica

# draft
settings_grammar_checking = Verifica in corso…

# draft
settings_grammar_colors_folder = i suoi colori da { $folder }

# draft
settings_grammar_colors_queries = i suoi colori da { $source ->
        [skwir] le query di Skwir
        [tree-sitter] le query della CLI di tree-sitter
        [zed] le query di Zed
        [helix] le query di Helix
        [neovim] le query di Neovim
        [emacs] le query di Emacs
       *[system] le query del sistema
    }

# draft
settings_grammar_combined = { $queries }, con { $library ->
        [skwir] una libreria nella cartella di Skwir
        [tree-sitter] la libreria della CLI di tree-sitter
        [zed] la libreria di Zed
        [helix] la libreria di Helix
        [neovim] la libreria di Neovim
        [emacs] la libreria di Emacs
       *[system] la libreria del sistema
    }

# draft
settings_grammar_folder_add = Aggiungi cartella

# draft
settings_grammar_folder_held = Cosa conteneva

# draft
settings_grammar_folder_name = Cartella

# draft
settings_grammar_folders = Dove sono state cercate le grammatiche

# draft
settings_grammar_folders_description = Ogni cartella che Skwir ha letto in cerca di grammatiche tree-sitter, e i linguaggi che conteneva.

# draft
settings_grammar_folders_description_more = Ciò che è stato quasi trovato viene per primo, ognuno con ciò che occorre fare: un repository una cartella troppo in profondità, una libreria senza query con cui colorare, una cartella indicata dalla configurazione della CLI di tree-sitter che non esiste.

# draft
settings_grammar_folders_nearly = Dove sono state cercate le grammatiche: { $count ->
        [one] { $count } quasi trovata
       *[other] { $count } quasi trovate
    }

# draft
settings_grammar_for_data = Cosa colora ogni linguaggio scelto nella pagina Lettura: il nome di un linguaggio, in minuscolo, associato a bat, plain, o a dove è stata trovata la sua grammatica tree-sitter (skwir, tree-sitter, zed, helix, neovim, system, emacs)

# draft
settings_grammar_gone_bat = { $detail } · la grammatica di bat scelta non c’è più: Automatico

# draft
settings_grammar_gone_plain = { $detail } · Il testo semplice scelto non c’è più: Automatico

# draft
settings_grammar_gone_tree = { $detail } · la grammatica di { $source } scelta non c’è più: Automatico

# draft
settings_grammar_held_languages = { $source }: { $languages }

# draft
settings_grammar_held_more = { $source }: { $count ->
        [one] { $count } linguaggio
       *[other] { $count } linguaggi
    }: { $languages }

# draft
settings_grammar_held_nothing = { $source }: niente

# draft
settings_grammar_held_others = { $count ->
        [one] { $count } altro
       *[other] { $count } altri
    }

# draft
settings_grammar_nearly = { $source }: { $said }

# draft
settings_grammar_no_language = Nessun linguaggio indicato

# draft
settings_grammar_none_there = nessuna delle sue cartelle esiste: { $folders }

# draft
settings_grammar_not_checked = Non verificata ({ $why }): verificata di nuovo all’apertura delle impostazioni

# draft
settings_grammar_not_saved = La grammatica scelta non è stata salvata: { $error }

# draft
settings_grammar_plain = Testo semplice

# draft
settings_grammar_tree = { $source } (tree-sitter)

# draft
settings_grammar_unknown = { $grammar } non è una grammatica che si possa scegliere

# draft
settings_grid_fill = Riempi le miniature

# draft
settings_grid_fill_description = Ritaglia ogni miniatura della griglia in un quadrato, così una cartella di immagini si legge come una galleria.

# draft
settings_grid_fill_description_more = Se disattivato, mostra ogni immagine per intero.

# draft
settings_grid_pack_folders = Mostra affiancati i piccoli gruppi di cartelle

# draft
settings_grid_pack_folders_description = Quando la griglia è raggruppata per cartella, mette sulla stessa riga i gruppi vicini che ci stanno.

# draft
settings_grid_pack_folders_more = Se disattivato, ogni cartella inizia una nuova riga.

# draft
settings_hidden_look = Aspetto dei file nascosti

# draft
settings_hidden_look_description = Come vengono disegnati i file e le cartelle nascosti quando sono mostrati.

# draft
settings_hidden_look_description_more = Attenuati disegna la loro icona o miniatura più chiara ma non il loro nome, così si distinguono da un file tagliato, che sbiadisce per intero; uno nascosto dal sistema, il cui nome non inizia con un punto, ha anche un occhio barrato. Contrassegnati mette invece un occhio barrato su ognuno. Come gli altri file lo mette solo su quelli il cui nome non inizia con un punto.

# draft
settings_hidden_look_dimmed = Attenuati

# draft
settings_hidden_look_marked = Contrassegnati

# draft
settings_hidden_look_plain = Come gli altri file

# draft
settings_hints_state = I comandi di cui il suggerimento della scorciatoia è già stato mostrato

# draft
settings_icon_theme = Tema delle icone

# draft
settings_icon_theme_description = Le icone con cui Skwir disegna file, cartelle e posizioni.

# draft
settings_icon_theme_description_more = Automatico segue la scelta del tuo desktop.

# draft
settings_icon_theme_more = i temi di icone installati

# draft
settings_in_memory = Le impostazioni sono tenute in memoria per questa sessione.

# draft
settings_intro_ai = I modelli che usano alcuni plugin: che cosa fa ciascuno, quanto spazio occupa e dove si trova. Un modello viene scaricato solo quando lo chiedi, e funziona su questo computer: ciò che legge resta qui.

# draft
settings_intro_appearance = Come appare Skwir.

# draft
settings_intro_changed = Ogni impostazione che differisce dal valore predefinito e ogni plugin attivato o disattivato rispetto a come viene fornito Skwir, ciascuno con la sua via del ritorno.

# draft
settings_intro_custom_actions = I tuoi programmi, eseguiti su ciò che è scelto dal suo menu, dalla tavolozza o con un tasto, e le azioni che altri gestori di file conservano per te. Apri con › Aggiungi azione personalizzata… ne avvia una per ciò che è selezionato.

# draft
settings_intro_exclusions = I file e le cartelle che Skwir lascia fuori: dalle ricerche, dai conteggi delle etichette e dalla linea temporale sotto la cartella in cui guardano, e da ciò che vedono agenti, plugin esterni a Skwir e modelli. Quelle di Skwir sono in categorie, ciascuna con il proprio interruttore; spunta o deseleziona ogni voce, o aggiungi le tue. Anche gli indici a cui Skwir può chiederlo tengono fuori i tuoi segreti (Indice).

# draft
settings_intro_exclusions_no_index = I file e le cartelle che Skwir lascia fuori: dalle ricerche, dai conteggi delle etichette e dalla linea temporale sotto la cartella in cui guardano, e da ciò che vedono agenti, plugin esterni a Skwir e modelli. Quelle di Skwir sono in categorie, ciascuna con il proprio interruttore; spunta o deseleziona ogni voce, o aggiungi le tue.

# draft
settings_intro_general = La lingua che parla Skwir, cosa fa all’avvio e con le cartelle che altri programmi aprono, con le schede, la divisione e l’indirizzo, con ciò che trascini e rilasci o elimini, e mentre un’operazione è in corso. Le modifiche hanno effetto man mano che le fai.

# draft
settings_intro_index_contents = Ciò che rende veloci le ricerche: un indice dei nomi, che dice quali file hanno un dato nome, e un indice dei contenuti, che dice quali file contengono una parola, ciascuno dove dimostra di essere aggiornato. Dove nessun indice risponde, una ricerca guarda in ogni cartella.

# draft
settings_intro_keyboard = Ogni azione e i suoi tasti, raggruppati per dove funzionano. Fai clic su un tasto per cambiarlo, o su + per aggiungerne uno: i tuoi sostituiscono quelli di Skwir sugli stessi tasti in quel contesto.

# draft
settings_intro_media = Come si susseguono le immagini, come si riproducono audio e video, come si disegnano i modelli 3D e su cosa si disegnano le mappe.

# draft
settings_intro_network = I server della sezione Rete della barra laterale, aggiunti, modificati e rimossi qui come dai loro menu, e dove sono conservati quelli aggiunti tramite il loro indirizzo; poi gli strumenti che aprono un indirizzo.

# draft
settings_intro_notes = Etichette, valutazioni e commenti: come vengono proposte le etichette, e i luoghi in cui sono conservate, così che le vedano anche il desktop, un Mac e altre applicazioni. Ogni luogo è letto, e ciò che contengono viene unito. Ognuno è scritto come scegli: mai; dove il file ha già annotazioni, lì; lì, e anche dove il volume del file non conserva attributi (viene allora avviato un luogo, quello che la sua cartella usa già per primo); oppure per ogni file modificato.

# draft
settings_intro_plugins = Tutto ciò che va oltre il nucleo è un plugin. Disattivarne uno rimuove i suoi comandi, le sue viste e le sue impostazioni finché non viene riattivato.

# draft
settings_intro_privacy = Ciò che lascia questa macchina. Un agente che guida Skwir, e un plugin esterno a Skwir, non vedono mai una cartella privata: né i suoi nomi, né ciò che contengono i suoi file. Ciò che ogni plugin può fare è detto nella sua riga della pagina Plugin.

# draft
settings_intro_reading = Come si leggono nell’anteprima documenti, libri, fumetti, Markdown, testo e codice, e quale motore legge ciascuno di essi.

# draft
settings_intro_terminal = Il pannello del terminale, e la shell che esegue un comando sulla selezione.

# draft
settings_intro_views = Come una cartella mostra i suoi file: il loro ordine, dove vanno i file nascosti e il loro aspetto, come si contano le dimensioni, la griglia, le colonne dell’elenco, le miniature disegnate per loro, ciò che mostra la sua anteprima e ciò che Git dice di loro.

# draft
settings_keep_awake = Tieni attivo il computer mentre un’operazione è in corso

# draft
settings_keep_awake_description = Mentre una copia, uno spostamento o un’altra operazione è in corso e non è in pausa, il computer non va in sospensione da solo.

# draft
settings_keep_awake_description_more = Chiudere il coperchio di un portatile lo mette comunque in sospensione.

# draft
settings_language_add = Aggiungi linguaggio

# draft
settings_language_files = File

# draft
settings_language_name = Linguaggio

# draft
settings_languages = Linguaggi

# draft
settings_languages_description = Ogni linguaggio per cui è stata trovata o aggiunta una grammatica, con i file in cui è scritto e la grammatica che li colora.

# draft
settings_languages_description_at = Automatico segue la scelta qui sopra. bat colora con la propria grammatica, o con una che hai aggiunto a bat o a Sublime Text. Ogni grammatica tree-sitter è chiamata con il nome del luogo in cui è stata trovata, e una che non può essere usata è in grigio, con il motivo. Testo semplice mostra i file senza colori. Le grammatiche tree-sitter sono cercate nella cartella delle grammatiche di Skwir ({ $folder }) e dove le conservano la CLI di tree-sitter, Zed, Helix, Neovim, Emacs e il sistema. Il repository di una grammatica messo nella cartella delle grammatiche di Skwir colora con le proprie query, compilato o no: se non compilato, le sue query colorano la grammatica dello stesso linguaggio trovata altrove (Emacs non conserva query con le sue grammatiche). Lì, languages.toml dice quali file colora un linguaggio.

# draft
settings_languages_description_more = Automatico segue la scelta qui sopra. bat colora con la propria grammatica, o con una che hai aggiunto a bat o a Sublime Text. Ogni grammatica tree-sitter è chiamata con il nome del luogo in cui è stata trovata, e una che non può essere usata è in grigio, con il motivo. Testo semplice mostra i file senza colori. Le grammatiche tree-sitter sono cercate nella cartella delle grammatiche di Skwir e dove le conservano la CLI di tree-sitter, Zed, Helix, Neovim, Emacs e il sistema. Il repository di una grammatica messo nella cartella delle grammatiche di Skwir colora con le proprie query, compilato o no: se non compilato, le sue query colorano la grammatica dello stesso linguaggio trovata altrove (Emacs non conserva query con le sue grammatiche). Lì, languages.toml dice quali file colora un linguaggio.

# draft
settings_launch_opens = Apri le cartelle di altri programmi in

# draft
settings_launch_opens_description = Dove si apre una cartella quando un altro programma la apre in un Skwir già in esecuzione: il Mostra nella cartella di un browser, un launcher, o `skwir` e una cartella digitati in un terminale.

# draft
settings_launch_opens_description_more = Con Una nuova finestra, la cartella si apre in una finestra propria; con Una scheda, si apre in una scheda della finestra usata per ultima, e Skwir avviato di nuovo senza cartella porta in primo piano quella finestra.

# draft
settings_launch_opens_tab = Una scheda

# draft
settings_launch_opens_window = Una nuova finestra

# draft
settings_less = Meno

# draft
settings_light = Chiaro

# draft
settings_model_perspective = Prospettiva

# draft
settings_model_perspective_description = Disegna i modelli 3D in prospettiva, con le parti più vicine più grandi, come le vede una fotocamera.

# draft
settings_model_perspective_description_more = Se disattivato, ogni parte mantiene la sua dimensione a qualsiasi profondità, come nell’immagine del modello e in un disegno tecnico.

# draft
settings_model_smooth = Ombreggiatura morbida

# draft
settings_model_smooth_description = Ombreggia i modelli 3D in modo morbido sulle facce, come si legge meglio una superficie scansionata o scolpita.

# draft
settings_model_smooth_description_more = Se disattivato, ogni faccia è ombreggiata in piano, così si vedono le sfaccettature e gli spigoli di un pezzo stampato.

# draft
settings_models = Modelli non in uso

# draft
settings_models_description = Trovati su questo computer, non usati da alcun plugin attivo.

# draft
settings_models_detail = Dove si trova

# draft
settings_models_kept = Questo modello è in uso, e il suo plugin non lo rimuove

# draft
settings_models_name = Modello

# draft
settings_models_remove_asks = Rimuovere { $model } libera { $size } nella tua cartella dei dati: per usarlo andrà scaricato di nuovo.

# draft
settings_models_shared = Più di un plugin attivo usa questo modello: disattivali tutti tranne uno per rimuoverlo

# draft
settings_models_unknown = Nessun modello { $id } su questo computer

# draft
settings_more = Più

# draft
settings_more_settings = Più impostazioni ({ $count })

# draft
settings_narrow_choices = Digita per restringere

# draft
settings_no_file = Non esiste ancora un file delle impostazioni: ogni impostazione ha il suo valore predefinito

# draft
settings_no_plugin = Nessun plugin corrisponde a { $typed }.

# draft
settings_not_installed = { $name } (non installato)

# draft
settings_nothing_changed = Ogni impostazione ha il suo valore predefinito, e ogni plugin è come viene fornito Skwir.

# draft
settings_nothing_found = Nessuna corrispondenza per { $typed }.

# draft
settings_notify_desktop = Avvisa il desktop quando termina un’operazione lunga

# draft
settings_notify_desktop_description = Il desktop mostra una notifica quando termina un’operazione durata 5 secondi o più, o attende il suo server, mentre la finestra di Skwir è in secondo piano.

# draft
settings_notify_desktop_description_more = Con la finestra chiusa, ogni operazione che termina è segnalata. Un clic sulla notifica riporta la finestra in primo piano con Attività aperta. Le notifiche sono ritirate appena torni nella finestra.

# draft
settings_opacity = Opacità dello sfondo

# draft
settings_opacity_below = Al di sotto, ciò che sta dietro la finestra traspare, sfocato dove il tuo desktop sfoca; testo, icone, immagini, menu e dialoghi restano interi. Su uno sfondo vivace o contrastante, il testo può leggersi meno chiaramente. Mentre il tuo desktop chiede più contrasto, la finestra resta intera.

# draft
settings_opacity_description = Quanto le barre, le schede, la barra laterale e le barre dell’anteprima nascondono ciò che sta dietro la finestra; al 100% lo nascondono.

# draft
settings_open_file = Apri

# draft
settings_page_empty = Qui, per ora, non c’è nulla da regolare.

# draft
settings_page_modified = { $count }

# draft
settings_page_named = Pagina

# draft
settings_pages = Pagine

# draft
settings_path_not_set = Non impostato

# draft
settings_peek_header = Intestazione nell’occhiata e nel visualizzatore

# draft
settings_peek_header_description = Nell’occhiata e nel visualizzatore (skw), mostra la stessa intestazione sopra il file, con i pulsanti che contiene.

# draft
settings_peek_header_description_more = Disattivata, mostrano il file da solo, e i pulsanti dell’intestazione se ne vanno con essa: Proprietà, il pulsante di chiusura dell’occhiata e i pulsanti della finestra del visualizzatore dove l’intestazione è la sua barra del titolo. Esc chiude l’uno e l’altro.

# draft
settings_plugin_absent = Questo plugin non fa parte di questa build.

# draft
settings_plugin_enabled = Attivo

# draft
settings_plugin_from = Da { $origin }

# draft
settings_plugin_may = Può: { $what }

# draft
settings_plugin_off = Attiva il plugin per cambiarne le impostazioni.

# draft
settings_plugin_pages = Impostazioni dei plugin

# draft
settings_plugin_requirement_found = Trovato: { $program }

# draft
settings_plugin_requirement_missing = Non trovato: { $program } — { $purpose }

# draft
settings_plugin_requirement_missing_nix = Non trovato: { $program } — { $purpose }: attiva { $flag } nel pacchetto Nix di Skwir

# draft
settings_plugin_requirement_missing_package = Non trovato: { $program } — { $purpose }: { $package } lo installa

# draft
settings_plugin_settings = Impostazioni

# draft
settings_plugin_with_group = Si attiva con il suo gruppo

# draft
settings_plugins_caption = Plugin

# draft
settings_plugins_filter = Filtra per nome o per ciò che fa

# draft
settings_plugins_filter_label = Filtra i plugin

# draft
settings_plugins_group_count = { $on ->
        [one] { $on } attivo su { $of }
       *[other] { $on } attivi su { $of }
    }

# draft
settings_plugins_group_lacks = Non trovato: { $program } — { $purposes }

# draft
settings_plugins_group_lacks_nix = Non trovato: { $program } — { $purposes }: attiva { $flag } nel pacchetto Nix di Skwir

# draft
settings_plugins_group_lacks_one_of = Non trovati: { $programs } — { $purposes }: installane uno

# draft
settings_plugins_group_lacks_one_of_nix = Non trovati: { $programs } — { $purposes }: attiva { $flags } nel pacchetto Nix di Skwir

# draft
settings_plugins_group_lacks_one_of_packages = Non trovati: { $programs } — { $purposes }: installa { $packages }

# draft
settings_plugins_group_lacks_package = Non trovato: { $program } — { $purposes }: { $package } lo installa

# draft
settings_plugins_new = Nuovo

# draft
settings_plugins_outside = Plugin esterni

# draft
settings_preview_header = Intestazione sopra l’anteprima

# draft
settings_preview_header_description = Nel pannello di anteprima, mostra l’icona, il nome, il tipo, la dimensione, la data, la valutazione e le etichette del file sopra ciò che mostra.

# draft
settings_preview_header_description_more = Disattivata, l’anteprima inizia dal file stesso, e Proprietà, quando è mostrato, indica anche il nome e il tipo. Anche un clic destro sull’intestazione la nasconde.

# draft
settings_preview_opacity = Opacità dello sfondo dell’anteprima

# draft
settings_preview_opacity_description = Quanto un’anteprima nasconde ciò che sta dietro la finestra, qualunque cosa mostri.

# draft
settings_preview_opacity_description_more = Cioè testo, una tabella, musica, lo spazio attorno a un’immagine, una pagina o un film, e Proprietà accanto; al 100% lo nasconde. Al di sotto, ciò che sta dietro la finestra traspare, sfocato dove il tuo desktop sfoca; testo, icone, immagini, menu e dialoghi restano interi. Su uno sfondo vivace o contrastante, il testo può leggersi meno chiaramente. Mentre il tuo desktop chiede più contrasto, la finestra resta intera.

# draft
settings_printed_pages = Numeri di pagina stampati

# draft
settings_printed_pages_description = Conta dove sei con i numeri di pagina elencati dall’edizione stampata di un libro, o con cui sono stampate le pagine di un PDF.

# draft
settings_printed_pages_description_more = Cioè pagina 47 di 312 anziché capitolo 3 di 12; un libro che non li ha conta i capitoli.

# draft
settings_read_ahead = Leggi in anticipo

# draft
settings_read_ahead_description = Mentre scorri le immagini, nel pannello di anteprima, in anteprima rapida o a schermo intero, decodifica la successiva prima che ci arrivi, così appare subito.

# draft
settings_read_ahead_description_more = L’anteprima legge in anticipo nel pannello dopo due passaggi nella stessa direzione, e nel frattempo tiene in memoria un’immagine in più. Se disattivato, ogni immagine è decodificata quando ci arrivi.

# draft
settings_read_only = Il tuo file delle impostazioni è di sola lettura (Home Manager lo collega, per esempio): una modifica qui non viene conservata. Cambiale dove sono dichiarate.

# draft
settings_reader_continuous = Scorrimento continuo

# draft
settings_reader_continuous_description = Leggi un documento, un libro impaginato o un fumetto come un’unica colonna scorrevole.

# draft
settings_reader_continuous_description_more = Se disattivato, mostra una pagina alla volta. Anche il pulsante del lettore lo cambia.

# draft
settings_reader_drag = Trascina per spostare la pagina

# draft
settings_reader_drag_description = Un trascinamento sul testo di una pagina sposta la pagina, come farebbe una mano, anziché selezionare il testo.

# draft
settings_reader_drag_description_more = Dove un trascinamento non ha testo da selezionare (i margini e le immagini di una pagina, una pagina senza testo, attorno e tra le pagine, un’immagine ingrandita), sposta comunque ciò che è mostrato, e lo stesso fa un trascinamento con il pulsante centrale. Anche il pulsante del lettore lo cambia.

# draft
settings_reading_font = Font di lettura

# draft
settings_reading_font_description = Il font in cui si leggono libri, file Markdown e HTML, documenti e posta.

# draft
settings_reading_font_description_more = Automatico è il font dei documenti del tuo desktop, come lo legge Font da, altrimenti quello dell’interfaccia.

# draft
settings_reading_text_size = Dimensione del testo di lettura

# draft
settings_reading_text_size_description = La dimensione a cui si aprono libri, file Markdown e HTML, documenti e posta; 100% è la dimensione con cui i browser scrivono il testo di una pagina.

# draft
settings_reading_text_size_now = La dimensione a cui si aprono libri, file Markdown e HTML, documenti e posta; 100% è la dimensione con cui i browser scrivono il testo di una pagina, ora { $points } pt.

# draft
settings_reading_width = Larghezza di lettura

# draft
settings_reading_width_comfortable = Comoda

# draft
settings_reading_width_description = Quanto possono allungarsi le righe di un libro, di un file Markdown o HTML prima che il testo smetta di allargarsi e stia al centro dell’anteprima.

# draft
settings_reading_width_description_more = Stretta è circa 65 caratteri, Comoda 85, Ampia 110; Larghezza intera usa l’intero pannello, con margini piccoli.

# draft
settings_reading_width_full = Larghezza intera

# draft
settings_reading_width_narrow = Stretta

# draft
settings_reading_width_wide = Ampia

# draft
settings_requirement_missing = Non trovato: { $name }, { $purpose }

# draft
settings_restore_all = Ripristina tutto…

# draft
settings_restore_confirm = Fai di nuovo clic per ripristinare

# draft
settings_restore_default = Ripristina il valore predefinito: { $default }

# draft
settings_restore_defaults = Ripristina i valori predefiniti

# draft
settings_restore_unset = Ripristina il valore predefinito (non impostato)

# draft
settings_revert = Ripristina

# draft
settings_saved = Salvato

# draft
settings_saving = Salvataggio…

# draft
settings_search = Cerca nelle impostazioni

# draft
settings_search_results = Risultati della ricerca

# draft
settings_single_tab = Mostra una scheda singola

# draft
settings_single_tab_description = Mostra le schede anche quando la finestra ne ha una sola, chiamata come la posizione che mostra.

# draft
settings_single_tab_description_more = Se disattivato, gli elenchi occupano la riga della striscia; Nuova scheda resta nel menu Altro e su Ctrl+T.

# draft
settings_size_step_points = { $step } ({ $points } pt)

# draft
settings_slideshow = Presentazione

# draft
settings_slideshow_description = Per quanto tempo una presentazione mostra ogni immagine.

# draft
settings_slideshow_description_more = Una presentazione riproduce le immagini della cartella o della ricerca a schermo intero, nell’ordine in cui sono elencate, da quella mostrata fino all’ultima.

# draft
settings_slideshow_pace = { $count ->
        [one] { $count } secondo
       *[other] { $count } secondi
    }

# draft
settings_specimen = Quel fez sghembo copre davanti. 0123456789

# draft
settings_table_cell = { $section }: { $setting }

# draft
settings_tabs_at = Mostra le schede

# draft
settings_tabs_at_description = Dove sono elencate le schede.

# draft
settings_tabs_at_description_more = Sopra i file, una striscia sopra i riquadri le contiene, una accanto all’altra. Nella barra laterale, sono il suo primo gruppo, una riga ciascuna, e i riquadri partono dall’alto della finestra; mentre la barra laterale è nascosta, o la finestra è troppo stretta per contenerla, tornano sopra i file.

# draft
settings_tabs_at_sidebar = Nella barra laterale

# draft
settings_tabs_at_strip = Sopra i file

# draft
settings_text_continuous = Scorrimento continuo del testo

# draft
settings_text_continuous_description = Leggi un libro, un documento, una pagina in modalità lettura o un messaggio come un’unica colonna scorrevole.

# draft
settings_text_continuous_description_more = Se disattivato, mostra una schermata alla volta, che termina a una riga intera: la rotellina, le frecce e PagGiù la scorrono, e dopo l’ultima pagina di un capitolo arriva il capitolo successivo. Anche il pulsante accanto alla dimensione del testo lo cambia.

# draft
settings_text_size = Dimensione del testo

# draft
settings_text_size_description = Quanto grande Skwir scrive i suoi menu, le barre, la barra laterale, i dialoghi e le viste dei file; 100% è { $desktop ->
        [system] la dimensione del testo del tuo sistema
        [desktop] la dimensione del font del tuo desktop
       *[usual] la dimensione consueta, perché nessun desktop ne indica una
    }.

# draft
settings_text_size_more = Barre, righe e menu crescono con il testo; le icone mantengono la loro dimensione.

# draft
settings_text_size_now = Quanto grande Skwir scrive i suoi menu, le barre, la barra laterale, i dialoghi e le viste dei file; 100% è { $desktop ->
        [system] la dimensione del testo del tuo sistema
        [desktop] la dimensione del font del tuo desktop
       *[usual] la dimensione consueta, perché nessun desktop ne indica una
    }, ora { $points } pt.

# draft
settings_text_size_preview_buttons = I pulsanti delle dimensioni dell’anteprima continuano a cambiare solo il file mostrato.

# draft
settings_theme = Tema

# draft
settings_theme_description = Segui la preferenza chiaro o scuro del desktop, oppure usane sempre uno.

# draft
settings_title_ai = IA

# draft
settings_title_appearance = Aspetto

# draft
settings_title_bar = Barra del titolo

# draft
settings_title_bar_description = Dove sono il titolo della finestra e i suoi pulsanti.

# draft
settings_title_bar_description_here = Sistema: la barra del titolo del sistema, o una di Skwir simile dove il sistema non ne disegna (GNOME). Compatta: una barra sottile di Skwir sulla sua cornice, con il titolo al centro. Nella riga superiore: i pulsanti alle estremità della riga superiore di Skwir, le cui parti vuote spostano la finestra, come hanno le applicazioni di GNOME. Automatico è la barra del titolo del sistema dove ne disegna una, la riga superiore dove non lo fa. { $here }

# draft
settings_title_bar_description_more = Sistema: la barra del titolo del sistema, o una di Skwir simile dove il sistema non ne disegna (GNOME). Compatta: una barra sottile di Skwir sulla sua cornice, con il titolo al centro. Nella riga superiore: i pulsanti alle estremità della riga superiore di Skwir, le cui parti vuote spostano la finestra, come hanno le applicazioni di GNOME. Automatico è la barra del titolo del sistema dove ne disegna una, la riga superiore dove non lo fa.

# draft
settings_title_changed = Modificate da te

# draft
settings_title_custom_actions = Azioni personalizzate

# draft
settings_title_exclusions = Esclusioni

# draft
settings_title_general = Generale

# draft
settings_title_index = Indice

# draft
settings_title_keyboard = Tastiera

# draft
settings_title_media = Immagini e media

# draft
settings_title_network = Rete

# draft
settings_title_notes = Etichette e annotazioni

# draft
settings_title_plugins = Plugin

# draft
settings_title_privacy = Privacy

# draft
settings_title_reading = Lettura

# draft
settings_title_terminal = Terminale

# draft
settings_title_views = Cartelle e viste

# draft
settings_unfolded_state = Le pagine delle impostazioni espanse per mostrare tutte le loro impostazioni

# draft
settings_up_button = Mostra un pulsante Su

# draft
settings_up_button_description = Mostra Su dopo Indietro e Avanti: porta alla cartella che contiene quella mostrata, o alla posizione prima di essa nel percorso, come fa Alt+Up.

# draft
settings_up_button_description_more = Se disattivato, ci porta il penultimo segmento del percorso.

# draft
settings_wrap_lines = A capo automatico

# draft
settings_wrap_lines_description = Manda a capo le righe lunghe di un file di testo adattandole al pannello, con il numero di una riga sulla sua prima riga.

# draft
settings_wrap_lines_description_more = Se disattivato, proseguono di lato e il pannello scorre con loro.

# draft
shell_address = Indirizzo

# draft
shell_address_placeholder = Percorso, query:… o posizione

# draft
shell_cannot_rename = Questo non può essere rinominato

# draft
shell_compared_differs = { $what } è diverso da quello copiato

# draft
shell_compared_differs_text = Il testo è diverso da quello copiato

# draft
shell_compared_nothing = Nessun valore copiato con cui confrontare { $what }

# draft
shell_compared_nothing_text = Nessun testo copiato con cui confrontare

# draft
shell_compared_same = { $what } corrisponde a quello copiato

# draft
shell_compared_same_text = Il testo corrisponde a quello copiato

# draft
shell_copied_text = Testo copiato

# draft
shell_copied_what = Copiato: { $what }

# draft
shell_find = Trova

# draft
shell_find_before = Trova prima

# draft
shell_find_none = Nessun nome contiene { $pattern }

# draft
shell_find_nothing = Niente da cercare di nuovo: premi / prima

# draft
shell_hidden_shown = I file nascosti sono visibili, incluso { $name }

# draft
shell_new_file_accept = Crea

# draft
shell_new_file_placeholder = Nome del file, o nome di una cartella che termina con /

# draft
shell_new_file_title = Nuovo file

# draft
shell_new_folder_accept = Crea

# draft
shell_new_folder_placeholder = Nome della cartella

# draft
shell_new_folder_title = Nuova cartella

# draft
shell_no_other_pane = Non c’è un altro riquadro: dividi prima la finestra

# draft
shell_no_player = Niente è in riproduzione né pronto da riprodurre

# draft
shell_no_such_part = Nessuna parte della finestra si chiama { $part }

# draft
shell_no_view = nessuna vista registrata

# draft
shell_not_carried_out = ui.{ $command } non è eseguito qui

# draft
shell_nothing_new = Qui non si può creare nulla di nuovo

# draft
shell_nothing_selected = Seleziona prima un file o una cartella

# draft
shell_placeholder_said = { $title }. { $detail }

# draft
shell_preview_takes_no_keys = Ciò che l’anteprima mostra non usa tasti

# draft
shell_quit_one_waits_for_server = Un’operazione attende che il suo server risponda di nuovo, per proseguire da sola. Skwir può attenderlo senza la sua finestra, poi uscire. Oppure interrompi ora: non prosegue, e ciò che ha terminato resta.

# draft
shell_quit_waits_for_server = { $action }: questa operazione attende che il suo server risponda di nuovo, per proseguire da sola. Skwir può attenderlo senza la sua finestra, poi uscire. Oppure interrompi ora: non prosegue, e ciò che ha terminato resta.

# draft
shell_rename_accept = Rinomina

# draft
shell_rename_one = seleziona esattamente una voce da rinominare

# draft
shell_rename_placeholder = Nuovo nome

# draft
shell_rename_title = Rinomina

# draft
shell_renamed_both = { $unhid }. { $left }

# draft
shell_renamed_filtered = { $count ->
        [1] Rinominato { $name }, ma escluso dal filtro
       *[other] { $count } elementi rinominati sono esclusi dal filtro
    }

# draft
shell_renamed_not_shown = { $count ->
        [1] Rinominato { $name }, ma non visibile qui
       *[other] { $count } elementi rinominati non sono visibili qui
    }

# draft
shell_reveal_gone = { $name } non è presente

# draft
shell_reveal_not_here = Skwir non segue alcun collegamento verso un’altra macchina o un’unità non ancora montata

# draft
shell_text_size = { $part }: { $size }

# draft
shell_unknown_view = vista sconosciuta `{ $view }`

# draft
shortcuts_all = Tutte le scorciatoie…

# draft
shortcuts_close = Chiudi

# draft
shortcuts_continued = { $heading }, continua

# draft
shortcuts_elsewhere = Altrove

# draft
shortcuts_filter = Filtra per azione o tasti

# draft
shortcuts_none = Nessuna scorciatoia corrisponde a { $query }.

# draft
shortcuts_tip = Suggerimento: premi { $keys } per { $action }. F1 elenca i tasti per dove ti trovi.

# draft
shortcuts_title = Scorciatoie qui

# draft
sidebar_eject = Espelli { FORM($place, case: "definite") }

# draft
sidebar_fold = Comprimi

# draft
sidebar_folders_fold_all = Comprimi tutto

# draft
sidebar_folders_follow = Espandi fino alla cartella mostrata

# draft
sidebar_folders_in_section = In una sezione a sé

# draft
sidebar_folders_not_shown = Disattivato

# draft
sidebar_folders_under_places = Sotto ogni posizione

# draft
sidebar_folders_way = Albero delle cartelle

# draft
sidebar_hid = Hai nascosto { FORM($place, case: "definite") } dalla barra laterale

# draft
sidebar_hid_undo = Annulla

# draft
sidebar_kept_by_owner = La posizione { $place } è conservata nella barra laterale dal suo proprietario: è il suo menu a organizzarla

# draft
sidebar_move_down = Sposta giù

# draft
sidebar_move_up = Sposta su

# draft
sidebar_name = Barra laterale

# draft
sidebar_place_gone = Quella posizione non è più nella barra laterale

# draft
sidebar_rename_accept = Rinomina

# draft
sidebar_rename_placeholder = Nome (vuoto: { $own })

# draft
sidebar_rename_title = Rinomina { FORM($place, case: "definite") } nella barra laterale

# draft
sidebar_reset_section = Ripristina { $section }

# draft
sidebar_reset_sections = Ripristina le sezioni

# draft
sidebar_root_home = Cartella personale
    .gender = feminine
    .definite = la Cartella personale
    .di = della Cartella personale
    .in = nella Cartella personale
    .da = dalla Cartella personale

# draft
sidebar_show_folders = Albero delle cartelle

# draft
sidebar_space = { $free } liberi su { $total }

# draft
sidebar_tag_tip = { $tag } · Maiusc+clic: solo ciò che ha anche questa · Alt+clic: in questa cartella

# draft
sidebar_unfold = Espandi

# draft
sizes_code = Testo del codice

# draft
sizes_files = Testo dei file

# draft
sizes_interface = Dimensione del testo

# draft
sizes_reading = Testo di lettura

# draft
sizes_step = { $step }%

# draft
status_and = { $said }, { $fact }

# draft
status_as_of = indice aggiornato a { $when }

# draft
status_as_of_index = secondo { $index }

# draft
status_as_of_index_tip = Ha risposto { $index }, di cui non si conosce l’ultimo aggiornamento: ciò che è stato creato, rinominato o rimosso da allora non è in questa risposta.

# draft
status_as_of_tip = Ha risposto { $index }, aggiornato l’ultima volta { $when }: ciò che è stato creato, rinominato o rimosso da allora non è in questa risposta.

# draft
status_checked = indice verificato { $when }

# draft
status_checked_tip = Ha risposto { $index }, che ha confrontato ciò che sapeva con le cartelle il { $when }.

# draft
status_copied = { $count ->
        [one] { $count } elemento copiato
       *[other] { $count } elementi copiati
    }

# draft
status_cut = { $count ->
        [one] { $count } elemento tagliato
       *[other] { $count } elementi tagliati
    }

# draft
status_excluded = { $count ->
        [one] { $count } escluso
       *[other] { $count } esclusi
    }

# draft
status_excluded_tip = I file e le cartelle che le tue esclusioni lasciano fuori (Impostazioni › Esclusioni) sono stati saltati: excluded:yes li cerca comunque

# draft
status_folded = { $count ->
        [one] { $count } ripiegato
       *[other] { $count } ripiegati
    }

# draft
status_folded_tip = File nei gruppi ripiegati: lo chevron di un’intestazione, o Destra su di essa, riapre il suo gruppo

# draft
status_items = { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
status_items_weigh = { $items } · { $size }

# draft
status_left_out_of_index = esclusa da { $index }

# draft
status_left_out_of_index_tip = Ha risposto { $index }, che esclude questa cartella: ciò che non ha letto non è in questa risposta.

# draft
status_live = indice in tempo reale

# draft
status_live_tip = Ha risposto { $index }, che segue ogni modifica: questa risposta mostra i file come sono ora.

# draft
status_loading = Caricamento…

# draft
status_loading_items = Caricamento… { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
status_looking = { $items } · Ricerca nelle cartelle…

# draft
status_more_may_match = altri potrebbero corrispondere

# draft
status_more_may_match_gone_tip = { $count ->
        [one] È stato esaminato solo { $count } file, il più vicino per significato, prima che { $index } smettesse di rispondere, e i file oltre questo potrebbero corrispondere anch’essi al resto della ricerca.
       *[other] Sono stati esaminati solo i { $count } file più vicini per significato prima che { $index } smettesse di rispondere, e i file oltre questi potrebbero corrispondere anch’essi al resto della ricerca.
    }

# draft
status_more_may_match_tip = { $count ->
        [one] È stato esaminato solo { $count } file, il più vicino per significato, e i file oltre questo potrebbero corrispondere anch’essi al resto della ricerca: cerca in una cartella più piccola, o descrivi con altre parole ciò che cerchi, per trovarli.
       *[other] Sono stati esaminati solo i { $count } file più vicini per significato, e i file oltre questi potrebbero corrispondere anch’essi al resto della ricerca: cerca in una cartella più piccola, o descrivi con altre parole ciò che cerchi, per trovarli.
    }

# draft
status_no_index = senza indice

# draft
status_not_covered = letta in parte da { $index }

# draft
status_not_covered_tip = Ha risposto { $index }, che non ha letto tutta questa cartella: ciò che non ha letto non è in questa risposta.

# draft
status_not_read_yet = non ancora letta da { $index }

# draft
status_not_read_yet_tip = Ha risposto { $index }, che non ha ancora letto questa cartella: ciò che non ha letto non è in questa risposta.

# draft
status_nothing_to_paste = Niente da incollare

# draft
status_open_setting = Apri impostazione

# draft
status_pending_keys_tip = Incolla con { $keys }. Fai clic per dimenticare.

# draft
status_pending_tip = Fai clic per dimenticare.

# draft
status_proposals = { $plans ->
        [one] { $plans } proposta da esaminare
       *[other] { $plans } proposte da esaminare
    }

# draft
status_proposals_questions = { $plans ->
        [one] { $plans } proposta
       *[other] { $plans } proposte
    } da esaminare · { $questions ->
        [one] { $questions } domanda
       *[other] { $questions } domande
    }

# draft
status_questions = { $questions ->
        [one] { $questions } domanda
       *[other] { $questions } domande
    }

# draft
status_reading = { $items } · Lettura…

# draft
status_reading_files = { $items } · Lettura di { $count ->
        [one] { $count } file
       *[other] { $count } file
    }…

# draft
status_reading_order = { $items } · Lettura… { $read } di { $asked }

# draft
status_results = { $count ->
        [one] { $count } risultato
       *[other] { $count } risultati
    }

# draft
status_searching = Ricerca… { $count ->
        [one] { $count } risultato
       *[other] { $count } risultati
    }

# draft
status_selected = { $count ->
        [one] { $count } selezionato
       *[other] { $count } selezionati
    }

# draft
status_selected_weigh = { $count ->
        [one] { $count } selezionato
       *[other] { $count } selezionati
    } · { $size }

# draft
status_shown_of = { $count ->
        [one] { $count }
       *[other] { $count }
    } di { $total ->
        [one] { $total } elemento
       *[other] { $total } elementi
    }

# draft
status_sweep_deselecting = Deselezione al passaggio del cursore

# draft
status_sweep_deselecting_keys = Deselezione al passaggio del cursore · { $keys } per interrompere

# draft
status_sweep_selecting = Selezione al passaggio del cursore

# draft
status_sweep_selecting_keys = Selezione al passaggio del cursore · { $keys } per interrompere

# draft
status_tally = { $what }: { $count }

# draft
status_unread = { $count ->
        [one] { $count } file non letto
       *[other] { $count } file non letti
    }

# draft
status_unread_tip = File di questa posizione che l’indice dei contenuti non è riuscito a leggere, più grandi della dimensione massima dei file letti (Impostazioni › Indice) o la cui lettura non è riuscita: questa ricerca non vi ha guardato dentro. Una volta pieno l’indice, nemmeno i file per cui non ha più spazio vengono letti.

# draft
style_own = Quelli di Skwir

# draft
suggestions_place_filtered = { $location } · { $filter }

# draft
suggestions_switch_tab = Passa alla scheda

# draft
tabs_close = Chiudi scheda

# draft
tabs_new = Nuova scheda

# draft
tabs_split = { $first } e { $second }

# draft
tabs_split_many = { $places }

# draft
tabs_strip = Schede

# draft
tag_editor_add = Aggiungi { $tag }

# draft
tag_editor_add_named = Aggiungi { $tags }

# draft
tag_editor_add_several = Aggiungi { $tags }

# draft
tag_editor_added = aggiunta

# draft
tag_editor_apply = Applica

# draft
tag_editor_apply_tip = Applica ({ $keys })

# draft
tag_editor_cancel = Annulla

# draft
tag_editor_color_automatic = Automatico

# draft
tag_editor_enter_applies = Invio su un campo vuoto applica

# draft
tag_editor_list = Etichette

# draft
tag_editor_more = +{ $count }

# draft
tag_editor_name = Editor di etichette

# draft
tag_editor_no_tags = nessuna etichetta

# draft
tag_editor_none_yet = Ancora nessuna etichetta: scrivine una e premi Invio

# draft
tag_editor_on_some = { $count ->
        [one] in { $count } su { $items }
       *[other] in { $count } su { $items }
    }

# draft
tag_editor_placeholder = Filtra, o scrivi una nuova etichetta

# draft
tag_editor_removed = rimossa

# draft
tag_editor_said_tagged = con etichette { $tags }

# draft
tag_editor_said_tagged_rated = con etichette { $tags }; { $stars }

# draft
tag_editor_stars = { $halves ->
        [1] ½ stella
        [3] 1½ stelle
        [5] 2½ stelle
        [7] 3½ stelle
        [9] 4½ stelle
       *[other] { $stars ->
            [one] { $stars } stella
           *[other] { $stars } stelle
        }
    }

# draft
tag_editor_tags_off = le etichette sono disattivate: attiva il plugin Etichette in Impostazioni

# draft
tag_editor_title = { $count ->
        [1] Etichette di { $name }
       *[other] Etichette di { $count } elementi
    }

# draft
tag_editor_unreadable = etichette illeggibili

# draft
tags_strip_more_named = { $tags }

# draft
terminal_did_not_start = Il terminale non si è avviato: { $error }

# draft
terminal_name = Terminale

# draft
terminal_no_link = Nessun collegamento sullo schermo del terminale

# draft
terminal_no_such_label = Nessun collegamento ha quell’etichetta

# draft
terminal_nothing_selected = Non c’è niente di selezionato

# draft
terminal_open_first = Apri prima il terminale

# draft
terminal_open_first_keys = Apri prima il terminale ({ $keys })

# draft
terminal_open_plugins = Apri plugin

# draft
terminal_plugin_off = Il terminale è un plugin ed è disattivato

# draft
text_copied_first = Copiati i primi { $size }

# draft
text_no_line = Il file non ha la riga { $line }

# draft
text_no_match = Nessuna corrispondenza nel file

# draft
text_no_match_yet = Nessuna corrispondenza in ciò che è stato contato finora

# draft
timeline_bucket = { $bucket ->
        [day] giorno
        [week] settimana
        [month] mese
       *[year] anno
    }

# draft
timeline_bucket_tip = Una barra per ogni { $bucket ->
        [day] giorno
        [week] settimana
        [month] mese
       *[year] anno
    }

# draft
timeline_bucket_tip_windowed = Una barra per ogni { $bucket ->
        [day] giorno
        [week] settimana
        [month] mese
       *[year] anno
    }: troppe per la striscia, mostrate una parte alla volta che la rotellina e le frecce spostano

# draft
timeline_by_files = file

# draft
timeline_by_files_tip = Barre alte quanto il loro numero di file

# draft
timeline_by_size = dimensione

# draft
timeline_by_size_tip = Barre alte quanto la dimensione dei loro file

# draft
timeline_counting = conteggio…

# draft
timeline_date_accessed = ultimo accesso

# draft
timeline_date_created = creazione

# draft
timeline_date_modified = modifica

# draft
timeline_date_taken = scatto

# draft
timeline_date_tip = Quale data contano le barre

# draft
timeline_dated = { $count ->
        [one] { $count } con data
       *[other] { $count } con data
    }

# draft
timeline_days = { $first } → { $last }

# draft
timeline_earlier_files = { $count ->
        [one] { $count } file precedente
       *[other] { $count } file precedenti
    }

# draft
timeline_far_outside = { $count ->
        [one] { $count } molto fuori intervallo
       *[other] { $count } molto fuori intervallo
    }

# draft
timeline_holds = { $count ->
        [one] { $count } file
       *[other] { $count } file
    }, { $size }

# draft
timeline_holds_selected = { $count ->
        [one] { $count } file
       *[other] { $count } file
    }, { $size }, { $selected ->
        [one] { $selected } selezionato
       *[other] { $selected } selezionati
    }

# draft
timeline_how = fai clic o trascina sulle barre per elencarne i file

# draft
timeline_later_files = { $count ->
        [one] { $count } file successivo
       *[other] { $count } file successivi
    }

# draft
timeline_no_data = nessun dato

# draft
timeline_pan_earlier = { $bucket ->
        [day] Giorni precedenti
        [week] Settimane precedenti
        [month] Mesi precedenti
       *[year] Anni precedenti
    }

# draft
timeline_pan_later = { $bucket ->
        [day] Giorni successivi
        [week] Settimane successive
        [month] Mesi successivi
       *[year] Anni successivi
    }

# draft
timeline_said = { $date } per { $bucket ->
        [day] giorno
        [week] settimana
        [month] mese
       *[year] anno
    }, { $info }. Sinistra e Destra passano da una barra all’altra, Maiusc estende, Invio elenca i file

# draft
timeline_selected = { $count ->
        [one] { $count } selezionato
       *[other] { $count } selezionati
    }

# draft
timeline_short_count = { $power ->
        [3] { $n }k
        [6] { $n } Mln
        [9] { $n } Mld
        [12] { $n } Bln
       *[other] { $n }×10^{ $power }
    }

# draft
timeline_subtree = sottocartelle

# draft
timeline_subtree_tip = Conta anche i file delle cartelle contenute

# draft
timeline_title = Linea temporale

# draft
timeline_undated = { $count ->
        [one] { $count } senza data
       *[other] { $count } senza data
    }

# draft
timeline_week_of = Settimana del { $date }

# draft
timeline_when_created = Data di creazione

# draft
timeline_when_modified = Data di modifica

# draft
timeline_when_opened = Ultima apertura

# draft
timeline_when_taken = Data di scatto (immagini e video)

# draft
title_bar_automatic = Automatica

# draft
title_bar_close = Chiudi finestra

# draft
title_bar_compact = Compatta

# draft
title_bar_maximize = Ingrandisci finestra

# draft
title_bar_minimize = Riduci a icona la finestra

# draft
title_bar_refused = Qui il desktop mantiene la propria cornice attorno alle finestre, qualunque cosa chieda Skwir: Compatta e Nella riga superiore disegnano la barra di Skwir al suo interno, con angoli, ombra e bordi del desktop. Se il desktop disegna anche una barra del titolo, scegli Automatica.

# draft
title_bar_restore = Ripristina finestra

# draft
title_bar_system = Di sistema

# draft
title_bar_top_row = Nella riga superiore

# draft
title_bar_unsupported = Il window manager mantiene la propria barra del titolo: nessun compositor è in esecuzione, oppure non può lasciare la cornice a Skwir

# draft
title_bar_window_title = { $place } — skwir

# draft
toast_already_as_asked = { $name } era già come richiesto

# draft
toast_already_done = { $title }: già fatto

# draft
toast_already_gone = { $count ->
        [1] { $name } era già sparito
       *[other] { $count } elementi erano già spariti
    }

# draft
toast_already_in = { $count ->
        [1] { $name } era già in { $folder }
       *[other] { $count } elementi erano già in { $folder }
    }

# draft
toast_already_named = { $count ->
        [1] { $name } si chiamava già { $to }
       *[other] { $count } elementi avevano già i loro nomi
    }

# draft
toast_already_restored = { $count ->
        [1] { $name } era già stato ripristinato
       *[other] { $count } elementi erano già stati ripristinati
    }

# draft
toast_already_swapped = { $first } e { $second } erano già scambiati

# draft
toast_already_there = { $name } era già presente

# draft
toast_already_undone = Già annullato: { $title }

# draft
toast_also_as_asked = { $name } era già come richiesto

# draft
toast_also_done = { $count ->
        [one] { $count } era già fatto
       *[other] { $count } erano già fatti
    }

# draft
toast_also_gone = { $count ->
        [1] { $name } era già sparito
       *[other] { $count } erano già spariti
    }

# draft
toast_also_link_there = { $count ->
        [1] un collegamento a { $name } era già presente
       *[other] { $count } erano già presenti
    }

# draft
toast_also_made_there = { $name } era già presente

# draft
toast_also_named = { $count ->
        [1] { $name } si chiamava già { $to }
       *[other] { $count } avevano già i loro nomi
    }

# draft
toast_also_restored = { $count ->
        [1] { $name } era già stato ripristinato
       *[other] { $count } erano già stati ripristinati
    }

# draft
toast_also_swapped = { $first } e { $second } erano già scambiati

# draft
toast_also_there = { $count ->
        [1] { $name } era già presente
       *[other] { $count } erano già presenti
    }

# draft
toast_also_undone = una parte era già stata annullata

# draft
toast_bar_bytes = { $done } di { $whole }

# draft
toast_bar_items = { $finished ->
        [one] { $finished } di { $count ->
            [one] { $count } elemento
           *[other] { $count } elementi
        }
       *[other] { $finished } di { $count ->
            [one] { $count } elemento
           *[other] { $count } elementi
        }
    }

# draft
toast_bar_items_bytes = { $finished ->
        [one] { $finished } di { $count ->
            [one] { $count } elemento
           *[other] { $count } elementi
        }
       *[other] { $finished } di { $count ->
            [one] { $count } elemento
           *[other] { $count } elementi
        }
    } · { $done } di { $whole }

# draft
toast_bar_items_moved = { $finished ->
        [one] { $finished } di { $count ->
            [one] { $count } elemento
           *[other] { $count } elementi
        }
       *[other] { $finished } di { $count ->
            [one] { $count } elemento
           *[other] { $count } elementi
        }
    } · { $done }

# draft
toast_cancelled_after = Annullato. { $done }

# draft
toast_cancelled_before = { $title }: annullato prima di fare qualsiasi cosa

# draft
toast_close = Chiudi

# draft
toast_copied = { $count ->
        [1] { $name } copiato in { $folder }
       *[other] { $count } elementi copiati in { $folder }
    }

# draft
toast_copy_failed = Impossibile copiare { $name } in { $folder }: { $why }

# draft
toast_could_not = Operazione non riuscita ({ $what }): { $why }

# draft
toast_create_failed = Impossibile creare { $name }: { $why }

# draft
toast_create_folder_failed = Impossibile creare la cartella { $name }: { $why }

# draft
toast_created = { $name } creato

# draft
toast_created_folder = Cartella { $name } creata

# draft
toast_delete_failed = Impossibile eliminare { $name }: { $why }

# draft
toast_deleted = { $count ->
        [1] { $name } eliminato definitivamente
       *[other] { $count } elementi eliminati definitivamente
    }

# draft
toast_deleted_kept = { $count ->
        [1] { $name } eliminato (in { $trash })
       *[other] { $count } elementi eliminati (in { $trash })
    }

# draft
toast_done_and_found = { $done }; { $found }

# draft
toast_done_items = { $title } ({ $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    })

# draft
toast_done_then_said = { $done }. { $said }

# draft
toast_failed = { $title }: { $error }

# draft
toast_folder_already_there = La cartella { $name } era già presente

# draft
toast_goes_on = { $said }. Proseguirà da sola quando il server risponderà di nuovo

# draft
toast_joined = { $said }. { $then }

# draft
toast_link_already_in = { $count ->
        [1] Un collegamento a { $name } era già in { $folder }
       *[other] { $count } collegamenti erano già in { $folder }
    }

# draft
toast_link_failed = Impossibile creare un collegamento a { $name } in { $folder }: { $why }

# draft
toast_linked = { $count ->
        [1] Creato un collegamento a { $name } in { $folder }
       *[other] Creati { $count } collegamenti in { $folder }
    }

# draft
toast_move_failed = Impossibile spostare { $name } in { $folder }: { $why }

# draft
toast_move_not_ended = Impossibile completare lo spostamento di { $name }: { $why }

# draft
toast_moved = { $count ->
        [1] { $name } spostato in { $folder }
       *[other] { $count } elementi spostati in { $folder }
    }

# draft
toast_moved_in = { $done } ({ $size } in { $took })

# draft
toast_moved_where_pasted = { $count ->
        [1] { $name } spostato dove è stato incollato
       *[other] { $count } elementi spostati dove sono stati incollati
    }

# draft
toast_nothing_to_do = { $title }: niente da fare

# draft
toast_pace = { $speed } · { $left }

# draft
toast_pace_then_sent = { $speed } · poi inviato al server

# draft
toast_quit = { $what } { $how }

# draft
toast_quit_about_to_begin = Una modifica sta per iniziare.

# draft
toast_quit_how = { $running ->
        [1] { $waiting ->
            [0] Skwir può completarla senza la sua finestra, poi chiudersi. Oppure interrompi ora: ciò che è stato completato resta, ciò che era a metà viene annullato.
            [one] Skwir può completarla, e l’{ $waiting } operazione in attesa dopo di essa, senza la sua finestra, poi chiudersi. Oppure interrompi ora: ciò che è stato completato resta, ciò che era a metà viene annullato.
           *[other] Skwir può completarla, e le { $waiting } operazioni in attesa dopo di essa, senza la sua finestra, poi chiudersi. Oppure interrompi ora: ciò che è stato completato resta, ciò che era a metà viene annullato.
        }
       *[other] { $waiting ->
            [0] Skwir può completarle senza la loro finestra, poi chiudersi. Oppure interrompi ora: ciò che è stato completato resta, ciò che era a metà viene annullato.
            [one] Skwir può completarle, e l’{ $waiting } operazione in attesa dopo di esse, senza la loro finestra, poi chiudersi. Oppure interrompi ora: ciò che è stato completato resta, ciò che era a metà viene annullato.
           *[other] Skwir può completarle, e le { $waiting } operazioni in attesa dopo di esse, senza la loro finestra, poi chiudersi. Oppure interrompi ora: ciò che è stato completato resta, ciò che era a metà viene annullato.
        }
    }

# draft
toast_quit_paused = { $title } è in pausa.

# draft
toast_quit_paused_beside = { $title } è in pausa, e { $count ->
        [one] { $count } altra operazione è in corso
       *[other] { $count } altre operazioni sono in corso
    } insieme.

# draft
toast_quit_running = { $title } è ancora in corso.

# draft
toast_quit_running_beside = { $title } è ancora in corso, e { $count ->
        [one] { $count } altra operazione è in corso
       *[other] { $count } altre operazioni sono in corso
    } insieme.

# draft
toast_redo = Ripeti

# draft
toast_rename_failed = Impossibile rinominare { $name } in { $to }: { $why }

# draft
toast_renamed = { $count ->
        [1] { $name } rinominato in { $to }
       *[other] { $count } elementi rinominati
    }

# draft
toast_restore_failed = Impossibile ripristinare { $name }: { $why }

# draft
toast_restored = { $count ->
        [1] { $name } ripristinato
       *[other] { $count } elementi ripristinati
    }

# draft
toast_retry = Riprova

# draft
toast_said_then = { $said }. { $then }

# draft
toast_sending = { $count ->
        [0] invio al server
        [one] invio di { $count } file al server
       *[other] invio di { $count } file al server
    }

# draft
toast_sending_opening = { $count ->
        [0] Invio al server
        [one] Invio di { $count } file al server
       *[other] Invio di { $count } file al server
    }

# draft
toast_show = Mostra

# draft
toast_starts = Parte

# draft
toast_starts_after = parte

# draft
toast_then_sent = poi inviato al server

# draft
toast_then_stopped = { $done }, poi interrotto: { $error }

# draft
toast_trash_failed = Impossibile spostare { $name } nel cestino: { $why }

# draft
toast_trashed = { $count ->
        [1] { $name } spostato nel cestino
       *[other] { $count } elementi spostati nel cestino
    }

# draft
toast_undid = Annullato: { $title }

# draft
toast_undo = Annulla

# draft
toast_waits_for = Attende { $action }

# draft
toast_waits_for_after = attende { $action }

# draft
toast_waits_for_disk = Attende il disco

# draft
toast_waits_for_disk_after = attende il disco

# draft
toast_waits_for_everything = Attende ciò che è stato richiesto prima

# draft
toast_waits_for_everything_after = attende ciò che è stato richiesto prima

# draft
toast_waits_for_room = { $count ->
        [one] Attende la fine di { $count } azione in esecuzione
       *[other] Attende la fine di una delle { $count } azioni in esecuzione
    }

# draft
toast_waits_for_room_after = { $count ->
        [one] attende la fine di { $count } azione in esecuzione
       *[other] attende la fine di una delle { $count } azioni in esecuzione
    }

# draft
toast_waits_for_server = Attende il server

# draft
toast_waits_for_server_after = attende il server

# draft
toolbar_title_keys = { $title } · { $keys }

# draft
toolbar_title_value = { $title }: { $value }

# draft
typenames_block_device = Dispositivo a blocchi

# draft
typenames_broken_link = Collegamento interrotto

# draft
typenames_char_device = Dispositivo a caratteri

# draft
typenames_folder = Cartella

# draft
typenames_kind_archive = Archivio

# draft
typenames_kind_audio = Audio

# draft
typenames_kind_document = Documento

# draft
typenames_kind_folder = Cartella

# draft
typenames_kind_font = Carattere

# draft
typenames_kind_image = Immagine

# draft
typenames_kind_other = Altro

# draft
typenames_kind_presentation = Presentazione

# draft
typenames_kind_program = Programma

# draft
typenames_kind_spreadsheet = Foglio di calcolo

# draft
typenames_kind_text = Testo

# draft
typenames_kind_video = Video

# draft
typenames_pipe = Pipe

# draft
typenames_socket = Socket

# draft
ui_menu_bar_edit = Composizione

# draft
ui_menu_bar_file = File

# draft
ui_menu_bar_go = Vai

# draft
ui_menu_bar_help = Aiuto

# draft
ui_menu_bar_services = Servizi

# draft
ui_menu_bar_view = Vista

# draft
ui_menu_bar_window = Finestra

# draft
usage_age_day = un giorno

# draft
usage_age_longer = oltre

# draft
usage_age_month = un mese

# draft
usage_age_week = una settimana

# draft
usage_age_year = un anno

# draft
usage_at_least = ≥ { $said }

# draft
usage_calculating = Calcolo delle dimensioni…

# draft
usage_changed = modificato { $when }

# draft
usage_changed_within = Modificato entro

# draft
usage_clean_up_none = Niente da pulire qui

# draft
usage_clean_up_tip = Trova sotto il blocco selezionato, o la cartella misurata, ciò che può andare nel cestino: lo esamini prima che qualcosa venga spostato

# draft
usage_counted_so_far = contato finora: { $said }

# draft
usage_counting = conteggio…

# draft
usage_default_levels = Livelli predefiniti

# draft
usage_default_levels_tip = Livelli predefiniti

# draft
usage_delete_keys = { $keys } elimina definitivamente

# draft
usage_detail = { $said }

# draft
usage_detail_cache = { $said } · cache

# draft
usage_detail_trash = { $said } · cestino

# draft
usage_fewer_levels = Meno livelli

# draft
usage_fewer_levels_tip = Meno livelli (o Ctrl e rotellina)

# draft
usage_freed = { $size } liberati se eliminato

# draft
usage_go_there = doppio clic per andarci

# draft
usage_hidden_items = { $count ->
        [one] { $count } elemento nascosto
       *[other] { $count } elementi nascosti
    }

# draft
usage_how = Clic per selezionare · doppio clic per aprire · Ctrl e rotellina per più o meno livelli

# draft
usage_in_cache = in una cache, che il suo programma ricrea quando serve

# draft
usage_in_trash = nel Cestino: svuotarlo libera questo spazio

# draft
usage_incomplete = incompleto

# draft
usage_is_cache = una cache, che il suo programma ricrea quando serve

# draft
usage_kind_share = { $kind } { $share }

# draft
usage_legend_kind = { $kind } { $size }

# draft
usage_levels = { $count ->
        [one] { $count } livello
       *[other] { $count } livelli
    }

# draft
usage_mode_age = Età

# draft
usage_mode_age_tip = Blocchi colorati in base a quando sono stati modificati per l’ultima volta

# draft
usage_mode_files = File

# draft
usage_mode_files_tip = Blocchi grandi quanto i file che contengono

# draft
usage_mode_size = Dimensione

# draft
usage_mode_size_tip = Blocchi grandi quanto lo spazio che occupano

# draft
usage_mode_types = Tipi

# draft
usage_mode_types_tip = Blocchi colorati in base al genere di file che li riempiono

# draft
usage_more_levels = Più livelli

# draft
usage_more_levels_tip = Più livelli (o Ctrl e rotellina)

# draft
usage_one_of_names = { $count ->
       *[other] uno dei { $count } nomi del suo file
    }

# draft
usage_other_files = Altri file

# draft
usage_other_items = { $count ->
        [one] { $count } altro elemento
       *[other] { $count } altri elementi
    }

# draft
usage_recalculate = Ricalcola dimensioni

# draft
usage_reclaimable = { $size } in cache e nel Cestino

# draft
usage_scanning = Scansione…

# draft
usage_scanning_read = Scansione… { $count ->
        [one] { $count } cartella letta
       *[other] { $count } cartelle lette
    }

# draft
usage_see_all = doppio clic per vedere tutti gli elementi in Elenco

# draft
usage_share = { $percent }%

# draft
usage_share_below = <{ $percent }%

# draft
usage_share_of = { $share } di { $folder }

# draft
usage_share_of_files = { $share } dei file in { $folder }

# draft
usage_show_hidden = doppio clic per mostrare i file nascosti

# draft
usage_sizes = { $size } · { $alloc } su disco

# draft
usage_smaller_items = { $count ->
        [one] { $count } elemento più piccolo
       *[other] { $count } elementi più piccoli
    }

# draft
usage_striped = I blocchi a strisce sono ancora in conteggio · le proporzioni cambieranno all’arrivo delle dimensioni

# draft
usage_summary_counted = Contato finora: { $size }

# draft
usage_summary_reclaimable = { $size } in cache e nel Cestino

# draft
usage_trash_frees_nothing = Spostare nel Cestino non libera spazio finché non viene svuotato

# draft
usage_trash_keys_frees_nothing = { $keys } sposta nel Cestino, che non libera spazio finché non viene svuotato

# draft
usage_unavailable = Occupazione è disponibile per le cartelle del filesystem

# draft
usage_updating = aggiornamento…

# draft
usage_within = { $what } in { $trail }

# draft
viewer_reveal_failed = Skwir non si è avviato: { $error }

# draft
viewer_size_setting = Le dimensioni dell’ultima finestra che mostrava un file (skwir view)

# draft
views_arriving_copying = copia in corso

# draft
views_arriving_from = Da { $folder }

# draft
views_arriving_paused = in pausa

# draft
views_arriving_said_at = in arrivo, { $percent }

# draft
views_arriving_said_copying = in arrivo, copia in corso

# draft
views_arriving_said_paused = in arrivo, in pausa al { $percent }

# draft
views_arriving_said_starting = in arrivo, in avvio

# draft
views_arriving_said_waiting = in arrivo, in attesa

# draft
views_arriving_starting = in avvio

# draft
views_arriving_tip_copying = copia in corso insieme agli altri

# draft
views_arriving_tip_landed = a posto

# draft
views_arriving_tip_paused = in pausa

# draft
views_arriving_tip_starting = in preparazione

# draft
views_arriving_tip_waits = attende il suo turno

# draft
views_arriving_waiting = in attesa

# draft
views_board = Bacheca

# draft
views_board_more_groups = { $count ->
        [one] { $count } altro gruppo
       *[other] { $count } altri gruppi
    }

# draft
views_columns = Colonne

# draft
views_entry_cut = tagliato

# draft
views_entry_described = { $group }; { $said }

# draft
views_entry_hidden = nascosto

# draft
views_entry_marks = { $marks }

# draft
views_entry_only_leads = porta a ciò che il filtro mantiene

# draft
views_entry_read = letto fino a pagina { $page } di { $pages }

# draft
views_entry_untaken = non selezionabile qui

# draft
views_entry_vcs_changed = modificato

# draft
views_entry_vcs_conflict = in conflitto

# draft
views_entry_vcs_holds_changes = contiene modifiche

# draft
views_entry_vcs_holds_conflict = contiene un conflitto

# draft
views_entry_vcs_holds_new = contiene nuovi file

# draft
views_entry_vcs_holds_staged = contiene modifiche in stage

# draft
views_entry_vcs_new = nuovo

# draft
views_entry_vcs_staged = in stage

# draft
views_entry_writing = in scrittura

# draft
views_grid = Griglia

# draft
views_group_arriving = in arrivo

# draft
views_group_said = { $group }, { $count ->
        [one] { $count } elemento
       *[other] { $count } elementi
    }

# draft
views_group_said_arriving = { $group }, in arrivo

# draft
views_group_unknown = Sconosciuto

# draft
views_list = Elenco

# draft
views_tree = Albero

# draft
views_writing = in scrittura

# draft
window_tag_chooser = Selettore di file

# draft
window_tag_main = Finestra principale

# draft
window_tag_viewer = Visualizzatore di file

# draft
work_told_asks = Skwir ha bisogno di una risposta

# draft
work_told_asks_body = Un’operazione attende la tua risposta: apri Skwir per darla.

# draft
work_told_finished = { $count ->
        [1] Completata
       *[other] { $count } operazioni completate
    }

# draft
work_told_finished_stopped = { $finished ->
        [one] { $finished } operazione completata
       *[other] { $finished } operazioni completate
    }, { $stopped ->
        [one] { $stopped } interrotta
       *[other] { $stopped } interrotte
    }

# draft
work_told_stopped = { $count ->
        [1] Interrotta
       *[other] { $count } operazioni interrotte
    }

# draft
work_told_waits_for_server = In attesa del server

# draft
work_why_actions = { $count ->
        [one] { $count } operazione in corso
       *[other] { $count } operazioni in corso
    }

# draft
work_why_under_way = Operazioni in corso

# draft
inspector_picture_copy = Copia immagine

# draft
inspector_picture_copy_source = Copia sorgente

# draft
inspector_picture_open = Apri da solo

# draft
inspector_picture_save_png = Salva come PNG

# draft
inspector_picture_save_svg = Salva come SVG

# draft
inspector_picture_show_diagram = Mostra diagramma

# draft
inspector_picture_show_source = Mostra sorgente

# draft
inspector_the_source = la sorgente del diagramma

# draft
preview_copied_diagram = Diagramma copiato come immagine

# draft
preview_diagram_name = Diagramma { $number }

# draft
preview_save_diagram = Salva il diagramma

# draft
preview_diagram_said = Diagramma

# draft
inspector_no_menu = Nulla di visibile ha un menu

# draft
inspector_choose_commit = Scegli un commit per aprirne il menu

# draft
inspector_no_menu_label = Nulla ha questa etichetta

# draft
commands_key_inspect_menus = Apri un menu di ciò che è mostrato

# draft
palette_inspect_menus = Anteprima: apri un menu…

# draft
commands_forget_remembered = Dimentica una password ricordata

# draft
commands_forget_remembered_description = Il pulsante Dimentica dell’elenco delle password ricordate, premuto due volte: rimuove dal portachiavi la password del record `id`. Solo per l’utente.

# draft
commands_remembered = Password ricordate

# draft
commands_remembered_description = Le password che Skwir conserva nel portachiavi perché l’utente gli ha chiesto di ricordarle, con i nomi che il portachiavi dà loro, raggruppate per ciò che aprono; mai una password. A un agente vengono detti i loro identificativi e gruppi, non i nomi

# draft
commands_unlock_keyring = Sblocca il portachiavi

# draft
commands_unlock_keyring_description = Sblocca il portachiavi del desktop nella sua finestra, per elencare le password che Skwir vi conserva. Solo per l’utente.

# draft
records_forget = Dimentica

# draft
records_forget_confirm = Fai di nuovo clic per dimenticare

# draft
remembered_column_detail = Nota

# draft
remembered_column_name = Nome

# draft
remembered_description = Le password che Skwir conserva nel tuo portachiavi perché gli hai chiesto di ricordarle: di dischi e immagini disco cifrati, casseforti e server.

# draft
remembered_description_more = Dimentica ne rimuove una dal portachiavi, e Skwir non può recuperarla: ti verrà chiesta la prossima volta che servirà. Chiunque possa aprire il tuo portachiavi può leggere ciò che conserva.

# draft
remembered_keyring = Portachiavi

# draft
remembered_locked = Il tuo portachiavi è bloccato: sbloccalo per vedere le password che Skwir vi conserva.

# draft
remembered_not_forgotten = La password non è stata dimenticata: { $error }

# draft
remembered_not_in_keyring = Non è più nel tuo portachiavi

# draft
remembered_not_unlocked = Il portachiavi non è stato sbloccato: { $error }

# draft
remembered_note = Gli agenti possono chiedere di dimenticarne una: rispondi a ogni richiesta nella finestra. Una password conservata da un altro programma (una ricordata da Nautilus) non è elencata, e Skwir non la dimentica mai.

# draft
remembered_reading = Lettura del portachiavi…

# draft
remembered_title = Password ricordate

# draft
remembered_unlock = Sblocca il portachiavi

# draft
remembered_unnamed = Senza nome

# draft
remembered_unread = Il tuo portachiavi non ha risposto: { $error }

# draft
review_forget = Dimentica

# draft
review_forget_asks = Nulla viene dimenticato finché non rispondi.

# draft
review_forget_cancelled = Annullato: nulla è stato dimenticato

# draft
review_forget_hint = Invio la dimentica, Esc annulla

# draft
review_forget_stopped_waiting = Ha smesso di attendere: nulla è stato dimenticato

# draft
games_view_all = Tutti i giochi

# draft
games_view_all_launchers = Tutti

# draft
games_view_history = Ultima partita: { $when } · Tempo di gioco: { $time }

# draft
games_view_history_time = Tempo di gioco: { $time }

# draft
games_view_history_when = Ultima partita: { $when }

# draft
games_view_launcher_tip = Scegli di chi mostrare i giochi

# draft
games_view_not_played = Mai giocato

# draft
games_view_play = Gioca

# draft
games_view_play_name = Gioca a { $name }

# draft
games_view_recent = Giocati di recente

# draft
games_view_said = { $launcher }. { $history }

# draft
games_view_size = { $size }

# draft
games_view_sort = Ordina i giochi

# draft
games_view_when = { $when }

# draft
properties_last_played = Ultima partita

# draft
properties_launcher = Launcher

# draft
properties_play_time = Tempo di gioco

# draft
review_apply_for_good_hint = Invio applica, e Annulla non ripristina tutto; Esc scarta

# draft
review_step_said_more = { $step }. { $more }
