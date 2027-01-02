# Italian catalog of skwir-plugin-applications, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
applications_another_at_work = Non è stato modificato nulla: un altro programma sta installando o rimuovendo pacchetti da più di un minuto. Riprova quando avrà finito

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
applications_cannot_install = { $manager } non può installare { $name }: { $why }

# draft
applications_cannot_uninstall = { $manager } non può disinstallare { $name }: { $why }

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
applications_flatpak_has = { $name } è già installata: flatpak la aggiorna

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
applications_format_deb = Pacchetto Debian

# draft
applications_format_pacman = Pacchetto Arch Linux

# draft
applications_format_rpm = Pacchetto RPM

# draft
applications_gone = { $name } non c’è più

# draft
applications_in_settings = { $name } si disinstalla nelle Impostazioni di Windows, in App

# draft
applications_install = Installa applicazione

# draft
applications_install_description = Installa le applicazioni contenute nei file selezionati (piano), su Linux: un’AppImage, un archivio o un Flatpak solo per te, un pacchetto del sistema per tutti, con la password di un amministratore. Per esaminarli non viene eseguito nulla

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
applications_needed = { $name } non si può disinstallare: { $count ->
        [one] { $packages } ne ha bisogno
       *[other] { $packages } ne hanno bisogno
    }

# draft
applications_no_agent = Non è stato modificato nulla: nessun programma in esecuzione chiede la password di un amministratore. Quasi tutti i desktop ne avviano uno con la sessione; su Hyprland, Sway e altri simili, installa un agente polkit (hyprpolkitagent, lxqt-policykit…) e fallo avviare con la sessione

# draft
applications_no_application = { $name } non è un’applicazione che Skwir può installare

# draft
applications_no_helper = { $name } è un pacchetto del sistema: per installarlo da qui, anche Skwir deve essere installato dal pacchetto della tua distribuzione, con il suo assistente per i pacchetti

# draft
applications_no_memory = Non c’è abbastanza memoria per installare { $name }: si trova su un’unità cifrata, quindi non ne viene fatta alcuna copia su un disco

# draft
applications_no_room = Non c’è spazio sul disco del sistema per installare { $name }

# draft
applications_not_a_package = { $name } non è un nome di pacchetto

# draft
applications_not_a_program = { $file }, in { $name }, non è un programma

# draft
applications_not_allowed = Non è stato modificato nulla: non è stata data la password di un amministratore, o non era quella giusta, o questo utente non può farlo

# draft
applications_not_beside = { $name } non si può installare insieme a { $packages }: { $manager } dovrebbe rimuovere ciò che c’è per fargli posto. Disinstalla prima ciò che non vuoi più.

# draft
applications_not_from_here = { $name } non si può ancora disinstallare da qui: è arrivato con il sistema, o è stato messo lì a mano

# draft
applications_not_yet = l’installazione di { $name } da qui non è ancora disponibile su { $system }: apri invece il file

# draft
applications_note_adds = Tra le tue applicazioni si chiamerà: { $names }.

# draft
applications_note_arch = { $name } è fatto per processori { $arch } e quello di questo computer è { $here }: probabilmente non si avvierà.

# draft
applications_note_brings = { $manager } scarica e installa, o aggiorna, anche { $packages }. Annulla li lascia dove sono.

# draft
applications_note_brings_unknown = { $manager } può anche scaricare e installare, o aggiornare, ciò che gli serve. Non ha detto che cosa, né se si può installare: se non si può, non viene modificato nulla. Annulla lascia dov’è ciò che è arrivato insieme.

# draft
applications_note_brought = Il pacchetto { $package } ha portato anche { $names }: la disinstallazione riguarda tutto.

# draft
applications_note_brought_unknown = Tutto ciò che il pacchetto { $package } ha portato va via insieme, comprese altre applicazioni se ne contiene.

# draft
applications_note_download = Il file dice solo dove si trova l’applicazione: flatpak la scarica da { $host }.

# draft
applications_note_download_rest = Ciò che le serve in più, e i suoi aggiornamenti, flatpak li scarica da { $host }.

# draft
applications_note_files = { $format }, { $size } una volta installato. Lo avrai solo tu e non serve alcuna password. Annulla lo toglie di nuovo.

# draft
applications_note_flatpak = La avrai solo tu, e non serve alcuna password. Skwir non sa quali file e collegamenti apre, né che cosa può usare del tuo computer: lo ha scelto chi l’ha creata.

# draft
applications_note_flatpak_undo = Annulla disinstalla l’applicazione. Ciò che flatpak installa per farla funzionare resta.

# draft
applications_note_flatpak_unsigned = Il file non fornisce alcuna chiave per verificare ciò che viene scaricato: continua solo se ti fidi di questi siti.

# draft
applications_note_flatpak_update = È già installata: al suo posto va ciò che contiene il file, e Annulla non riporta l’altra.

# draft
applications_note_from = Viene da { $file }.

# draft
applications_note_from_archive = Viene da { $file } e ne avvia { $program }.

# draft
applications_note_given = Questo piano è stato scritto da uno script o da un agente. Un’applicazione, una volta avviata, ha i tuoi permessi: continua solo se sai di che cosa si tratta.

# draft
applications_note_leaves = Il file si trova su un’unità crittografata: una volta installata, l’applicazione è al di fuori di essa, non più protetta da essa.

# draft
applications_note_opens = Dice di aprire { $kinds }: i file e i link di questi tipi si aprono con essa dove non hai scelto un’altra applicazione.

# draft
applications_note_package = Il sistema chiede la password di un amministratore. Gli script di un pacchetto vengono eseguiti come amministratore.

# draft
applications_note_package_again = Questa versione è già installata: viene installata di nuovo, da questo file. Annulla non riporta i file che ci sono ora.

# draft
applications_note_package_older = È più vecchio di { $before }, che è installato e di cui prende il posto. Annulla non lo riporta.

# draft
applications_note_package_remove = Il sistema chiede la password di un amministratore. Annulla non lo riporta.

# draft
applications_note_package_update = Prende il posto di { $before }, e Annulla non lo riporta.

# draft
applications_note_removes = { $manager } rimuove { $packages } per fargli posto, e Annulla non riporta ciò che è stato rimosso.

# draft
applications_note_signed = Questo pacchetto è firmato da un autore di cui questo computer si fida.

# draft
applications_note_stranger = Questo pacchetto è firmato da qualcuno che questo computer non conosce: nulla qui può dire chi l’ha fatto. Continua solo se ti fidi del posto da cui l’hai preso.

# draft
applications_note_takes_over = Questo prende il posto di { $old }, che ha un altro nome: continua solo se { $new } è il nuovo nome di { $old }.

# draft
applications_note_uninstall = Ciò che conserva nella tua cartella Home, le sue impostazioni e i tuoi documenti, resta.

# draft
applications_note_unread = Aggiunge anche applicazioni che non è stato possibile leggere: non si sa come si chiamano né che cosa aprono.

# draft
applications_note_unsigned = Questo pacchetto non è firmato: nulla qui può dire chi l’ha fatto, né se da allora è stato modificato. Continua solo se ti fidi del posto da cui l’hai preso.

# draft
applications_note_update = { $format }, { $size } una volta installato. Lo avrai solo tu e non serve alcuna password. La versione che sostituisce va nel cestino.

# draft
applications_open = Apri applicazione

# draft
applications_open_description = Avvia le applicazioni selezionate nella posizione Applicazioni, o quella indicata

# draft
applications_other_manager = { $name } non si può installare da qui ({ $format }): i pacchetti di questo sistema sono di un altro tipo, o di un gestore che Skwir non supporta ancora

# draft
applications_other_system = { $name } è per { $system }: non si può installare su { $here }

# draft
applications_others = { $count ->
        [one] { $count } altro
       *[other] altri { $count }
    }

# draft
applications_package_install_from = installare { $application } da { $file } per tutti, con { $manager }

# draft
applications_package_installed = { $application } installato

# draft
applications_package_not_there = { $name } era già disinstallato

# draft
applications_package_there = { $application } era già installato

# draft
applications_package_unclear = { $name } non dice chiaramente che cosa installa: potrebbe essere danneggiato, o fatto per ingannare

# draft
applications_package_uninstall = disinstallare { $name } (pacchetto { $package }) per tutti, con { $manager }

# draft
applications_package_uninstalled = { $name } disinstallato

# draft
applications_plugin_description = Elenca le applicazioni di questo computer: aprine una, disinstallane una e, su Linux, trascina lì un’AppImage, un archivio, un Flatpak o un pacchetto per installarlo, dopo aver visto che cosa fa

# draft
applications_plugin_off = Per installare applicazioni serve l’estensione Applicazioni attiva

# draft
applications_plugin_title = Applicazioni

# draft
applications_read_only = { $name } non si può installare da qui ({ $format }): i file di questo sistema cambiano solo con i suoi aggiornamenti. Si può installare una AppImage o un Flatpak dell’applicazione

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
applications_requirement_packages = Installare e disinstallare i pacchetti del sistema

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
applications_uninstall_description = Disinstalla le applicazioni selezionate nella posizione Applicazioni, o quella indicata (piano): ciò che è stato installato solo per te va nel cestino, o lo rimuove Flatpak; un pacchetto del sistema lo rimuove per tutti il suo gestore, con la password di un amministratore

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
applications_would_remove = Non è stato installato nulla: { $manager } rimuoverebbe anche { $packages }, e la revisione non lo diceva
