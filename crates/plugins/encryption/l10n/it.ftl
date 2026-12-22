# Italian catalog of skwir-plugin-encryption, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
encryption_already_there = { $name } esiste già

# draft
encryption_ask_passphrase = Passphrase di questo file cifrato

# draft
encryption_ask_passphrase_accept = Decifra

# draft
encryption_cancelled_decrypt = Annullato: non è stato decifrato nulla

# draft
encryption_cancelled_encrypt = Annullato: non è stato cifrato nulla

# draft
encryption_column_contents = Contenuto

# draft
encryption_decrypt_agent = { $count ->
        [one] Una volta decifrato, l’agente può leggere questo file e inviare ciò che legge a chi lo gestisce.
       *[other] Una volta decifrati, l’agente può leggere questi file e inviare ciò che legge a chi lo gestisce.
    }

# draft
encryption_decrypt_button = Decifra

# draft
encryption_decrypt_command = Decifra qui

# draft
encryption_decrypt_command_description = Decifra ogni file della selezione cifrato con age o OpenPGP, accanto a esso o in `dest`, con le chiavi presenti qui o una passphrase chiesta nella finestra (piano). Un agente lo chiede solo se le Impostazioni lo permettono agli agenti

# draft
encryption_decrypt_here = Decifra qui

# draft
encryption_decrypt_plan = { $count ->
        [1] decifrare un file
       *[other] decifrare { $count } file
    }

# draft
encryption_decrypt_step = decifrare { $file } come { $into }, leggibile da chiunque possa leggere questa cartella; Annulla lo mette nel Cestino, che lo lascia leggibile

# draft
encryption_decrypt_verb = Decifra

# draft
encryption_decrypted_step = { $file } decifrato come { $into }

# draft
encryption_detail_format = Formato

# draft
encryption_detail_key_here = Chiave presente qui

# draft
encryption_detail_opens = Si apre con

# draft
encryption_edit_changed_there = un altro programma lo ha modificato nel frattempo

# draft
encryption_edit_command = Modifica contenuto

# draft
encryption_edit_command_description = Decifra un file cifrato in una cartella privata in memoria e lo apre, cifrando di nuovo ogni salvataggio per ciò che lo ha aperto. La copia è dell’utente, mai di un agente, che lo chiede solo se le Impostazioni lo permettono agli agenti

# draft
encryption_edit_done_command = Termina la modifica di un file cifrato

# draft
encryption_edit_done_command_description = Termina la modifica di un file cifrato: lo cifra un’ultima volta se è cambiato, poi ne rimuove la copia decifrata

# draft
encryption_edit_gone = è stato spostato o rimosso nel frattempo

# draft
encryption_edit_left = Sono stati conservati file decifrati della modifica di { $name }: non sono cifrati

# draft
encryption_edit_left_show = Mostra

# draft
encryption_edit_menu = Modifica contenuto

# draft
encryption_edit_refused = Questo file non può essere cifrato di nuovo per tutti coloro che lo aprono: usa Decifra qui, poi Cifra

# draft
encryption_edit_save_command = Cifra di nuovo il file modificato

# draft
encryption_edit_save_command_description = Cifra di nuovo subito ciò che è cambiato in un file cifrato in modifica

# draft
encryption_edit_still_written = un altro programma lo sta ancora scrivendo

# draft
encryption_edit_task = Cifra { $name }

# draft
encryption_editing = Modifica di { $name }: ogni salvataggio viene cifrato di nuovo. Scegli Fine dopo averlo chiuso.

# draft
encryption_editing_done = Fine

# draft
encryption_encrypt_button = Cifra

# draft
encryption_encrypt_command = Cifra

# draft
encryption_encrypt_command_description = Crea una copia cifrata di ogni file della selezione, o degli elementi indicati, accanto a esso o in `dest`, con age o GnuPG: per una passphrase chiesta nella finestra (`passphrase`), per l’utente (`me`) o per dei destinatari (`to`) (piano)

# draft
encryption_encrypt_failed = { $program } non è riuscito a cifrarlo: { $said }

# draft
encryption_encrypt_menu = Cifra

# draft
encryption_encrypt_plan = { $count ->
        [1] cifrare un file
       *[other] cifrare { $count } file
    }

# draft
encryption_encrypt_step = cifrare { $file } come { $into }

# draft
encryption_encrypt_verb = Cifra

# draft
encryption_encrypted_step = { $file } cifrato come { $into }

# draft
encryption_for_me = Per me

# draft
encryption_forget_password = Dimentica la password di una cassaforte

# draft
encryption_forget_password_description = Rimuove dal portachiavi la password che Skwir conserva per una cassaforte, indicata dalla sua cartella, chiedendo prima all’utente nella finestra

# draft
encryption_forget_password_menu = Dimentica la password

# draft
encryption_format_age_armored = age, come testo

# draft
encryption_format_pgp_armored = OpenPGP, come testo

# draft
encryption_gocryptfs_not_yet = L’apertura di una cassaforte gocryptfs non è ancora disponibile su { $system }

# draft
encryption_in_a_folder = un file sta in una cartella

# draft
encryption_key_here_no = No

# draft
encryption_key_here_yes = Sì

# draft
encryption_lock_all = Blocca tutte le casseforti

# draft
encryption_lock_all_description = Blocca ogni cassaforte aperta: la smonta, tranne quelle che un programma sta usando, lasciate aperte

# draft
encryption_lock_command = Blocca cassaforte

# draft
encryption_lock_command_description = Blocca una cassaforte aperta, indicata dalla sua cartella: la smonta, a meno che un programma la stia usando

# draft
encryption_name_a_vault = indica una cassaforte: una cartella che contiene gocryptfs.conf o vault.cryptomator, oppure quel file

# draft
encryption_name_one_file = indica un solo file

# draft
encryption_no_age_key = Nessuna chiave age è impostata per aprire questo file: scegli il tuo file di identità in Impostazioni, Privacy

# draft
encryption_no_batchpass = Qui non si può dare una passphrase ad age: age-plugin-batchpass, incluso in age 1.3 e successivi, non è installato

# draft
encryption_no_identity_set = Non è impostata nessuna tua chiave age: scegli il tuo file di identità in Impostazioni, Privacy

# draft
encryption_no_password_kept = Skwir non conserva alcuna password per questa cassaforte

# draft
encryption_no_pgp_key = Nessuna delle tue chiavi OpenPGP apre questo file

# draft
encryption_no_recipient = indica almeno un destinatario

# draft
encryption_no_runtime_folder = Non c’è una cartella di runtime in cui aprire una cassaforte

# draft
encryption_no_signature = accanto a questo file non c’è nessuna firma

# draft
encryption_no_tool = Né age né GnuPG sono installati

# draft
encryption_not_a_file = { $name } non è un file

# draft
encryption_not_a_folder = { $path } non è una cartella

# draft
encryption_not_asked = Non è stata data nessuna passphrase

# draft
encryption_not_encrypted = Questo file non è cifrato come dice il suo tipo

# draft
encryption_not_encrypted_file = { $name } non è un file cifrato con age o OpenPGP

# draft
encryption_not_placed = Non è stato possibile mettere { $name } in { $folder }

# draft
encryption_nothing_decrypted = Non verrà decifrato nulla finché non scegli.

# draft
encryption_nothing_encrypted = Non verrà cifrato nulla finché non scegli.

# draft
encryption_one_lock = indica uno solo tra `passphrase`, `me` o `to`

# draft
encryption_only_files = { $name } non è un file: per ora si cifrano solo i file

# draft
encryption_opens_age_key = Una chiave age ({ $kind })

# draft
encryption_opens_passphrase = Una passphrase

# draft
encryption_opens_pgp_hidden = Una chiave che il file non indica

# draft
encryption_opens_pgp_known = La chiave di { $user }, non tua

# draft
encryption_opens_pgp_unknown = Chiave { $id }, sconosciuta qui

# draft
encryption_opens_pgp_yours = La tua chiave { $user }

# draft
encryption_opens_ssh = Una chiave SSH ({ $kind }) non trovata qui

# draft
encryption_opens_ssh_yours = La tua chiave SSH { $file }

# draft
encryption_original_alone = La copia cifrata di { $name } non c’è più: nulla è stato spostato

# draft
encryption_original_changed = { $name } è cambiato da quando è stato cifrato: nulla è stato spostato

# draft
encryption_original_readable = { $count ->
        [one] L’originale resta leggibile, anche nel cestino finché non viene svuotato.
       *[other] Gli originali restano leggibili, anche nel cestino finché non viene svuotato.
    }

# draft
encryption_originals_unknown = Ciò che è stato cifrato non è più noto: sposta tu gli originali nel cestino

# draft
encryption_passphrase_again = Di nuovo la stessa passphrase, per sicurezza

# draft
encryption_passphrase_differed = Le due passphrase non coincidono: una passphrase per { $name }

# draft
encryption_passphrase_new = Una passphrase per { $name }

# draft
encryption_passphrase_new_empty = Una passphrase per { $name }: non può essere vuota

# draft
encryption_passphrase_next = Avanti

# draft
encryption_passphrase_of = Passphrase di { $name }

# draft
encryption_passphrase_unasked = La passphrase viene chiesta nella finestra di Skwir

# draft
encryption_password_forgotten = La password della cassaforte è stata dimenticata

# draft
encryption_password_not_forgotten = La password della cassaforte non è stata dimenticata: { $error }

# draft
encryption_plugin_description = File cifrati con age o GnuPG: ciò che dicono senza una chiave, e il loro contenuto quando li apri

# draft
encryption_plugin_title = Crittografia

# draft
encryption_refused = Nessuna chiave presente qui e nessuna passphrase data apre questo file

# draft
encryption_remembered_setting = Le cassaforti la cui password è conservata nel portachiavi, tramite un hash della loro posizione

# draft
encryption_requires_age = Apre e crea file cifrati con age

# draft
encryption_requires_gpg = Apre e crea file cifrati con GnuPG, e verifica le firme

# draft
encryption_save_again = Riprova

# draft
encryption_save_failed = { $name } non è stato cifrato di nuovo: { $error }. Le tue modifiche sono conservate.

# draft
encryption_setting_age_identity = File della tua chiave age

# draft
encryption_setting_age_identity_description = Il file che contiene la tua chiave age, come lo scrive age-keygen: i file cifrati per te si aprono con esso.

# draft
encryption_setting_age_identity_description_more = Le tue chiavi SSH aprono senza di esso i file cifrati per loro.

# draft
encryption_setting_agents = Permetti agli agenti di chiedere di decifrare file

# draft
encryption_setting_agents_description = Autorizzi ogni richiesta e digiti tu ogni passphrase.

# draft
encryption_setting_agents_description_more = Un agente può leggere un file una volta decifrato in una cartella, e ciò che legge può essere inviato a chi lo gestisce. Non vede mai una passphrase, né la copia di un file che modifichi.

# draft
encryption_setting_tool = Cifra i file con

# draft
encryption_setting_tool_description = Il programma che usa Cifra dove sono installati entrambi; dove ce n’è uno solo, quello.

# draft
encryption_signature_bad = Firma non valida di { $user }: il file è cambiato da quando è stato firmato, o la firma è di un altro file

# draft
encryption_signature_check = Verifica

# draft
encryption_signature_checking = Verifica in corso…

# draft
encryption_signature_command = Firma in Proprietà

# draft
encryption_signature_command_description = La riga di Proprietà per un file con accanto una firma OpenPGP (.sig, .asc), o per la firma stessa: se è valida, e di chi è

# draft
encryption_signature_good = Firma valida di { $user }

# draft
encryption_signature_heading = Firma

# draft
encryption_signature_label = OpenPGP

# draft
encryption_signature_missing_key = Firmato con la chiave { $id }, che non è qui: non può essere verificato

# draft
encryption_signature_old_key = Firma valida di { $user }, la cui chiave è scaduta o è stata revocata

# draft
encryption_signature_uncertified = Firma valida di { $user }, una chiave che non hai certificato

# draft
encryption_signature_unchecked = Firmato, non ancora verificato

# draft
encryption_signature_unreadable = Nessuna firma leggibile da GnuPG

# draft
encryption_title_age = Cifrato con age

# draft
encryption_title_pgp = Cifrato con OpenPGP

# draft
encryption_tool_failed = { $program } non è riuscito a decifrarlo: { $said }

# draft
encryption_trash_originals = Sposta nel cestino gli originali dei file cifrati

# draft
encryption_trash_originals_button = { $count ->
        [one] Sposta l’originale nel cestino
       *[other] Sposta gli originali nel cestino
    }

# draft
encryption_trash_originals_description = Sposta nel cestino i file che un’azione Cifra ha cifrato, finché sono ciò che ha letto e le loro copie cifrate sono presenti: il pulsante della sua notifica (piano)

# draft
encryption_unlock_command = Sblocca cassaforte

# draft
encryption_unlock_command_description = Apre una cassaforte gocryptfs, chiedendone la password nella finestra, e la mostra; una cassaforte Cryptomator viene affidata a Cryptomator. Solo l’utente può sbloccare

# draft
encryption_unlock_vault = Sblocca cassaforte

# draft
encryption_vault_failed = gocryptfs non è riuscito ad aprire { $name }: { $said }

# draft
encryption_vault_in_use = La cassaforte resta aperta: un programma la sta usando ({ $said })

# draft
encryption_vault_keeping = Una volta ricordata, questa cassaforte si apre senza chiedere, per te e per qualsiasi programma della tua sessione, finché il tuo portachiavi è aperto.

# draft
encryption_vault_keyring_label = Skwir: { $name } (cassaforte)

# draft
encryption_vault_not_remembered = La password della cassaforte non è stata ricordata: { $error }

# draft
encryption_vault_password = Password della cassaforte { $name }

# draft
encryption_vault_password_wrong = Password errata per la cassaforte { $name }: riprova

# draft
encryption_vault_unasked = La password di una cassaforte viene chiesta nella finestra di Skwir

# draft
encryption_vault_unlock_button = Sblocca

# draft
encryption_vault_wrong_again = La cassaforte { $name } resta bloccata: la password era errata per cinque volte

# draft
encryption_verify = Verifica una firma

# draft
encryption_verify_description = Verifica la firma OpenPGP accanto a un file con le chiavi presenti qui: restituita dove viene richiamata, oppure dalla finestra mostrata in Proprietà al termine. Nessuna chiave viene scaricata

# draft
encryption_went_missing = { $name } è scomparso

# draft
encryption_with_passphrase = Con una passphrase…

# draft
encryption_wrong_passphrase = Passphrase errata: riprova

# draft
encryption_remembered_group = Casseforti

# draft
encryption_vault_menu = Menu di una cassaforte

# draft
encryption_vault_menu_description = Le voci del menu contestuale del file di una cassaforte selezionato: Dimentica la password, dove Skwir ne conserva la password. Risponde dalla memoria
