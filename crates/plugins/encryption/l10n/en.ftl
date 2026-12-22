# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# Why a file is not encrypted or decrypted: a file of the name it would take is there.
encryption_already_there = { $name } is already there

# The title of the field asking the passphrase that opens an encrypted file.
encryption_ask_passphrase = Passphrase of this encrypted file

# The button that decrypts a file with the passphrase typed.
encryption_ask_passphrase_accept = Decrypt

# Decrypting found names taken, asked what becomes of them, and the user cancelled it.
encryption_cancelled_decrypt = Cancelled: nothing was decrypted

# Encrypting found names taken, asked what becomes of them, and the user cancelled it.
encryption_cancelled_encrypt = Cancelled: nothing was encrypted

# A column's header in an encrypted file's preview: the file it holds, opened to decrypt it.
encryption_column_contents = Contents

# In the review of a plan an AI agent proposes, under its title: decrypting files. whoever runs it: the company whose AI model it is.
encryption_decrypt_agent = { $count ->
        [one] Once it is decrypted, the agent can read this file, and send what it reads to whoever runs it.
       *[other] Once they are decrypted, the agent can read these files, and send what it reads to whoever runs it.
    }

# The button that gives a file's passphrase and decrypts it.
encryption_decrypt_button = Decrypt

encryption_decrypt_command = Decrypt here

# Read by agents and in F1's list of actions; `dest` is the command's argument, as written.
encryption_decrypt_command_description = Decrypt each file of the selection encrypted with age or OpenPGP, beside it or in `dest`, with the keys here or a passphrase asked in the window (plan). An agent asks for it only where Settings lets agents

# A menu item of an encrypted file: its contents made a file beside it.
encryption_decrypt_here = Decrypt Here

# A plan's title, in its review, Activity and the History. Begins in lower case: said inside other words too (undo decrypt 3 files).
encryption_decrypt_plan = { $count ->
        [1] decrypt a file
       *[other] decrypt { $count } files
    }

# A step of a plan, in its review: the encrypted file, and the file made of its contents, in clear. Begins in lower case.
encryption_decrypt_step = decrypt { $file } as { $into }, readable by anyone who reads this folder; Undo puts it in the Trash, which keeps it readable

# The button of the question asking what becomes of the names decrypting finds taken.
encryption_decrypt_verb = Decrypt

# What a step did, said once its plan ran. Begins in lower case.
encryption_decrypted_step = decrypted { $file } as { $into }

# A label of an encrypted file's Properties: age or OpenPGP, and whether it is written as text.
encryption_detail_format = Format

# A label of an encrypted file's Properties: whether a key that opens it is on this computer.
encryption_detail_key_here = A key is here

# A label of an encrypted file's Properties: a passphrase or a key that decrypts it, one row each.
encryption_detail_opens = Opens with

# Why an edited encrypted file was not encrypted again: the encrypted file is no longer the one that was opened. Begins in lower case: said after other words.
encryption_edit_changed_there = another program changed it meanwhile

encryption_edit_command = Edit contents

# Read by agents and in F1's list of actions.
encryption_edit_command_description = Decrypt an encrypted file into a private folder in memory and open it, each save encrypted again for what opened it. The copy is the user's, never an agent's, which asks for it only where Settings lets agents

encryption_edit_done_command = End editing an encrypted file

# Read by agents and in F1's list of actions.
encryption_edit_done_command_description = End editing an encrypted file: encrypted a last time if it changed, then its decrypted copy removed

# Why an edited encrypted file was not encrypted again: the encrypted file is no longer there. Begins in lower case: said after other words.
encryption_edit_gone = it was moved or removed meanwhile

# A notice: what was changed in an encrypted file could not be encrypted before Skwir ended, or was saved beside it under another name; it stays in a private folder, which a button shows. name: the encrypted file's.
encryption_edit_left = Decrypted files of the edit of { $name } were kept: they are not encrypted

# The button that shows the folder of a decrypted copy left from before.
encryption_edit_left_show = Show

# A menu item of an encrypted file: its contents opened in an application, each save encrypted again.
encryption_edit_menu = Edit Contents

# Why Edit Contents refuses a file: it was encrypted for keys that are not on this computer or are hidden, or with a passphrase GnuPG asks itself. Decrypt Here and Encrypt name menu items.
encryption_edit_refused = This file cannot be encrypted again for all who open it: use Decrypt Here, then Encrypt

encryption_edit_save_command = Encrypt edited file again

# Read by agents and in F1's list of actions.
encryption_edit_save_command_description = Encrypt again now what was changed in an encrypted file being edited

# Why an edited encrypted file was not encrypted again. Begins in lower case: said after other words.
encryption_edit_still_written = another program is still writing it

# What is under way, in Activity and in what Quit asks: an encrypted file edited in another application is encrypted again.
encryption_edit_task = Encrypt { $name }

# A notice while an encrypted file is edited in another application. Done names the button beside.
encryption_editing = Editing { $name }: each save is encrypted again. Choose Done once you closed it.

# The button of the notice of an encrypted file being edited: ends the edit, the decrypted copy removed.
encryption_editing_done = Done

# The button that gives a file's new passphrase the second time, and encrypts it.
encryption_encrypt_button = Encrypt

encryption_encrypt_command = Encrypt

# Read by agents and in F1's list of actions; `dest`, `passphrase`, `me` and `to` are the command's arguments, as written.
encryption_encrypt_command_description = Make an encrypted copy of each file of the selection, or the entries given, beside it or in `dest`, with age or GnuPG: for a passphrase asked in the window (`passphrase`), for the user (`me`), or for recipients (`to`) (plan)

# An error encrypting a file. program: age or gpg; said: what the program said, in its own words (often English).
encryption_encrypt_failed = { $program } could not encrypt it: { $said }

# A submenu of a file's menu: ways of making an encrypted copy of it.
encryption_encrypt_menu = Encrypt

# A plan's title, in its review, Activity and the History. Begins in lower case: said inside other words too (undo encrypt 3 files).
encryption_encrypt_plan = { $count ->
        [1] encrypt a file
       *[other] encrypt { $count } files
    }

# A step of a plan, in its review: the file, and the encrypted file made beside it. Begins in lower case.
encryption_encrypt_step = encrypt { $file } as { $into }

# The button of the question asking what becomes of the names encrypting finds taken.
encryption_encrypt_verb = Encrypt

# What a step did, said once its plan ran. Begins in lower case.
encryption_encrypted_step = encrypted { $file } as { $into }

# An item of the Encrypt submenu: an encrypted copy that only the user's own key opens.
encryption_for_me = For Me

encryption_forget_password = Forget a vault's password

# Read by agents and in F1's list of actions.
encryption_forget_password_description = Remove from the keyring the password Skwir keeps for a vault, named by its folder, asking the user first in the window

# A menu item of an open vault's place in the sidebar, and of a vault's file: removes from the keyring the password Skwir keeps for it.
encryption_forget_password_menu = Forget Password

# An encrypted file's format: age, written in ASCII armor (text that can be pasted).
encryption_format_age_armored = age, as text

# An encrypted file's format: OpenPGP, written in ASCII armor (text that can be pasted).
encryption_format_pgp_armored = OpenPGP, as text

# Why a gocryptfs vault does not open on this system (Windows).
encryption_gocryptfs_not_yet = Opening a gocryptfs vault is not available on { $system } yet

# An error an agent or a script reads: the file named has no folder (a root).
encryption_in_a_folder = a file is in a folder

# Whether a key that opens an encrypted file is on this computer: no.
encryption_key_here_no = No

# Whether a key that opens an encrypted file is on this computer: yes.
encryption_key_here_yes = Yes

encryption_lock_all = Lock All Vaults

# Read by agents and in F1's list of actions.
encryption_lock_all_description = Lock every vault open: unmounted, those a program is using left open

encryption_lock_command = Lock vault

# Read by agents and in F1's list of actions.
encryption_lock_command_description = Lock an open vault, named by its folder: unmounted, unless a program is using it

# An error an agent or a script reads: what was named is no vault. gocryptfs.conf and vault.cryptomator are files' names, as written.
encryption_name_a_vault = name a vault: a folder holding gocryptfs.conf or vault.cryptomator, or that file

# An error an agent reads: the command was given several files, or none.
encryption_name_one_file = name one file

# An error decrypting an age file encrypted for a key. Settings and Privacy name a dialog and its page.
encryption_no_age_key = No age key is set to open this file: choose your identity file in Settings, Privacy

# Why a file is not encrypted or decrypted with a passphrase by age. age-plugin-batchpass is a program's name.
encryption_no_batchpass = age cannot be given a passphrase here: age-plugin-batchpass, which comes with age 1.3 and later, is not installed

# An error encrypting a file for the user with age. Settings and Privacy name a dialog and its page.
encryption_no_identity_set = No age key of yours is set: choose your identity file in Settings, Privacy

# Why Forget Password did nothing.
encryption_no_password_kept = Skwir keeps no password for this vault

# An error decrypting an OpenPGP file: it was encrypted for keys whose secret part is not on this computer.
encryption_no_pgp_key = None of your OpenPGP keys opens this file

# An error an agent or a script reads: it asked to encrypt for recipients and named none.
encryption_no_recipient = name one recipient at least

# An error opening a vault: the session has no private folder for what is mounted.
encryption_no_runtime_folder = There is no runtime folder to open a vault in

# An error an agent reads: no .sig or .asc file signs the file named.
encryption_no_signature = no signature is beside this file

# An error encrypting a file: no program that encrypts is installed. age and GnuPG are programs' names.
encryption_no_tool = Neither age nor GnuPG is installed

# Why something is not encrypted or decrypted: only a file is (a folder is not yet).
encryption_not_a_file = { $name } is not a file

# Why a file is not encrypted or decrypted there: what was named is not a folder.
encryption_not_a_folder = { $path } is not a folder

# An error decrypting a file that opens with a passphrase: none was typed (the question was closed, or there is no window to ask in).
encryption_not_asked = No passphrase was given

# An error: a file typed as encrypted (age, OpenPGP) holds no such header.
encryption_not_encrypted = This file is not encrypted as its type says

# An error: a file that is not encrypted was asked to be decrypted.
encryption_not_encrypted_file = { $name } is not a file encrypted with age or OpenPGP

# What was encrypted or decrypted could not be put in place; why follows.
encryption_not_placed = { $name } could not be placed in { $folder }

# Under the title of the question asking what becomes of the names decrypting finds taken.
encryption_nothing_decrypted = Nothing is decrypted until you choose.

# Under the title of the question asking what becomes of the names encrypting finds taken.
encryption_nothing_encrypted = Nothing is encrypted until you choose.

# An error an agent or a script reads: who opens the file encrypted is said by one argument, as written.
encryption_one_lock = say one of `passphrase`, `me` or `to`

# An error: a folder (or a device) was asked to be encrypted.
encryption_only_files = { $name } is not a file: only files are encrypted yet

# What opens an encrypted file: an age key of the kind named (X25519, mlkem768x25519), which the file does not name.
encryption_opens_age_key = An age key ({ $kind })

# What opens an encrypted file: a passphrase typed.
encryption_opens_passphrase = A passphrase

# What opens an encrypted file: an OpenPGP key whose id the sender left out.
encryption_opens_pgp_hidden = A key the file does not name

# What opens an encrypted file: an OpenPGP key of someone else's, known here, whose secret part is not here.
encryption_opens_pgp_known = The key of { $user }, not yours

# What opens an encrypted file: an OpenPGP key by its id, which the keyring here does not hold.
encryption_opens_pgp_unknown = Key { $id }, not known here

# What opens an encrypted file: one of the user's own OpenPGP keys, by its owner's name and address.
encryption_opens_pgp_yours = Your key { $user }

# What opens an encrypted file: an SSH key of the kind named, none of the user's own.
encryption_opens_ssh = An SSH key ({ $kind }) not found here

# What opens an encrypted file: the user's own SSH key, by its file's name (id_ed25519).
encryption_opens_ssh_yours = Your SSH key { $file }

# Why Move Original to Trash did nothing: the original is all there is. name: the original's.
encryption_original_alone = The encrypted copy of { $name } is no longer there: nothing was moved

# Why Move Original to Trash did nothing: the file was saved, moved or replaced since.
encryption_original_changed = { $name } changed since it was encrypted: nothing was moved

# Said after what an Encrypt did, beside a button that moves the original files to the Trash. it: the Trash.
encryption_original_readable = { $count ->
        [one] The original stays readable, in the Trash too until it is emptied.
       *[other] The originals stay readable, in the Trash too until it is emptied.
    }

# Why Move Original to Trash did nothing: too much was encrypted since.
encryption_originals_unknown = What was encrypted is no longer known: move the originals to the Trash yourself

# The title of the question asking a file's new passphrase a second time.
encryption_passphrase_again = The same passphrase again, to be sure of it

# The question asked again, the passphrase typed the second time not being the first.
encryption_passphrase_differed = The two passphrases differed: a passphrase for { $name }

# The title of the question asking the passphrase a file is encrypted with.
encryption_passphrase_new = A passphrase for { $name }

# The question asked again, nothing having been typed.
encryption_passphrase_new_empty = A passphrase for { $name }: it cannot be empty

# The button that gives a file's new passphrase, before it is asked again.
encryption_passphrase_next = Next

# The title of the question asking the passphrase that decrypts a file.
encryption_passphrase_of = Passphrase of { $name }

# Why a file was not encrypted or decrypted where no window can ask its passphrase (a script's, an agent's). Skwir is the program's name.
encryption_passphrase_unasked = A passphrase is asked in Skwir's window

# Said once Forget Password removed it from the keyring.
encryption_password_forgotten = The vault's password is forgotten

# The error: why the keyring did not forget it.
encryption_password_not_forgotten = The vault's password was not forgotten: { $error }

# What the Encryption plugin does, in the list of plugins. age and GnuPG are encryption tools.
encryption_plugin_description = Files encrypted with age or GnuPG: what they say without a key, and their contents when you open them

encryption_plugin_title = Encryption

# An error decrypting a file: the keys on this computer, or the passphrase typed, are not those it was encrypted for.
encryption_refused = No key here and no passphrase given opens this file

# A heading of the list of passwords Skwir remembers, in Settings, Privacy: the passwords of vault folders (gocryptfs, Cryptomator).
encryption_remembered_group = Vaults

# What a kept list holds: read by agents.
encryption_remembered_setting = The vaults whose password is kept in the keyring, by a hash of where they are

# Why the Encryption plugin uses the program age, in its list of requirements.
encryption_requires_age = Opens and makes files encrypted with age

# Why the Encryption plugin uses the program gpg (GnuPG), in its list of requirements.
encryption_requires_gpg = Opens and makes files encrypted with GnuPG, and checks signatures

# The button that encrypts an edited file again, after it failed.
encryption_save_again = Try Again

# A notice: a save of an encrypted file being edited could not be encrypted again; the decrypted copy stays.
encryption_save_failed = { $name } was not encrypted again: { $error }. Your changes are kept.

# A setting's title: the file holding the user's own age key (an identity), which opens files encrypted for them.
encryption_setting_age_identity = Your age key file

# A setting's description. age-keygen is a program's name.
encryption_setting_age_identity_description = The file holding your age key, as age-keygen writes it: files encrypted for you open with it.

# More of the description of the setting naming the user's age key file. it: that file.
encryption_setting_age_identity_description_more = Your SSH keys open files encrypted for them without it.

# A switch's title: AI agents may propose decrypting or editing an encrypted file.
encryption_setting_agents = Let agents ask to decrypt files

# The description of the switch that lets AI agents ask to decrypt files.
encryption_setting_agents_description = You allow each request, and type any passphrase yourself.

# More of the description of the switch that lets AI agents ask to decrypt files. It: an agent. whoever runs it: the company whose AI model it is.
encryption_setting_agents_description_more = An agent can read a file once it is decrypted in a folder, and what it reads may be sent to whoever runs it. It never sees a passphrase, nor the copy of a file you edit.

# A setting's title: the program that encrypts files, where both are installed.
encryption_setting_tool = Encrypt files with

# A setting's description.
encryption_setting_tool_description = The program Encrypt uses where both are installed; where one alone is, that one.

# A file's signature in Properties: it does not match the file.
encryption_signature_bad = Bad signature from { $user }: the file changed since it was signed, or the signature is another file's

# A link after a file's signature in Properties: checks it.
encryption_signature_check = Check

# A file's signature in Properties while GnuPG checks it.
encryption_signature_checking = Checking…

encryption_signature_command = Signature in Properties

# Read by agents and in F1's list of actions.
encryption_signature_command_description = Properties' row for one file with an OpenPGP signature beside it (.sig, .asc), or for the signature: whether it is good, and whose

# A file's signature in Properties: checked, made by the key of the person named (name and address), whom the user trusts.
encryption_signature_good = Good signature from { $user }

# The heading of a file's signature in Properties.
encryption_signature_heading = Signature

# The label of a file's signature row in Properties: the kind of signature.
encryption_signature_label = OpenPGP

# A file's signature in Properties: made by an OpenPGP key not in the user's keyring. Not a bad signature.
encryption_signature_missing_key = Signed by key { $id }, which is not here: it cannot be checked

# A file's signature in Properties: checked, made by a key no longer valid.
encryption_signature_old_key = Good signature from { $user }, whose key has expired or been revoked

# A file's signature in Properties: checked, made by a key that names the person, which the user never confirmed is theirs.
encryption_signature_uncertified = Good signature from { $user }, a key you have not certified

# A large file's signature in Properties, before it is checked (it is read whole).
encryption_signature_unchecked = Signed, not checked yet

# A file's signature in Properties: the file beside it holds no signature GnuPG reads.
encryption_signature_unreadable = No signature GnuPG can read

# The title of an encrypted file's preview. age is an encryption tool.
encryption_title_age = Encrypted with age

# The title of an encrypted file's preview. OpenPGP is the format GnuPG writes.
encryption_title_pgp = Encrypted with OpenPGP

# An error decrypting a file. program: age or gpg; said: what the program said, in its own words (often English).
encryption_tool_failed = { $program } could not decrypt it: { $said }

encryption_trash_originals = Move encrypted files' originals to the Trash

# A button beside Undo, once files were encrypted: moves the original files to the Trash.
encryption_trash_originals_button = { $count ->
        [one] Move Original to Trash
       *[other] Move Originals to Trash
    }

# Read by whoever lists the commands.
encryption_trash_originals_description = Move to the Trash the files an Encrypt encrypted, while they are what it read and their encrypted copies are there: its toast's button (plan)

encryption_unlock_command = Unlock vault

# Read by agents and in F1's list of actions. gocryptfs and Cryptomator are programs' names.
encryption_unlock_command_description = Open a gocryptfs vault, its password asked in the window, and show it; a Cryptomator vault is handed to Cryptomator. Only the user unlocks

# A menu item of a vault's file (gocryptfs.conf, vault.cryptomator): opens the vault, asking its password.
encryption_unlock_vault = Unlock Vault

# An error opening a vault. said: what gocryptfs said, in English.
encryption_vault_failed = gocryptfs could not open { $name }: { $said }

# An error locking a vault: it could not be unmounted. said: what the system said, in English.
encryption_vault_in_use = The vault stays open: a program is using it ({ $said })

# Under Remember, while it is on, in the question asking a vault's password: what it means.
encryption_vault_keeping = Once remembered, this vault opens without asking, for you and for any program of your session, while your keyring is open.

# What the desktop's keyring shows for a vault's password Skwir keeps. name: the vault's folder. Skwir is the program's name.
encryption_vault_keyring_label = Skwir: { $name } (vault)

encryption_vault_menu = A vault's menu

# Read by agents and in F1's list of actions.
encryption_vault_menu_description = The context menu's items for a vault's file selected: Forget Password where Skwir keeps its password. Answers from memory

# The error: why the keyring did not keep it.
encryption_vault_not_remembered = The vault's password was not remembered: { $error }

# The title of the field asking a vault's password.
encryption_vault_password = Password of the vault { $name }

# The title of the field asking a vault's password again, the one given being wrong.
encryption_vault_password_wrong = Wrong password for the vault { $name }: try again

# Why a vault was not opened where no window can ask its password (a script's, an agent's). Skwir is the program's name.
encryption_vault_unasked = A vault's password is asked in Skwir's window

# The button that gives a vault's password and opens it.
encryption_vault_unlock_button = Unlock

# An error: the password of a vault was given wrong five times in a row.
encryption_vault_wrong_again = The vault { $name } stays locked: its password was wrong five times

encryption_verify = Check a signature

# Read by agents and in F1's list of actions.
encryption_verify_description = Check the OpenPGP signature beside a file with the keys here: answered where it is called, or from the window shown in Properties when done. No key is fetched

# An error: the file just made was gone at once.
encryption_went_missing = { $name } went missing

# An item of the Encrypt submenu: an encrypted copy that opens with a passphrase, asked next.
encryption_with_passphrase = With a Passphrase…

# The title of the field asking an encrypted file's passphrase again, the one given being wrong.
encryption_wrong_passphrase = Wrong passphrase: try again
