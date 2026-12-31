# Italian catalog of skwir-plugin-applications, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
applications_archive_device = { $name } contiene { $file }, un dispositivo o una pipe: nessuna applicazione ne ha bisogno

# draft
applications_archive_encrypted = { $name } è cifrato: estrailo prima, poi installa ciò che contiene

# draft
applications_archive_no_program = { $name } non contiene applicazioni

# draft
applications_archive_too_large = { $name } contiene più di { $size }, più di quanto contenga un’applicazione

# draft
applications_archive_too_many = { $name } contiene più file di un’applicazione

# draft
applications_archive_unsafe = Estrarre { $name } non è sicuro: { $file } finirebbe fuori dalla sua cartella

# draft
applications_empty = Nessuna applicazione

# draft
applications_empty_detail = Trascina qui il file di un’applicazione per installarla. Vedi che cosa fa prima che qualcosa cambi.

# draft
applications_empty_detail_lists = Le applicazioni che installi sono elencate qui

# draft
applications_file_changed = { $name } è cambiato da quando è stato esaminato: ripeti l’installazione

# draft
applications_flatpak_gone = { $name } era già disinstallato

# draft
applications_flatpak_install = installare { $name } ({ $id }) da { $file } con flatpak

# draft
applications_flatpak_installed = { $name } installato

# draft
applications_flatpak_no_id = { $name } non è il nome di un’applicazione Flatpak

# draft
applications_flatpak_remove = disinstallare { $name } ({ $id }) con flatpak

# draft
applications_flatpak_removed = { $name } disinstallato

# draft
applications_flatpak_there = { $name } era già installato

# draft
applications_flatpak_unread = { $name } non dice che cosa installa: potrebbe essere danneggiato

# draft
applications_format_archive = Archivio

# draft
applications_gone = { $name } non c’è più

# draft
applications_in_settings = { $name } si disinstalla nelle Impostazioni di Windows, in App

# draft
applications_install = Installa applicazione

# draft
applications_install_description = Installa, solo per te, le applicazioni contenute nei file selezionati (piano): un’AppImage, un archivio o un Flatpak, su Linux. Per esaminarli non viene eseguito nulla

# draft
applications_install_into = installare { $application } in { $into }

# draft
applications_install_plan = installare { $application }

# draft
applications_install_several = installare { $count ->
        [one] { $count } applicazione
       *[other] { $count } applicazioni
    }

# draft
applications_installed_into = { $application } installato

# draft
applications_installer_silent = { $name } è stato consegnato al programma di installazione del desktop, che non ha ancora risposto

# draft
applications_kept_elsewhere = { $name } ha file dove Skwir non modifica nulla ({ $path }): usa il programma di installazione del tuo desktop

# draft
applications_kind = Applicazione

# draft
applications_left = { $name } è ancora lì ({ $path }) e resta nell’elenco delle applicazioni installate

# draft
applications_list = elencare { $name } tra le applicazioni installate

# draft
applications_list_all = Elenca le applicazioni

# draft
applications_list_all_description = Restituisce le applicazioni installate su questo computer: l’identificatore, il nome e il file di ognuna, e se si disinstalla da qui

# draft
applications_listed = { $name } elencato tra le applicazioni installate

# draft
applications_menu = Il menu di un’applicazione

# draft
applications_menu_description = Le voci del menu contestuale per le applicazioni selezionate, e Installa per un file che ne contiene una. Risponde dalla memoria

# draft
applications_menu_file = Mostra il file nella cartella

# draft
applications_menu_install = Installa…

# draft
applications_menu_open = Apri

# draft
applications_no_application = { $name } non è un’applicazione che Skwir può installare

# draft
applications_not_a_program = { $file }, in { $name }, non è un programma

# draft
applications_not_from_here = { $name } non si può ancora disinstallare da qui: è arrivato con il sistema o con uno dei suoi pacchetti, o è stato messo lì a mano

# draft
applications_not_yet = l’installazione di { $name } da qui non è ancora disponibile su { $system }: apri invece il file

# draft
applications_note_arch = { $name } è fatto per processori { $arch } e quello di questo computer è { $here }: probabilmente non si avvierà.

# draft
applications_note_download = Il file dice solo dove si trova l’applicazione: flatpak la scarica da { $host }.

# draft
applications_note_download_rest = Ciò che le serve in più, e i suoi aggiornamenti, flatpak li scarica da { $host }.

# draft
applications_note_files = { $format }, { $size } una volta installato. Lo avrai solo tu e non serve alcuna password. Annulla lo toglie di nuovo.

# draft
applications_note_flatpak_update = È già installata: al suo posto va ciò che contiene il file, e Annulla non riporta l’altra.

# draft
applications_note_given = Questo piano è stato scritto da uno script o da un agente. Un’applicazione, una volta avviata, ha i tuoi permessi: continua solo se sai di che cosa si tratta.

# draft
applications_note_opens = Dice di aprire { $kinds }: i file e i link di questi tipi si aprono con essa dove non hai scelto un’altra applicazione.

# draft
applications_note_takes_over = Questo prende il posto di { $old }, che ha un altro nome: continua solo se { $new } è il nuovo nome di { $old }.

# draft
applications_note_uninstall = Ciò che conserva nella tua cartella Home, le sue impostazioni e i tuoi documenti, resta.

# draft
applications_note_update = { $format }, { $size } una volta installato. Lo avrai solo tu e non serve alcuna password. La versione che sostituisce va nel cestino.

# draft
applications_open = Apri applicazione

# draft
applications_open_description = Avvia le applicazioni selezionate nella posizione Applicazioni, o quella indicata

# draft
applications_other_system = { $name } è per { $system }: non si può installare su { $here }

# draft
applications_plugin_description = Elenca le applicazioni di questo computer: aprine una, disinstalla ciò che è solo tuo e, su Linux, trascina lì un’AppImage, un archivio o un Flatpak per installarlo, dopo aver visto che cosa fa

# draft
applications_plugin_off = Per installare applicazioni serve l’estensione Applicazioni attiva

# draft
applications_plugin_title = Applicazioni

# draft
applications_record_changed = Nel frattempo è cambiato ciò che è installato: riprova

# draft
applications_record_held = Un altro programma sta modificando l’elenco delle applicazioni installate e non finisce: riprova

# draft
applications_record_unread = Impossibile leggere l’elenco delle applicazioni installate ({ $name })

# draft
applications_release = { $name } { $version }

# draft
applications_release_shown = { $shown } ({ $name }) { $version }

# draft
applications_release_shown_unknown = { $shown } ({ $name })

# draft
applications_release_unknown = { $name }

# draft
applications_requirement = L’installazione di applicazioni distribuite in un archivio

# draft
applications_says_other = { $name } non è ciò che dice questo piano: contiene { $application }

# draft
applications_show = Vai alle applicazioni

# draft
applications_show_description = Mostra nel riquadro le applicazioni installate su questo computer

# draft
applications_system_package = { $name } è un pacchetto del sistema, installato per tutti: questo tipo non si può ancora installare da qui

# draft
applications_task_look = Esame di { $name }

# draft
applications_task_look_several = Esame di { $count ->
        [one] { $count } file
       *[other] { $count } file
    }

# draft
applications_task_uninstall = Esame di ciò che è installato

# draft
applications_title = Applicazioni
    .gender = feminine
    .definite = Applicazioni
    .di = di Applicazioni
    .in = in Applicazioni
    .da = da Applicazioni

# draft
applications_twice = { $name } è presente due volte: installane un file alla volta

# draft
applications_uninstall = Disinstalla applicazione

# draft
applications_uninstall_description = Disinstalla le applicazioni selezionate nella posizione Applicazioni, o quella indicata (piano): ciò che è stato installato solo per te va nel cestino, o lo rimuove Flatpak. Quelle del sistema e dei suoi pacchetti restano

# draft
applications_uninstall_one = disinstallare { $name }

# draft
applications_uninstall_plan = disinstallare { $name }

# draft
applications_uninstall_several = disinstallare { $count ->
        [one] { $count } applicazione
       *[other] { $count } applicazioni
    }

# draft
applications_uninstall_verb = Disinstalla…

# draft
applications_uninstalled_one = { $name } disinstallato

# draft
applications_unknown = nessuna applicazione del genere è installata

# draft
applications_unlist = togliere { $name } dall’elenco delle applicazioni installate

# draft
applications_unlisted = { $name } tolto dall’elenco delle applicazioni installate

# draft
applications_update = sostituire { $before } con { $now } in { $into }

# draft
applications_updated = { $before } sostituito con { $now }

# draft
applications_work_folder = Una cartella in cui copiare il file

# draft
applications_note_from = Viene da { $file }.

# draft
applications_note_from_archive = Viene da { $file } e ne avvia { $program }.

# draft
applications_note_flatpak = La avrai solo tu, e non serve alcuna password. Skwir non sa quali file e collegamenti apre, né che cosa può usare del tuo computer: lo ha scelto chi l’ha creata.

# draft
applications_note_flatpak_undo = Annulla disinstalla l’applicazione. Ciò che flatpak installa per farla funzionare resta.

# draft
applications_note_flatpak_unsigned = Il file non fornisce alcuna chiave per verificare ciò che viene scaricato: continua solo se ti fidi di questi siti.

# draft
applications_flatpak_has = { $name } è già installata: flatpak la aggiorna

# draft
applications_note_leaves = Il file si trova su un’unità crittografata: una volta installata, l’applicazione è al di fuori di essa, non più protetta da essa.
