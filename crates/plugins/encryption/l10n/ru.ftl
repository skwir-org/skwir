# Russian catalog of skwir-plugin-encryption, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
encryption_already_there = Имя { $name } уже занято

# draft
encryption_ask_passphrase = Парольная фраза этого зашифрованного файла

# draft
encryption_ask_passphrase_accept = Расшифровать

# draft
encryption_cancelled_decrypt = Отменено: ничего не расшифровано

# draft
encryption_cancelled_encrypt = Отменено: ничего не зашифровано

# draft
encryption_column_contents = Содержимое

# draft
encryption_decrypt_agent = { $count ->
        [one] Когда этот файл будет расшифрован, агент сможет прочитать его и отправить прочитанное тому, кто управляет агентом.
        [few] Когда эти файлы будут расшифрованы, агент сможет прочитать их и отправить прочитанное тому, кто управляет агентом.
        [many] Когда эти файлы будут расшифрованы, агент сможет прочитать их и отправить прочитанное тому, кто управляет агентом.
       *[other] Когда эти файлы будут расшифрованы, агент сможет прочитать их и отправить прочитанное тому, кто управляет агентом.
    }

# draft
encryption_decrypt_button = Расшифровать

# draft
encryption_decrypt_command = Расшифровать сюда

# draft
encryption_decrypt_command_description = Расшифровать каждый файл выделения, зашифрованный с помощью age или OpenPGP, рядом с ним или в `dest`, ключами, которые есть здесь, или парольной фразой, запрошенной в окне (план). Агент запрашивает это, только если настройки разрешают агентам

# draft
encryption_decrypt_here = Расшифровать сюда

# draft
encryption_decrypt_plan = { $count ->
        [1] расшифровать файл
        [one] расшифровать { $count } файл
        [few] расшифровать { $count } файла
        [many] расшифровать { $count } файлов
       *[other] расшифровать { $count } файла
    }

# draft
encryption_decrypt_step = расшифровать { $file } в файл { $into }, который сможет прочитать любой, кто может читать эту папку; «Отменить» переместит его в корзину, где он тоже останется читаемым

# draft
encryption_decrypt_verb = Расшифровать

# draft
encryption_decrypted_step = расшифровано: { $file } в файл { $into }

# draft
encryption_detail_format = Формат

# draft
encryption_detail_key_here = Ключ на этом компьютере

# draft
encryption_detail_opens = Чем открывается

# draft
encryption_edit_changed_there = за это время его изменила другая программа

# draft
encryption_edit_command = Изменить содержимое

# draft
encryption_edit_command_description = Расшифровать зашифрованный файл в личную папку в памяти и открыть его; каждое сохранение снова шифруется тем, чем файл был открыт. Копия принадлежит пользователю, но не агенту, который запрашивает это, только если настройки разрешают агентам

# draft
encryption_edit_done_command = Завершить изменение зашифрованного файла

# draft
encryption_edit_done_command_description = Завершить изменение зашифрованного файла: зашифровать его в последний раз, если он изменился, затем удалить его расшифрованную копию

# draft
encryption_edit_gone = за это время его переместили или удалили

# draft
encryption_edit_left = Сохранены расшифрованные файлы, оставшиеся после изменения { $name }: они не зашифрованы

# draft
encryption_edit_left_show = Показать

# draft
encryption_edit_menu = Изменить содержимое

# draft
encryption_edit_refused = Этот файл нельзя снова зашифровать для всех, кто его открывает: используйте «Расшифровать сюда», а затем «Зашифровать»

# draft
encryption_edit_save_command = Снова зашифровать изменённый файл

# draft
encryption_edit_save_command_description = Сразу же снова зашифровать то, что изменилось в редактируемом зашифрованном файле

# draft
encryption_edit_still_written = другая программа ещё записывает его

# draft
encryption_edit_task = Зашифровать { $name }

# draft
encryption_editing = Изменение { $name }: каждое сохранение снова шифруется. Закрыв файл, нажмите «Готово».

# draft
encryption_editing_done = Готово

# draft
encryption_encrypt_button = Зашифровать

# draft
encryption_encrypt_command = Зашифровать

# draft
encryption_encrypt_command_description = Сделать зашифрованную копию каждого файла выделения или переданных элементов, рядом с ним или в `dest`, с помощью age или GnuPG: для парольной фразы, запрошенной в окне (`passphrase`), для пользователя (`me`) или для получателей (`to`) (план)

# draft
encryption_encrypt_failed = Программе { $program } не удалось зашифровать файл: { $said }

# draft
encryption_encrypt_menu = Зашифровать

# draft
encryption_encrypt_plan = { $count ->
        [1] зашифровать файл
        [one] зашифровать { $count } файл
        [few] зашифровать { $count } файла
        [many] зашифровать { $count } файлов
       *[other] зашифровать { $count } файла
    }

# draft
encryption_encrypt_step = зашифровать { $file } в файл { $into }

# draft
encryption_encrypt_verb = Зашифровать

# draft
encryption_encrypted_step = зашифровано: { $file } в файл { $into }

# draft
encryption_for_me = Для себя

# draft
encryption_forget_password = Забыть пароль хранилища

# draft
encryption_forget_password_description = Удалить из связки ключей пароль, который Skwir хранит для хранилища, указанного его папкой, сначала спросив пользователя в окне

# draft
encryption_forget_password_menu = Забыть пароль

# draft
encryption_format_age_armored = age, в виде текста

# draft
encryption_format_pgp_armored = OpenPGP, в виде текста

# draft
encryption_gocryptfs_not_yet = Открытие хранилищ gocryptfs пока недоступно в { $system }

# draft
encryption_in_a_folder = файл должен находиться в папке

# draft
encryption_key_here_no = Нет

# draft
encryption_key_here_yes = Да

# draft
encryption_lock_all = Заблокировать все хранилища

# draft
encryption_lock_all_description = Заблокировать все открытые хранилища: отключить их, оставив открытыми те, которые использует какая-либо программа

# draft
encryption_lock_command = Заблокировать хранилище

# draft
encryption_lock_command_description = Заблокировать открытое хранилище, указанное его папкой: отключить его, если его не использует какая-либо программа

# draft
encryption_name_a_vault = укажите хранилище: папку с файлом gocryptfs.conf или vault.cryptomator либо сам этот файл

# draft
encryption_name_one_file = укажите один файл

# draft
encryption_no_age_key = Не задан ключ age, открывающий этот файл: выберите свой файл идентификации в разделе «Настройки › Конфиденциальность»

# draft
encryption_no_batchpass = Здесь нельзя передать age парольную фразу: не установлен age-plugin-batchpass, который входит в age 1.3 и новее

# draft
encryption_no_identity_set = Ваш ключ age не задан: выберите свой файл идентификации в разделе «Настройки › Конфиденциальность»

# draft
encryption_no_password_kept = Skwir не хранит пароль для этого хранилища

# draft
encryption_no_pgp_key = Ни один из ваших ключей OpenPGP не открывает этот файл

# draft
encryption_no_recipient = укажите хотя бы одного получателя

# draft
encryption_no_runtime_folder = Нет папки времени выполнения, в которой можно открыть хранилище

# draft
encryption_no_signature = рядом с этим файлом нет подписи

# draft
encryption_no_tool = Не установлен ни age, ни GnuPG

# draft
encryption_not_a_file = { $name } — не файл

# draft
encryption_not_a_folder = { $path } — не папка

# draft
encryption_not_asked = Парольная фраза не введена

# draft
encryption_not_encrypted = Этот файл не зашифрован так, как указывает его тип

# draft
encryption_not_encrypted_file = { $name } — не файл, зашифрованный с помощью age или OpenPGP

# draft
encryption_not_placed = Не удалось поместить { $name } в { $folder }

# draft
encryption_nothing_decrypted = Ничего не расшифровывается, пока вы не сделаете выбор.

# draft
encryption_nothing_encrypted = Ничего не шифруется, пока вы не сделаете выбор.

# draft
encryption_one_lock = укажите что-то одно: `passphrase`, `me` или `to`

# draft
encryption_only_files = { $name } — не файл: пока шифруются только файлы

# draft
encryption_opens_age_key = Ключ age ({ $kind })

# draft
encryption_opens_passphrase = Парольная фраза

# draft
encryption_opens_pgp_hidden = Ключ, который файл не называет

# draft
encryption_opens_pgp_known = Ключ пользователя { $user }, не ваш

# draft
encryption_opens_pgp_unknown = Ключ { $id }, здесь неизвестный

# draft
encryption_opens_pgp_yours = Ваш ключ { $user }

# draft
encryption_opens_ssh = Ключ SSH ({ $kind }), которого здесь нет

# draft
encryption_opens_ssh_yours = Ваш ключ SSH { $file }

# draft
encryption_original_alone = Зашифрованной копии { $name } больше нет: ничего не перемещено

# draft
encryption_original_changed = { $name }: файл изменился после шифрования, ничего не перемещено

# draft
encryption_original_readable = { $count ->
        [one] Исходный файл по-прежнему можно прочитать, в том числе в корзине, пока она не очищена.
        [few] Исходные файлы по-прежнему можно прочитать, в том числе в корзине, пока она не очищена.
        [many] Исходные файлы по-прежнему можно прочитать, в том числе в корзине, пока она не очищена.
       *[other] Исходные файлы по-прежнему можно прочитать, в том числе в корзине, пока она не очищена.
    }

# draft
encryption_originals_unknown = Уже неизвестно, что было зашифровано: переместите исходные файлы в корзину сами

# draft
encryption_passphrase_again = Введите ту же парольную фразу ещё раз для проверки

# draft
encryption_passphrase_differed = Парольные фразы не совпали: новая парольная фраза для { $name }

# draft
encryption_passphrase_new = Новая парольная фраза для { $name }

# draft
encryption_passphrase_new_empty = Новая парольная фраза для { $name }: она не может быть пустой

# draft
encryption_passphrase_next = Далее

# draft
encryption_passphrase_of = Парольная фраза файла { $name }

# draft
encryption_passphrase_unasked = Парольная фраза запрашивается в окне Skwir

# draft
encryption_password_forgotten = Пароль хранилища забыт

# draft
encryption_password_not_forgotten = Не удалось забыть пароль хранилища: { $error }

# draft
encryption_plugin_description = Файлы, зашифрованные с помощью age или GnuPG: что о них известно без ключа и их содержимое, когда вы их открываете

# draft
encryption_plugin_title = Шифрование

# draft
encryption_refused = Ни один ключ на этом компьютере и ни одна введённая парольная фраза не открывает этот файл

# draft
encryption_remembered_setting = Хранилища, пароль которых сохранён в связке ключей, по хешу их расположения

# draft
encryption_requires_age = Открывает и создаёт файлы, зашифрованные с помощью age

# draft
encryption_requires_gpg = Открывает и создаёт файлы, зашифрованные с помощью GnuPG, и проверяет подписи

# draft
encryption_save_again = Повторить

# draft
encryption_save_failed = Не удалось снова зашифровать { $name }: { $error }. Ваши изменения сохранены.

# draft
encryption_setting_age_identity = Файл с вашим ключом age

# draft
encryption_setting_age_identity_description = Файл с вашим ключом age в том виде, в каком его записывает age-keygen: им открываются файлы, зашифрованные для вас.

# draft
encryption_setting_age_identity_description_more = Ваши ключи SSH открывают файлы, зашифрованные для них, и без него.

# draft
encryption_setting_agents = Разрешить агентам запрашивать расшифровку файлов

# draft
encryption_setting_agents_description = Каждый запрос разрешаете вы, и парольные фразы вводите только вы.

# draft
encryption_setting_agents_description_more = Агент может прочитать файл, расшифрованный в папку, и прочитанное может быть отправлено тому, кто управляет агентом. Он никогда не видит парольных фраз и копию файла, который вы изменяете.

# draft
encryption_setting_tool = Чем шифровать файлы

# draft
encryption_setting_tool_description = Программа, которую использует «Зашифровать», если установлены обе; если установлена одна — она.

# draft
encryption_signature_bad = Неверная подпись от { $user }: файл изменился после подписания, или подпись относится к другому файлу

# draft
encryption_signature_check = Проверить

# draft
encryption_signature_checking = Проверка…

# draft
encryption_signature_command = Подпись в Свойствах

# draft
encryption_signature_command_description = Строка Свойств для файла с подписью OpenPGP рядом (.sig, .asc) или для самой подписи: верна ли она и чья

# draft
encryption_signature_good = Верная подпись от { $user }

# draft
encryption_signature_heading = Подпись

# draft
encryption_signature_label = OpenPGP

# draft
encryption_signature_missing_key = Подписано ключом { $id }, которого здесь нет: подпись нельзя проверить

# draft
encryption_signature_old_key = Верная подпись от { $user }, но срок действия ключа истёк или ключ отозван

# draft
encryption_signature_uncertified = Верная подпись от { $user }, ключ которого вы не заверили

# draft
encryption_signature_unchecked = Подписано, ещё не проверено

# draft
encryption_signature_unreadable = Нет подписи, которую может прочитать GnuPG

# draft
encryption_title_age = Зашифровано с помощью age

# draft
encryption_title_pgp = Зашифровано с помощью OpenPGP

# draft
encryption_tool_failed = Программе { $program } не удалось расшифровать файл: { $said }

# draft
encryption_trash_originals = Переместить в корзину исходные файлы зашифрованных

# draft
encryption_trash_originals_button = { $count ->
        [one] Исходный файл — в корзину
        [few] Исходные файлы — в корзину
        [many] Исходные файлы — в корзину
       *[other] Исходные файлы — в корзину
    }

# draft
encryption_trash_originals_description = Переместить в корзину файлы, зашифрованные действием «Зашифровать», пока они такие, какими были прочитаны, и их зашифрованные копии на месте: кнопка его уведомления (план)

# draft
encryption_unlock_command = Разблокировать хранилище

# draft
encryption_unlock_command_description = Открыть хранилище gocryptfs, запросив его пароль в окне, и показать его; хранилище Cryptomator передаётся программе Cryptomator. Разблокировать может только пользователь

# draft
encryption_unlock_vault = Разблокировать хранилище

# draft
encryption_vault_failed = gocryptfs не удалось открыть { $name }: { $said }

# draft
encryption_vault_in_use = Хранилище остаётся открытым: его использует программа ({ $said })

# draft
encryption_vault_keeping = Если пароль запомнить, это хранилище будет открываться без вопросов — для вас и любой программы вашего сеанса, пока открыта ваша связка ключей.

# draft
encryption_vault_keyring_label = Skwir: { $name } (хранилище)

# draft
encryption_vault_not_remembered = Не удалось запомнить пароль хранилища: { $error }

# draft
encryption_vault_password = Пароль хранилища { $name }

# draft
encryption_vault_password_wrong = Неверный пароль хранилища { $name }: попробуйте ещё раз

# draft
encryption_vault_unasked = Пароль хранилища запрашивается в окне Skwir

# draft
encryption_vault_unlock_button = Разблокировать

# draft
encryption_vault_wrong_again = Хранилище { $name } остаётся заблокированным: пять раз введён неверный пароль

# draft
encryption_verify = Проверить подпись

# draft
encryption_verify_description = Проверить подпись OpenPGP рядом с файлом ключами, которые есть здесь: ответ приходит туда, откуда сделан вызов, а при вызове из окна по готовности показывается в Свойствах. Никакие ключи не загружаются

# draft
encryption_went_missing = Файл { $name } исчез

# draft
encryption_with_passphrase = С парольной фразой…

# draft
encryption_wrong_passphrase = Неверная парольная фраза: попробуйте ещё раз

# draft
encryption_remembered_group = Хранилища

# draft
encryption_vault_menu = Меню хранилища

# draft
encryption_vault_menu_description = Пункты контекстного меню выбранного файла хранилища: «Забыть пароль», если Skwir хранит его пароль. Отвечает по памяти
