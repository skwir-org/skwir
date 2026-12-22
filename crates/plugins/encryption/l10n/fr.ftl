# French catalog of skwir-plugin-encryption, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
encryption_already_there = { $name } existe déjà

# draft
encryption_ask_passphrase = Phrase de passe de ce fichier chiffré

# draft
encryption_ask_passphrase_accept = Déchiffrer

# draft
encryption_cancelled_decrypt = Annulé : rien n’a été déchiffré

# draft
encryption_cancelled_encrypt = Annulé : rien n’a été chiffré

# draft
encryption_column_contents = Contenu

# draft
encryption_decrypt_agent = { $count ->
        [one] Une fois ce fichier déchiffré, l’agent peut le lire et envoyer ce qu’il lit à qui le fait fonctionner.
       *[other] Une fois ces fichiers déchiffrés, l’agent peut les lire et envoyer ce qu’il lit à qui le fait fonctionner.
    }

# draft
encryption_decrypt_button = Déchiffrer

# draft
encryption_decrypt_command = Déchiffrer ici

# draft
encryption_decrypt_command_description = Déchiffrer chaque fichier de la sélection chiffré avec age ou OpenPGP, à côté de lui ou dans `dest`, avec les clés présentes ici ou une phrase de passe demandée dans la fenêtre (plan). Un agent ne le demande que là où les Paramètres le permettent aux agents

# draft
encryption_decrypt_here = Déchiffrer ici

# draft
encryption_decrypt_plan = { $count ->
        [1] déchiffrer un fichier
        [one] déchiffrer { $count } fichier
       *[other] déchiffrer { $count } fichiers
    }

# draft
encryption_decrypt_step = déchiffrer { $file } en { $into }, lisible par quiconque peut lire ce dossier ; Annuler le met dans la Corbeille, qui le laisse lisible

# draft
encryption_decrypt_verb = Déchiffrer

# draft
encryption_decrypted_step = { $file } déchiffré en { $into }

# draft
encryption_detail_format = Format

# draft
encryption_detail_key_here = Clé présente ici

# draft
encryption_detail_opens = S’ouvre avec

# draft
encryption_edit_changed_there = un autre programme l’a modifié entre-temps

# draft
encryption_edit_command = Modifier le contenu

# draft
encryption_edit_command_description = Déchiffrer un fichier chiffré dans un dossier privé en mémoire et l’ouvrir, chaque enregistrement étant de nouveau chiffré pour ce qui l’a ouvert. La copie est à l’utilisateur, jamais à un agent, qui ne le demande que là où les Paramètres le permettent aux agents

# draft
encryption_edit_done_command = Terminer la modification d’un fichier chiffré

# draft
encryption_edit_done_command_description = Terminer la modification d’un fichier chiffré : le chiffrer une dernière fois s’il a changé, puis supprimer sa copie déchiffrée

# draft
encryption_edit_gone = il a été déplacé ou supprimé entre-temps

# draft
encryption_edit_left = Des fichiers déchiffrés de la modification de { $name } ont été gardés : ils ne sont pas chiffrés

# draft
encryption_edit_left_show = Afficher

# draft
encryption_edit_menu = Modifier le contenu

# draft
encryption_edit_refused = Ce fichier ne peut pas être chiffré de nouveau pour tous ceux qui l’ouvrent : utilisez Déchiffrer ici, puis Chiffrer

# draft
encryption_edit_save_command = Chiffrer de nouveau le fichier modifié

# draft
encryption_edit_save_command_description = Chiffrer de nouveau, dès maintenant, ce qui a changé dans un fichier chiffré en cours de modification

# draft
encryption_edit_still_written = un autre programme est encore en train de l’écrire

# draft
encryption_edit_task = Chiffrer { $name }

# draft
encryption_editing = Modification de { $name } : chaque enregistrement est de nouveau chiffré. Choisissez Terminé une fois le fichier fermé.

# draft
encryption_editing_done = Terminé

# draft
encryption_encrypt_button = Chiffrer

# draft
encryption_encrypt_command = Chiffrer

# draft
encryption_encrypt_command_description = Faire une copie chiffrée de chaque fichier de la sélection, ou des éléments donnés, à côté de lui ou dans `dest`, avec age ou GnuPG : pour une phrase de passe demandée dans la fenêtre (`passphrase`), pour l’utilisateur (`me`) ou pour des destinataires (`to`) (plan)

# draft
encryption_encrypt_failed = { $program } n’a pas pu le chiffrer : { $said }

# draft
encryption_encrypt_menu = Chiffrer

# draft
encryption_encrypt_plan = { $count ->
        [1] chiffrer un fichier
        [one] chiffrer { $count } fichier
       *[other] chiffrer { $count } fichiers
    }

# draft
encryption_encrypt_step = chiffrer { $file } en { $into }

# draft
encryption_encrypt_verb = Chiffrer

# draft
encryption_encrypted_step = { $file } chiffré en { $into }

# draft
encryption_for_me = Pour moi

# draft
encryption_forget_password = Oublier le mot de passe d’un coffre-fort

# draft
encryption_forget_password_description = Retirer du trousseau le mot de passe que Skwir garde pour un coffre-fort, désigné par son dossier, en le demandant d’abord à l’utilisateur dans la fenêtre

# draft
encryption_forget_password_menu = Oublier le mot de passe

# draft
encryption_format_age_armored = age, en texte

# draft
encryption_format_pgp_armored = OpenPGP, en texte

# draft
encryption_gocryptfs_not_yet = Ouvrir un coffre-fort gocryptfs n’est pas encore disponible sous { $system }

# draft
encryption_in_a_folder = un fichier est dans un dossier

# draft
encryption_key_here_no = Non

# draft
encryption_key_here_yes = Oui

# draft
encryption_lock_all = Verrouiller tous les coffres-forts

# draft
encryption_lock_all_description = Verrouiller chaque coffre-fort ouvert : le démonter, sauf ceux qu’un programme utilise, laissés ouverts

# draft
encryption_lock_command = Verrouiller un coffre-fort

# draft
encryption_lock_command_description = Verrouiller un coffre-fort ouvert, nommé par son dossier : le démonter, sauf si un programme l’utilise

# draft
encryption_name_a_vault = nommez un coffre-fort : un dossier contenant gocryptfs.conf ou vault.cryptomator, ou ce fichier

# draft
encryption_name_one_file = nommez un seul fichier

# draft
encryption_no_age_key = Aucune clé age n’est définie pour ouvrir ce fichier : choisissez votre fichier d’identité dans Paramètres, Confidentialité

# draft
encryption_no_batchpass = age ne peut pas recevoir de phrase de passe ici : age-plugin-batchpass, fourni avec age 1.3 et suivants, n’est pas installé

# draft
encryption_no_identity_set = Aucune clé age à vous n’est définie : choisissez votre fichier d’identité dans Paramètres, Confidentialité

# draft
encryption_no_password_kept = Skwir ne garde aucun mot de passe pour ce coffre-fort

# draft
encryption_no_pgp_key = Aucune de vos clés OpenPGP n’ouvre ce fichier

# draft
encryption_no_recipient = nommez au moins un destinataire

# draft
encryption_no_runtime_folder = Il n’y a pas de dossier d’exécution où ouvrir un coffre-fort

# draft
encryption_no_signature = aucune signature n’est à côté de ce fichier

# draft
encryption_no_tool = Ni age ni GnuPG n’est installé

# draft
encryption_not_a_file = { $name } n’est pas un fichier

# draft
encryption_not_a_folder = { $path } n’est pas un dossier

# draft
encryption_not_asked = Aucune phrase de passe n’a été donnée

# draft
encryption_not_encrypted = Ce fichier n’est pas chiffré comme son type l’indique

# draft
encryption_not_encrypted_file = { $name } n’est pas un fichier chiffré avec age ou OpenPGP

# draft
encryption_not_placed = { $name } n’a pas pu être placé dans { $folder }

# draft
encryption_nothing_decrypted = Rien n’est déchiffré tant que vous n’avez pas choisi.

# draft
encryption_nothing_encrypted = Rien n’est chiffré tant que vous n’avez pas choisi.

# draft
encryption_one_lock = indiquez un seul de `passphrase`, `me` ou `to`

# draft
encryption_only_files = { $name } n’est pas un fichier : seuls les fichiers sont chiffrés pour l’instant

# draft
encryption_opens_age_key = Une clé age ({ $kind })

# draft
encryption_opens_passphrase = Une phrase de passe

# draft
encryption_opens_pgp_hidden = Une clé que le fichier ne nomme pas

# draft
encryption_opens_pgp_known = La clé de { $user }, pas la vôtre

# draft
encryption_opens_pgp_unknown = Clé { $id }, inconnue ici

# draft
encryption_opens_pgp_yours = Votre clé { $user }

# draft
encryption_opens_ssh = Une clé SSH ({ $kind }) introuvable ici

# draft
encryption_opens_ssh_yours = Votre clé SSH { $file }

# draft
encryption_original_alone = La copie chiffrée de { $name } n’est plus là : rien n’a été déplacé

# draft
encryption_original_changed = { $name } a changé depuis son chiffrement : rien n’a été déplacé

# draft
encryption_original_readable = { $count ->
        [one] L’original reste lisible, y compris dans la corbeille tant qu’elle n’est pas vidée.
       *[other] Les originaux restent lisibles, y compris dans la corbeille tant qu’elle n’est pas vidée.
    }

# draft
encryption_originals_unknown = Ce qui a été chiffré n’est plus connu : mettez vous-même les originaux à la corbeille

# draft
encryption_passphrase_again = La même phrase de passe une seconde fois, pour confirmer

# draft
encryption_passphrase_differed = Les deux phrases de passe différaient : une phrase de passe pour { $name }

# draft
encryption_passphrase_new = Une phrase de passe pour { $name }

# draft
encryption_passphrase_new_empty = Une phrase de passe pour { $name } : elle ne peut pas être vide

# draft
encryption_passphrase_next = Suivant

# draft
encryption_passphrase_of = Phrase de passe de { $name }

# draft
encryption_passphrase_unasked = Une phrase de passe est demandée dans la fenêtre de Skwir

# draft
encryption_password_forgotten = Le mot de passe du coffre-fort est oublié

# draft
encryption_password_not_forgotten = Le mot de passe du coffre-fort n’a pas été oublié : { $error }

# draft
encryption_plugin_description = Les fichiers chiffrés avec age ou GnuPG : ce qu’ils disent sans clé, et leur contenu quand vous les ouvrez

# draft
encryption_plugin_title = Chiffrement

# draft
encryption_refused = Aucune clé présente ici ni aucune phrase de passe donnée n’ouvre ce fichier

# draft
encryption_remembered_setting = Les coffres-forts dont le mot de passe est gardé dans le trousseau, par une empreinte de leur emplacement

# draft
encryption_requires_age = Ouvre et crée des fichiers chiffrés avec age

# draft
encryption_requires_gpg = Ouvre et crée des fichiers chiffrés avec GnuPG, et vérifie les signatures

# draft
encryption_save_again = Réessayer

# draft
encryption_save_failed = { $name } n’a pas été chiffré de nouveau : { $error }. Vos modifications sont conservées.

# draft
encryption_setting_age_identity = Fichier de votre clé age

# draft
encryption_setting_age_identity_description = Le fichier qui contient votre clé age, tel que l’écrit age-keygen : les fichiers chiffrés pour vous s’ouvrent avec lui.

# draft
encryption_setting_age_identity_description_more = Vos clés SSH ouvrent sans lui les fichiers chiffrés pour elles.

# draft
encryption_setting_agents = Laisser les agents demander à déchiffrer des fichiers

# draft
encryption_setting_agents_description = Vous autorisez chaque demande et saisissez vous-même toute phrase de passe.

# draft
encryption_setting_agents_description_more = Un agent peut lire un fichier une fois déchiffré dans un dossier, et ce qu’il lit peut être envoyé à qui le fait fonctionner. Il ne voit jamais une phrase de passe, ni la copie d’un fichier que vous modifiez.

# draft
encryption_setting_tool = Chiffrer les fichiers avec

# draft
encryption_setting_tool_description = Le programme qu’utilise Chiffrer là où les deux sont installés ; là où un seul l’est, celui-là.

# draft
encryption_signature_bad = Signature incorrecte de { $user } : le fichier a changé depuis sa signature, ou la signature est celle d’un autre fichier

# draft
encryption_signature_check = Vérifier

# draft
encryption_signature_checking = Vérification…

# draft
encryption_signature_command = Signature dans Propriétés

# draft
encryption_signature_command_description = La ligne de Propriétés pour un fichier accompagné d’une signature OpenPGP (.sig, .asc), ou pour la signature : si elle est correcte, et de qui elle est

# draft
encryption_signature_good = Signature correcte de { $user }

# draft
encryption_signature_heading = Signature

# draft
encryption_signature_label = OpenPGP

# draft
encryption_signature_missing_key = Signé par la clé { $id }, absente d’ici : la signature ne peut pas être vérifiée

# draft
encryption_signature_old_key = Signature correcte de { $user }, dont la clé a expiré ou a été révoquée

# draft
encryption_signature_uncertified = Signature correcte de { $user }, une clé que vous n’avez pas certifiée

# draft
encryption_signature_unchecked = Signé, pas encore vérifié

# draft
encryption_signature_unreadable = Aucune signature lisible par GnuPG

# draft
encryption_title_age = Chiffré avec age

# draft
encryption_title_pgp = Chiffré avec OpenPGP

# draft
encryption_tool_failed = { $program } n’a pas pu le déchiffrer : { $said }

# draft
encryption_trash_originals = Mettre à la corbeille les originaux des fichiers chiffrés

# draft
encryption_trash_originals_button = { $count ->
        [one] Mettre l’original à la corbeille
       *[other] Mettre les originaux à la corbeille
    }

# draft
encryption_trash_originals_description = Mettre à la corbeille les fichiers qu’un chiffrement a chiffrés, tant qu’ils sont ce qu’il a lu et que leurs copies chiffrées sont là : le bouton de sa notification (plan)

# draft
encryption_unlock_command = Déverrouiller un coffre-fort

# draft
encryption_unlock_command_description = Ouvrir un coffre-fort gocryptfs, son mot de passe demandé dans la fenêtre, et l’afficher ; un coffre-fort Cryptomator est confié à Cryptomator. Seul l’utilisateur peut déverrouiller

# draft
encryption_unlock_vault = Déverrouiller le coffre-fort

# draft
encryption_vault_failed = gocryptfs n’a pas pu ouvrir { $name } : { $said }

# draft
encryption_vault_in_use = Le coffre-fort reste ouvert : un programme l’utilise ({ $said })

# draft
encryption_vault_keeping = Une fois mémorisé, ce coffre-fort s’ouvre sans rien demander, pour vous et pour tout programme de votre session, tant que votre trousseau est ouvert.

# draft
encryption_vault_keyring_label = Skwir : { $name } (coffre-fort)

# draft
encryption_vault_not_remembered = Le mot de passe du coffre-fort n’a pas été mémorisé : { $error }

# draft
encryption_vault_password = Mot de passe du coffre-fort { $name }

# draft
encryption_vault_password_wrong = Mot de passe incorrect pour le coffre-fort { $name } : réessayez

# draft
encryption_vault_unasked = Le mot de passe d’un coffre-fort est demandé dans la fenêtre de Skwir

# draft
encryption_vault_unlock_button = Déverrouiller

# draft
encryption_vault_wrong_again = Le coffre-fort { $name } reste verrouillé : son mot de passe était incorrect cinq fois de suite

# draft
encryption_verify = Vérifier une signature

# draft
encryption_verify_description = Vérifier la signature OpenPGP à côté d’un fichier avec les clés présentes ici : donnée là où la commande est appelée ou, depuis la fenêtre, affichée dans Propriétés une fois vérifiée. Aucune clé n’est téléchargée

# draft
encryption_went_missing = { $name } a disparu

# draft
encryption_with_passphrase = Avec une phrase de passe…

# draft
encryption_wrong_passphrase = Phrase de passe incorrecte : réessayez

# draft
encryption_remembered_group = Coffres-forts

# draft
encryption_vault_menu = Menu d’un coffre-fort

# draft
encryption_vault_menu_description = Les éléments du menu contextuel du fichier d’un coffre-fort sélectionné : Oublier le mot de passe, là où Skwir garde son mot de passe. Répond de mémoire
