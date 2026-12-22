# Russian catalog of skwir-plugin-remote, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
remote_address_bad_device = { $text } — не имя устройства

# draft
remote_address_bad_port = { $port } — не номер порта

# draft
remote_address_bad_remote = { $name } — не имя хранилища

# draft
remote_address_bad_server = { $host } — не имя сервера

# draft
remote_address_bad_ssh_user = { $user }: такое имя пользователя нельзя передать ssh

# draft
remote_address_bad_user = { $user } — не имя пользователя

# draft
remote_address_device_user = { $text }: в адресе устройства не указывают пользователя

# draft
remote_address_ipv6 = { $text }: адрес IPv6 не закрыт скобкой ]

# draft
remote_address_no_protocol = { $text }: не указан протокол

# draft
remote_address_no_server = { $text }: не указан сервер

# draft
remote_address_no_slashes = { $text }: перед сервером нужны знаки //

# draft
remote_address_not_protocol = Skwir не поддерживает протокол { $scheme }

# draft
remote_address_password = в адресе не указывают пароль: его запросит сервер

# draft
remote_ask_connect = Подключиться

# draft
remote_ask_password = Пароль

# draft
remote_bucket_label = { $bucket } ({ $profile })

# draft
remote_cancelled = отменено

# draft
remote_chosen_data = Выбор миниатюр для каждой удалённой папки, по её адресу

# draft
remote_configure_add_as_server = Добавить как сервер…

# draft
remote_configure_add_record = Добавить сервер

# draft
remote_configure_add_server = Добавить сервер…

# draft
remote_configure_add_server_description = Добавить сервер — хранилище rclone (облако, S3, WebDAV, SFTP и ещё семьдесят видов) — в форме, которую заполняет пользователь; начальные значения можно передать, но секреты — никогда

# draft
remote_configure_add_server_menu = Добавить сервер…

# draft
remote_configure_added = Сервер { $server } добавлен

# draft
remote_configure_added_obscured = Сервер { $server } добавлен. rclone лишь маскирует свои секреты: зашифровать его конфигурацию?

# draft
remote_configure_answers = { $server } отвечает

# draft
remote_configure_at_login = Подключать при входе в систему

# draft
remote_configure_at_login_encrypted = { $count ->
        [1] { $remotes } подключается при входе в систему, а с зашифрованной конфигурацией это невозможно: некому ввести её пароль. Сначала выключите «Подключать при входе в систему».
       *[other] { $remotes } подключаются при входе в систему, а с зашифрованной конфигурацией это невозможно: некому ввести её пароль. Сначала выключите для них «Подключать при входе в систему».
    }

# draft
remote_configure_at_login_failed = Не удалось настроить подключение { $server } при входе в систему: { $error }

# draft
remote_configure_at_login_on = Подключать при входе в систему ✓

# draft
remote_configure_at_login_which = при входе в систему подключаются только хранилища rclone и серверы SFTP

# draft
remote_configure_bookmark_stays = его закладка осталась: { $error }

# draft
remote_configure_connect_at_login = Подключать при входе в систему

# draft
remote_configure_connect_at_login_description = Поручить диспетчеру служб системы подключать сервер, когда пользователь входит в систему (пользовательский юнит systemd, агент запуска, задача при входе), или отменить это; подключает его и сейчас. Только то, что при входе ничего не спрашивает: хранилище rclone из незашифрованной конфигурации, сервер SFTP со входом по ключу

# draft
remote_configure_connects_at_login = { $server } подключается при входе в систему

# draft
remote_configure_copied_what = публичная ссылка

# draft
remote_configure_copy_public_link = Копировать публичную ссылку

# draft
remote_configure_does_not_answer = { $server } не отвечает: { $error }

# draft
remote_configure_edit_server = Изменить сервер…

# draft
remote_configure_edit_server_description = Изменить сервер в его форме: хранилище rclone или сервер, добавленный по адресу

# draft
remote_configure_edit_server_menu = Изменить сервер…

# draft
remote_configure_encrypt = Зашифровать конфигурацию rclone…

# draft
remote_configure_encrypt_accept = Зашифровать

# draft
remote_configure_encrypt_again = Пароль ещё раз

# draft
remote_configure_encrypt_button = Зашифровать…

# draft
remote_configure_encrypt_description = Зашифровать файл конфигурации rclone, где секреты хранилищ лишь замаскированы, паролем, который вводит пользователь и может сохранить в связке ключей

# draft
remote_configure_encrypt_intro = rclone хранит ключи и пароли своих хранилищ в файле конфигурации, лишь маскируя их: ими может воспользоваться любой, кто прочитает файл. Зашифрованный файл открывается паролем.

# draft
remote_configure_encrypt_keep = Сохранить в связке ключей

# draft
remote_configure_encrypt_keep_help = Тогда Skwir открывает конфигурацию без вопросов. rclone в терминале спрашивает пароль или читает его из RCLONE_CONFIG_PASS.

# draft
remote_configure_encrypt_password = Пароль

# draft
remote_configure_encrypt_title = Зашифровать конфигурацию rclone

# draft
remote_configure_encrypted = Конфигурация rclone зашифрована

# draft
remote_configure_encrypted_already = конфигурация rclone уже зашифрована

# draft
remote_configure_finish = Завершить настройку…

# draft
remote_configure_forget_password = Забыть пароль

# draft
remote_configure_keep_as_server = Сохранить как сервер

# draft
remote_configure_keep_as_server_description = Сделать адрес удалённой папки сервером раздела «Сеть», который хранится в списке Skwir или в сетевых папках KDE под именем своей закладки; сама закладка, если она есть, убирается

# draft
remote_configure_keep_as_server_item = Сохранить как сервер

# draft
remote_configure_keep_as_server_menu = Предложить «Сохранить как сервер» в меню места

# draft
remote_configure_keep_as_server_menu_description = Пункт «Сохранить как сервер» для места боковой панели с адресом удалённой папки, который ещё не стал сервером (например, закладки). Отвечает по памяти

# draft
remote_configure_kept_as_server = { $server } теперь сервер раздела «Сеть» и хранится { $kept }

# draft
remote_configure_kept_by_tools = { $protocol }: такие серверы хранят rclone или инструменты AWS

# draft
remote_configure_kept_elsewhere = { $server } хранится { $kept }: изменить его можно там

# draft
remote_configure_kept_stays = То, что Skwir хранил для { $server }, осталось: { $error }

# draft
remote_configure_key_login = Настроить вход по ключу…

# draft
remote_configure_key_login_failed = Не удалось настроить вход по ключу на { $server }: { $error }

# draft
remote_configure_key_login_sftp = вход по ключу есть только в ssh: он доступен лишь для серверов SFTP

# draft
remote_configure_mount_options = Параметры подключения…

# draft
remote_configure_mount_options_button = Параметры подключения…

# draft
remote_configure_mount_options_description = Выбрать, как сервер будет подключён в следующий раз: только для чтения, кеш файлов и ограничение скорости rclone, сжатие sshfs

# draft
remote_configure_moved_off_login = { $server } больше не подключается при входе в систему: его адрес изменился

# draft
remote_configure_nearby_menu = Меню сервера поблизости

# draft
remote_configure_nearby_menu_description = Пункты контекстного меню для одного сервера, выделенного в месте «Устройства рядом»: «Добавить как сервер…» с формой, где уже указаны объявленные им имя и адрес, если такого адреса нет ни у одного сервера. Отвечает по памяти

# draft
remote_configure_no_longer_at_login = { $server } больше не подключается при входе в систему

# draft
remote_configure_no_options = ни один инструмент, которым Skwir подключает { $protocol }, не принимает параметров

# draft
remote_configure_no_public_link = Не удалось создать публичную ссылку: { $error }

# draft
remote_configure_not_done = { $done ->
        [added] Не удалось добавить сервер: { $error }
        [saved] Не удалось сохранить сервер: { $error }
        [signed_in] Не удалось войти на сервер: { $error }
        [tested] Не удалось проверить сервер: { $error }
        [kept] Не удалось сохранить адрес как сервер: { $error }
       *[removed] Не удалось удалить сервер: { $error }
    }

# draft
remote_configure_not_encrypted = Не удалось зашифровать конфигурацию rclone: { $error }

# draft
remote_configure_not_remote = это не в удалённой папке

# draft
remote_configure_nothing_to_link = не на что создать ссылку

# draft
remote_configure_options_not_at_login = Параметры подключения сохранены, но при входе в систему сервер подключается как прежде: { $error }

# draft
remote_configure_options_saved = { $server }: параметры будут применены при следующем подключении

# draft
remote_configure_options_unsaved = Не удалось сохранить параметры подключения: { $error }

# draft
remote_configure_password_stays = Пароль, который Skwir хранит для { $server }, остался в связке ключей: { $error }

# draft
remote_configure_passwords_differ = Пароли не совпадают

# draft
remote_configure_public_link = Копировать публичную ссылку

# draft
remote_configure_public_link_description = Создать публичную ссылку на файл в хранилище, которое умеет их создавать (ссылка для общего доступа в облаке), и поместить её в буфер обмена

# draft
remote_configure_public_link_menu = Предложить публичную ссылку в контекстном меню

# draft
remote_configure_public_link_menu_description = Пункт контекстного меню «Копировать публичную ссылку» для файла в хранилище, которое умеет их создавать. Отвечает по памяти

# draft
remote_configure_reconnect = Войти снова…

# draft
remote_configure_reconnect_description = Снова войти в хранилище rclone через браузер, если его доступ истёк или был отозван

# draft
remote_configure_record_kept = { $kind } · { $kept }

# draft
remote_configure_record_kind = Тип

# draft
remote_configure_record_name = Имя

# draft
remote_configure_record_unfinished = { $kind } · { $kept } · настройка не завершена

# draft
remote_configure_remove = Удалить

# draft
remote_configure_remove_intro = Skwir забудет сервер, который хранится { $kept }. Содержимое сервера останется на месте, а если добавить его снова, он вернётся.

# draft
remote_configure_remove_intro_password = Skwir забудет сервер, который хранится { $kept }, и его пароль из связки ключей. Содержимое сервера останется на месте, а если добавить его снова, он вернётся.

# draft
remote_configure_remove_server = Удалить сервер…

# draft
remote_configure_remove_server_description = Удалить сервер после подтверждения пользователя оттуда, где он хранится (конфигурация rclone, список Skwir, сетевые папки KDE), вместе с его параметрами подключения и записью о подключении при входе в систему; содержимое сервера остаётся на месте

# draft
remote_configure_remove_server_menu = Удалить сервер…

# draft
remote_configure_remove_title = Удалить { $server }?

# draft
remote_configure_removed = Сервер { $server } удалён

# draft
remote_configure_saved = Сервер { $server } сохранён

# draft
remote_configure_server_records = Серверы

# draft
remote_configure_server_records_description = Все серверы, как их показывают Настройки: имя, тип и место хранения каждого, что делает его строка и изменяет ли его Skwir (`fixed`: его изменяет другая программа)

# draft
remote_configure_servers = Серверы

# draft
remote_configure_servers_description = Серверы раздела «Сеть» боковой панели; каждый изменяется там, где хранится.

# draft
remote_configure_servers_description_more = Добавленные по адресу находятся в списке Skwir или в сетевых папках KDE, а хранилища rclone — в конфигурации самого rclone, где их находит и rclone в терминале.

# draft
remote_configure_setup_key_login = Настроить вход по ключу…

# draft
remote_configure_setup_key_login_description = Разрешить ssh входить на сервер SFTP по ключу, без пароля: ключ от агента ssh, ключ пользователя по умолчанию или новый; его открытая часть добавляется к авторизованным ключам сервера, когда пользователь выберет ключ

# draft
remote_configure_sign_in_again = Войти снова…

# draft
remote_configure_signed_in = { $server }: вход снова выполнен

# draft
remote_configure_stays_mounted = папка осталась подключённой: { $error }

# draft
remote_configure_test = Проверить

# draft
remote_configure_test_server = Проверить сервер

# draft
remote_configure_test_server_description = Прочитать верхний уровень хранилища rclone, как при подключении, и сообщить, отвечает ли оно

# draft
remote_configure_test_server_menu = Проверить сервер

# draft
remote_configure_turned_off = удалённые папки выключены

# draft
remote_configure_unknown_server = нет известного сервера с адресом { $address }

# draft
remote_configure_window_needed = это заполняется в форме в окне Skwir: сначала откройте его

# draft
remote_connect = Подключиться к серверу

# draft
remote_connect_description = Открыть удалённую папку по её адресу (sftp://, smb://, dav://, ftp://, nfs://, afp://, rclone://)

# draft
remote_connecting = Подключение…

# draft
remote_connectors = Инструменты, открывающие адреса

# draft
remote_connectors_description = Инструменты, которые подключают адреса sftp://, smb:// и другие; установленные пробуются в этом порядке: sshfs, kmtp (телефон, занятый KDE), gvfs, kio, rclone, fstab.

# draft
remote_connectors_description_more = В рабочей среде KDE инструмент kio идёт раньше gvfs.

# draft
remote_device_held = { $count ->
        [1] { $programs } уже использует это устройство
       *[other] { $programs } уже используют это устройство
    }, а работать с { $device ->
        [phone] телефоном
       *[camera] камерой
    } может только одна программа одновременно. Закройте { $count ->
        [1] { $programs }
       *[other] их
    } и повторите попытку.

# draft
remote_device_held_through = { $count ->
        [1] { $programs } уже использует это устройство
       *[other] { $programs } уже используют это устройство
    }, а работать с { $device ->
        [phone] телефоном
       *[camera] камерой
    } может только одна программа одновременно. Skwir открыл бы его через { $holder }, но { $why }; иначе закройте { $count ->
        [1] { $programs }
       *[other] их
    } и повторите попытку.

# draft
remote_device_not_mounted = Не подключено. Нажмите, чтобы подключить и открыть.

# draft
remote_disconnect = Отключиться

# draft
remote_disconnect_description = Отключить удалённую папку: панели, где она открыта, сообщат об этом и снова покажут её после подключения

# draft
remote_disconnected = Отключено: { $name }

# draft
remote_disconnected_kept = Отключено: { $name }. { $count ->
        [one] { $count } ещё не отправленный файл остаётся
        [few] { $count } ещё не отправленных файла остаются
        [many] { $count } ещё не отправленных файлов остаются
       *[other] { $count } ещё не отправленного файла остаётся
    } в кеше rclone до следующего подключения

# draft
remote_disconnecting = Отключение…

# draft
remote_forget_password = Забыть пароль

# draft
remote_forget_password_description = Удалить из связки ключей пароль сервера, сохранённый Skwir (но не сохранённый другой программой), сначала спросив пользователя в окне

# draft
remote_forget_password_menu = Забыть пароль

# draft
remote_fstab = подключения системы

# draft
remote_fstab_administrator = папку подключила система: отключить её может только администратор

# draft
remote_fstab_linux_only = fstab читается только в Linux

# draft
remote_fstab_no_entry = в /etc/fstab нет записи для этого адреса, которую вам разрешено подключить

# draft
remote_fstab_not_mounted = система не подключила { $folder }: возможно, она ещё пытается

# draft
remote_gvfs_camera_label = { $device } (камера)

# draft
remote_gvfs_connect_to = Подключиться к { $host }?

# draft
remote_gvfs_device_silent = устройство не ответило за { $seconds ->
        [one] { $seconds } секунду
        [few] { $seconds } секунды
        [many] { $seconds } секунд
       *[other] { $seconds } секунды
    }

# draft
remote_gvfs_ios_label = { $device } (iOS)

# draft
remote_gvfs_linux_only = GVfs работает только в Linux

# draft
remote_gvfs_mtp_label = { $device } (MTP)

# draft
remote_gvfs_no_address = GVfs не сообщает адрес этого подключения

# draft
remote_gvfs_no_bridge = GVfs подключил { $address }, но его мост FUSE не запущен: установлен ли gvfsd-fuse?

# draft
remote_gvfs_no_folder = GVfs подключил { $address }, но папки этого подключения нет

# draft
remote_gvfs_other_label = { $host } ({ $kind })

# draft
remote_gvfs_proxy_user = GVfs спрашивает имя пользователя не для сервера, а для прокси, и Skwir не может его запросить

# draft
remote_gvfs_server_silent = нет ответа от { $host } в течение { $seconds ->
        [one] { $seconds } секунды
        [few] { $seconds } секунд
        [many] { $seconds } секунд
       *[other] { $seconds } секунды
    }

# draft
remote_gvfs_without_bridge = GVfs работает без своего моста FUSE (gvfsd-fuse)

# draft
remote_gvfs_you_cancelled = вы отменили подключение

# draft
remote_half_made = { $name }: настройка не завершена. Выберите «Завершить настройку…» в меню этого хранилища

# draft
remote_keys_already_there = по пути { $path } уже есть ключ

# draft
remote_keys_comment_line = комментарий ключа занимает одну строку

# draft
remote_keys_form_accept = Настроить

# draft
remote_keys_form_again = Парольная фраза ещё раз

# draft
remote_keys_form_intro = Открытая часть вашего ключа добавляется к авторизованным ключам сервера, после чего ssh входит с ним без пароля. Закрытая часть никогда не покидает этот компьютер. Пароль сервера спрашивается один раз.

# draft
remote_keys_form_key = Ключ

# draft
remote_keys_form_passphrase = Парольная фраза нового ключа

# draft
remote_keys_form_passphrase_help = Шифрует новый ключ: спрашивается при его использовании, если ключа нет у агента. Если она не нужна, оставьте поле пустым.

# draft
remote_keys_form_title = Настроить вход по ключу на { $server }

# draft
remote_keys_had_it = На { $server } этот ключ уже есть: ssh входит с ним

# draft
remote_keys_in_agent = { $key }, в агенте ssh

# draft
remote_keys_in_file = { $key }, в { $file }

# draft
remote_keys_key = { $comment } ({ $kind })

# draft
remote_keys_keygen_failed = сбой ssh-keygen: { $said }

# draft
remote_keys_keygen_no_passphrase = ssh-keygen не получил парольную фразу

# draft
remote_keys_keygen_no_public = ssh-keygen не записал открытый ключ

# draft
remote_keys_new = Новый ключ

# draft
remote_keys_new_made_in = Создаётся в { $folder }

# draft
remote_keys_no_home = нет домашней папки для ключей ssh

# draft
remote_keys_no_runtime = нет папки времени выполнения

# draft
remote_keys_no_such_key = такого ключа нет

# draft
remote_keys_none_chosen = ключ не выбран

# draft
remote_keys_none_offered = ssh не предлагает ни одного ключа, а новый заменил бы тот, что уже есть по пути { $path }

# draft
remote_keys_not_added = сервер не смог добавить ключи: { $why }

# draft
remote_keys_not_added_unsaid = сервер не смог добавить ключи и не сообщил почему

# draft
remote_keys_not_taken = Ключ добавлен на { $server }, но ssh не входит с ним: возможно, сервер не принимает ключи

# draft
remote_keys_passphrases_differ = Парольные фразы не совпадают

# draft
remote_keys_refused = сервер отклонил ключи: { $said }

# draft
remote_keys_set_up = Вход по ключу настроен на { $server }

# draft
remote_keys_sftp_only = вход по ключу настраивается для серверов SFTP

# draft
remote_keys_unread = не удалось прочитать авторизованные ключи сервера: { $said }

# draft
remote_kio_could_not = KIO не удалось открыть адрес: { $reason }

# draft
remote_kio_could_not_open = KIO не удалось открыть адрес

# draft
remote_kio_keeps = KIO не отключает свои папки до конца сеанса

# draft
remote_kio_linux_only = папки KIO (kio-fuse) есть только в Linux

# draft
remote_kio_no_answer = kio-fuse не ответил

# draft
remote_kio_no_folder = kio-fuse выполнил подключение, но его папки нет

# draft
remote_kio_opens_no = KIO не открывает адреса { $protocol }

# draft
remote_kmtp_not_held = этот телефон не занят службой kmtpd из KDE

# draft
remote_kmtpd = kmtpd из KDE

# draft
remote_kmtpd_linux_only = kmtpd из KDE доступен только в Linux

# draft
remote_login_needs_password = серверу нужен пароль или парольная фраза ключа, а при входе в систему их некому ввести (без вопросов можно войти только с ключом из агента ssh или с ключом без парольной фразы)

# draft
remote_login_no_folder = нет папки, куда подключить

# draft
remote_login_no_runtime = нет папки времени выполнения, куда подключить

# draft
remote_login_not_reached = не удалось связаться с сервером и проверить, можно ли войти на него без вопросов: { $why }

# draft
remote_login_rclone_encrypted = конфигурация rclone зашифрована, а при входе в систему некому ввести её пароль

# draft
remote_login_rclone_no_remote = в конфигурации rclone нет хранилища { $remote }

# draft
remote_login_rclone_not_yet = Подключение хранилищ rclone пока недоступно в { $system }

# draft
remote_login_rclone_remotes_only = при входе в систему через rclone подключается только хранилище из его конфигурации (rclone://name/): пароль сервера некому ввести

# draft
remote_login_sshfs_sftp_only = sshfs подключает только адреса SFTP

# draft
remote_login_unknown_host = ssh ещё не знает подлинность сервера: сначала подключитесь к нему один раз

# draft
remote_lost = Соединение потеряно: откройте папку, чтобы подключиться снова

# draft
remote_macfuse_missing = macFUSE или FUSE-T не установлен

# draft
remote_mount_options_menu = Параметры подключения…

# draft
remote_mounter_connected_already = уже подключено

# draft
remote_mounter_ended = программа завершилась ({ $status })

# draft
remote_mounter_no_runtime_folder = нет папки времени выполнения, куда подключить

# draft
remote_mounter_no_runtime_folder_at_all = нет папки времени выполнения

# draft
remote_mounter_nothing_mounted = программа сообщила о подключении, но там ничего не подключено

# draft
remote_mounter_trust = Подключиться к этому серверу?

# draft
remote_mounter_used_by = { $count ->
        [1] { $programs } использует эту папку
       *[other] { $programs } используют эту папку
    }

# draft
remote_mounter_used_by_another = эту папку использует другая программа

# draft
remote_mounter_you_cancelled = вы отменили подключение

# draft
remote_nearby_browser_failed = { $finder }: { $error }

# draft
remote_nearby_empty = Серверов поблизости не найдено

# draft
remote_nearby_empty_detail = Здесь появляются серверы, которые объявляют о себе в этой сети (сетевое хранилище, Mac, компьютер с Windows). Их находят Avahi и wsdd, пока показано это место.

# draft
remote_nearby_failures = { $first }; { $then }

# draft
remote_nearby_no_runtime = нет папки времени выполнения

# draft
remote_nearby_none_answers = Серверы поблизости находят Avahi или wsdd, но ни один из них здесь не отвечает ({ $why })

# draft
remote_nearby_not_yet = Поиск серверов поблизости пока недоступен в { $system }

# draft
remote_nearby_server_kind = Сервер { $protocol }

# draft
remote_nearby_title = Устройства рядом
    .gender = masculine
    .genitive = Устройств рядом
    .accusative = Устройства рядом
    .in = среди Устройств рядом

# draft
remote_nearby_wsdd_ended = wsdd завершился сразу после запуска ({ $status }): возможно, эта версия слишком старая и не умеет искать серверы

# draft
remote_nearby_wsdd_no_start = не удалось запустить wsdd

# draft
remote_needs_gio = Открытие адресов через GVfs, удалённые папки рабочей среды

# draft
remote_needs_kmtp = Открытие телефона, занятого службой kmtpd из KDE

# draft
remote_needs_rclone = Открытие хранилищ rclone и других адресов

# draft
remote_needs_sshfs = Открытие адресов SFTP через ваш ssh

# draft
remote_no_password_kept = Skwir не хранит пароль для { $server }

# draft
remote_no_tool = ни один известный Skwir инструмент не открывает адреса { $protocol }

# draft
remote_not_disconnected = Не удалось отключить { $name }: { $error }

# draft
remote_not_installed = программа { $program } не установлена

# draft
remote_not_mounted_there = там не подключена никакая удалённая папка

# draft
remote_nothing_installed = ни один установленный инструмент не может это открыть: { $why }

# draft
remote_options_bandwidth = Ограничение скорости

# draft
remote_options_bandwidth_help = Для rclone: 10M или отдельно отправка и загрузка: 10M:1M; пусто — без ограничения

# draft
remote_options_bandwidth_refused = Укажите скорость, например 10M или 512k, либо отдельно отправку и загрузку: 10M:1M

# draft
remote_options_cache = Кеш файлов

# draft
remote_options_cache_automatic = автоматически

# draft
remote_options_cache_automatic_detail = { $cache } для этого сервера: { $why ->
        [wraps] он шифрует или объединяет другие хранилища, и режим full сохранял бы их файлы на этом диске
        [near] он находится в локальной сети
       *[far] прочитанное читается повторно с этого диска
    }

# draft
remote_options_cache_full = Прочитанное и записанное хранится на этом диске один час: повторно читается с него, отправляется после закрытия файла, при сбое отправляется ещё раз

# draft
remote_options_cache_help = Что из файлов rclone хранит на этом диске

# draft
remote_options_cache_minimal = Каждое чтение обращается к серверу; файл, записанный целиком, оказывается на сервере сразу после закрытия

# draft
remote_options_cache_off = На этом диске ничего не хранится: некоторые программы не смогут записывать файлы

# draft
remote_options_cache_writes = Записанные файлы хранятся на этом диске и отправляются после закрытия; каждое чтение обращается к серверу

# draft
remote_options_compression = Сжатие

# draft
remote_options_compression_help = ssh сжимает передаваемые данные (sshfs): быстрее в медленной сети, медленнее в быстрой

# draft
remote_options_data = Параметры подключения, выбранные для каждого сервера, по его адресу

# draft
remote_options_intro = Применяются при следующем подключении через rclone или sshfs. GVfs и KIO подключают так, как принято в рабочей среде.

# draft
remote_options_read_only = Только для чтения

# draft
remote_options_read_only_help = Ни одна программа не сможет туда записывать

# draft
remote_options_save = Сохранить

# draft
remote_options_title = Параметры подключения { $server }

# draft
remote_password_for = Пароль для { $label }

# draft
remote_password_forgotten = Пароль забыт

# draft
remote_password_not_forgotten = Не удалось забыть пароль: { $error }

# draft
remote_password_not_kept = Не удалось запомнить пароль: { $why }

# draft
remote_plugin_description = Открывать адреса SFTP, SMB, WebDAV, FTP, NFS и rclone как папки через sshfs, GVfs, rclone или подключения системы; телефоны и камеры — через GVfs

# draft
remote_plugin_title = Удалённые папки

# draft
remote_provider_agent_connects = Агент просит подключиться к { $host }

# draft
remote_provider_agent_connects_detail = Он просит открыть { $address }. При подключении сервер узнает, кто вы.

# draft
remote_provider_agent_opens = Агент просит открыть { $label }

# draft
remote_provider_agent_opens_detail = Он просит открыть { $address }.

# draft
remote_provider_camera_on = Камера показывает свои файлы, пока она включена.

# draft
remote_provider_connecting = Подключение к { $label }…

# draft
remote_provider_not_allowed = вы не разрешили это

# draft
remote_provider_not_connected = Не удалось подключиться к { $label }: { $error }

# draft
remote_provider_not_opened = Не удалось открыть { $label }: { $error }

# draft
remote_provider_opening = Открытие { $label }…

# draft
remote_provider_phone_unlocked = Телефон показывает свои файлы, когда он разблокирован.

# draft
remote_provider_quitting = Skwir завершает работу

# draft
remote_provider_window_asks = Если сервер запросит пароль или подтверждение доверия при первом подключении, вопрос появится в окне.

# draft
remote_rclone_add = Добавить

# draft
remote_rclone_add_kind = Добавить { $kind }

# draft
remote_rclone_add_server = Добавить сервер

# draft
remote_rclone_add_server_intro = Сервер по его адресу хранится в списке Skwir или в сетевых папках KDE, а хранилище rclone — в конфигурации самого rclone, где его находит и rclone в терминале.

# draft
remote_rclone_answer = Ответ

# draft
remote_rclone_config_open = Открыть

# draft
remote_rclone_config_password = Пароль конфигурации rclone

# draft
remote_rclone_config_unsaid = rclone не сообщил, где находится его конфигурация

# draft
remote_rclone_connected_already = уже подключено

# draft
remote_rclone_connection_refused = сервер отклонил соединение

# draft
remote_rclone_continue = Продолжить

# draft
remote_rclone_edit = Изменить { $remote }

# draft
remote_rclone_include = Использовать { $remote }

# draft
remote_rclone_keep_it = Оставить

# draft
remote_rclone_keeps_no_link = { $path }: rclone не сохраняет ссылки

# draft
remote_rclone_kind_detail = { $kind }: хранилище rclone

# draft
remote_rclone_kind_field = Тип хранилища

# draft
remote_rclone_login_refused = сервер отклонил вход (неверный пароль?)

# draft
remote_rclone_login_refused_rc = вход отклонён

# draft
remote_rclone_mount_late = rclone не успел выполнить подключение

# draft
remote_rclone_name = Имя

# draft
remote_rclone_name_end = Имя хранилища не может заканчиваться пробелом

# draft
remote_rclone_name_help = Как его называют боковая панель и rclone: буквы a–z, цифры и знаки _ - . +

# draft
remote_rclone_name_letters = Имя хранилища может содержать только буквы, цифры, пробелы и знаки _ - . + @

# draft
remote_rclone_name_needed = Хранилищу нужно имя

# draft
remote_rclone_name_start = Имя хранилища не может начинаться с - или пробела

# draft
remote_rclone_name_taken = В rclone уже есть хранилище { $remote }

# draft
remote_rclone_next = Далее

# draft
remote_rclone_no_answer = { $remote } не отвечает

# draft
remote_rclone_no_kind = в rclone нет типа хранилища { $kind }

# draft
remote_rclone_no_link = rclone не создал ссылку

# draft
remote_rclone_no_log_folder = нет папки для его журнала

# draft
remote_rclone_no_mounts_folder = нет папки, куда подключить

# draft
remote_rclone_no_option = у { $kind } нет параметра { $option }

# draft
remote_rclone_no_reason = причина не указана

# draft
remote_rclone_no_remote = нет подключённых хранилищ

# draft
remote_rclone_no_remote_named = в конфигурации rclone нет хранилища { $remote }

# draft
remote_rclone_no_runtime_folder = нет папки времени выполнения

# draft
remote_rclone_no_such_host = имя сервера не найдено

# draft
remote_rclone_no_such_name = rclone не принимает такое имя

# draft
remote_rclone_no_such_remote = в конфигурации rclone нет такого хранилища

# draft
remote_rclone_not_asked = папку подключил не Skwir, поэтому запросить rclone нельзя

# draft
remote_rclone_not_obscured = rclone не замаскировал пароль

# draft
remote_rclone_not_ours = папку подключил не Skwir, поэтому он не может её отключить

# draft
remote_rclone_not_reached = не удалось связаться с rclone, чтобы отключить папку

# draft
remote_rclone_not_serving = rclone не начал предоставлять доступ к своей конфигурации

# draft
remote_rclone_ok = OK

# draft
remote_rclone_on_remotes = Поверх других хранилищ

# draft
remote_rclone_option_advanced = { $option } — расширенный параметр: его задаёт пользователь в окне

# draft
remote_rclone_option_secret = { $option } — секрет: его вводит пользователь в окне

# draft
remote_rclone_provider = Поставщик

# draft
remote_rclone_rc_login = rclone отклонил { $method }: вход отклонён

# draft
remote_rclone_rc_no_http = ответ rclone на { $method } не является ответом HTTP

# draft
remote_rclone_rc_refused = rclone отклонил { $method }: { $why }

# draft
remote_rclone_remove = Удалить

# draft
remote_rclone_remove_intro = Конфигурация rclone забудет { $remote }. Содержимое хранилища останется на месте, а если добавить его снова, оно вернётся.

# draft
remote_rclone_remove_mounted_intro = Конфигурация rclone забудет { $remote }. Содержимое хранилища останется на месте, а если добавить его снова, оно вернётся. Сначала Skwir отключит его.

# draft
remote_rclone_remove_title = Удалить { $remote }?

# draft
remote_rclone_save = Сохранить

# draft
remote_rclone_scheme = rclone не открывает адреса { $scheme }

# draft
remote_rclone_server_label = { $name } ({ $kind })

# draft
remote_rclone_set_up = Настроить { $remote }

# draft
remote_rclone_sign_in = Войти в { $remote }

# draft
remote_rclone_sign_in_page = Открыть страницу входа

# draft
remote_rclone_sign_in_waiting = Завершите вход в браузере: rclone ждёт ответа. Если страница не открылась, откройте её отсюда.

# draft
remote_rclone_stopped = rclone завершил работу

# draft
remote_rclone_storage = Хранилища

remote_rclone_trash_box = корзина Box

remote_rclone_trash_drive = корзина Google Диска

remote_rclone_trash_jottacloud = корзина Jottacloud

remote_rclone_trash_mega = корзина MEGA

remote_rclone_trash_onedrive = корзина OneDrive

remote_rclone_trash_pcloud = корзина pCloud

remote_rclone_trash_yandex = корзина Яндекс Диска

# draft
remote_rclone_trying = Проверка { $remote }

# draft
remote_rclone_trying_what = rclone читает верхний уровень хранилища, как при подключении.

# draft
remote_rclone_unlisted = rclone не удалось прочитать содержимое: { $why }. Оставьте хранилище как есть или вернитесь и измените его.

# draft
remote_rclone_unlisted_new = rclone не удалось прочитать содержимое: { $why }. Оставьте хранилище как есть или вернитесь и измените его. Кнопка «Отмена» удалит его.

# draft
remote_rclone_unmount_late = rclone не отключил папку

# draft
remote_rclone_unsaid = путь { $path } нельзя передать rclone

# draft
remote_rclone_you_cancelled = вы отменили подключение

# draft
remote_refresh = Обновить удалённые папки

# draft
remote_refresh_description = Заново прочитать, что подключено и какие серверы известны инструментам

# draft
remote_remembered_data = Серверы, пароль которых хранится в связке ключей, по их адресу

# draft
remote_reopen_connect = Подключиться к { $name }

# draft
remote_reopen_lost = Соединение с { $name } потеряно

# draft
remote_reopen_not_connected = Нет подключения к { $name }

# draft
remote_rsync_between = rsync копирует между этим компьютером и сервером

# draft
remote_rsync_failed = сбой rsync ({ $status }): { $said }

# draft
remote_rsync_unnamed = имя { $path } нельзя передать rsync

# draft
remote_runs_failed = сбой { $tool } ({ $status }): { $said }

# draft
remote_sending = Отправка { $count ->
        [one] { $count } файла
        [few] { $count } файлов
        [many] { $count } файлов
       *[other] { $count } файла
    } на сервер…

# draft
remote_server_form_add = Добавить

# draft
remote_server_form_add_afp = Добавить том AFP

# draft
remote_server_form_add_dav = Добавить сервер WebDAV

# draft
remote_server_form_add_davs = Добавить сервер WebDAV (HTTPS)

# draft
remote_server_form_add_ftp = Добавить сервер FTP

# draft
remote_server_form_add_ftps = Добавить сервер FTP (TLS)

# draft
remote_server_form_add_intro = Сервер по его адресу. Если установлен rclone, доступно ещё семьдесят типов хранилищ.

# draft
remote_server_form_add_nfs = Добавить экспорт NFS

# draft
remote_server_form_add_other = Добавить { $kind }

# draft
remote_server_form_add_server = Добавить сервер

# draft
remote_server_form_add_sftp = Добавить сервер SFTP

# draft
remote_server_form_add_smb = Добавить сетевую папку Windows

# draft
remote_server_form_afp = Том AFP

# draft
remote_server_form_afp_detail = Общий том старого Mac или сетевого хранилища

# draft
remote_server_form_already = Сервер с таким адресом уже есть: { $server }

# draft
remote_server_form_dav = Сервер WebDAV

# draft
remote_server_form_dav_detail = Nextcloud, ownCloud и другие, через HTTP

# draft
remote_server_form_davs = Сервер WebDAV (HTTPS)

# draft
remote_server_form_davs_detail = Nextcloud, ownCloud и другие

# draft
remote_server_form_domain = Домен

# draft
remote_server_form_domain_help = Домен или рабочая группа Windows, если сервер их требует

# draft
remote_server_form_edit = Изменить { $server }

# draft
remote_server_form_edit_intro = Хранится { $kept }. Параметры подключения сохраняются и при смене адреса.

# draft
remote_server_form_export = Экспорт

# draft
remote_server_form_export_help = Путь экспортированной папки на сервере: /srv/photos

# draft
remote_server_form_folder = Папка

# draft
remote_server_form_folder_help = Что открывать на сервере: пусто — верхний уровень (SFTP: ваша домашняя папка)

# draft
remote_server_form_ftp = Сервер FTP

# draft
remote_server_form_ftp_detail = Файлы сервера по FTP

# draft
remote_server_form_ftps = Сервер FTP (TLS)

# draft
remote_server_form_ftps_detail = Файлы сервера по FTP с TLS

# draft
remote_server_form_host = Сервер

# draft
remote_server_form_host_help = Его имя или адрес: nas.local, files.example.com, 192.168.1.20

# draft
remote_server_form_host_needed = Укажите сервер

# draft
remote_server_form_intro_kde = Хранится в сетевых папках KDE, где его показывает и Dolphin. Пароль спрашивается при первом подключении.

# draft
remote_server_form_intro_skwir = Хранится в списке серверов Skwir. Пароль спрашивается при первом подключении.

# draft
remote_server_form_kind = Тип сервера

# draft
remote_server_form_name = Имя

# draft
remote_server_form_name_help = Как его называть в боковой панели; если пусто, имя берётся из адреса

# draft
remote_server_form_next = Далее

# draft
remote_server_form_nfs = Экспорт NFS

# draft
remote_server_form_nfs_detail = Общая папка сервера Unix

# draft
remote_server_form_no_part = в адресе сервера нет части { $key }

# draft
remote_server_form_port = Порт

# draft
remote_server_form_port_refused = Порт — это число от 1 до 65535

# draft
remote_server_form_save = Сохранить

# draft
remote_server_form_section = Серверы по адресу

# draft
remote_server_form_sftp = Сервер SFTP

# draft
remote_server_form_sftp_detail = Компьютер, доступный по ssh

# draft
remote_server_form_share = Сетевая папка

# draft
remote_server_form_share_help = Имя сетевой папки и, после /, папка внутри неё

# draft
remote_server_form_smb = Сетевая папка Windows (SMB)

# draft
remote_server_form_smb_detail = Общая папка сетевого хранилища или компьютера

# draft
remote_server_form_user = Пользователь

# draft
remote_server_form_user_help = Имя для входа; пусто — ваше собственное (SFTP: как указано в вашей конфигурации ssh)

# draft
remote_server_form_volume = Том

# draft
remote_server_form_volume_help = Имя общего тома и, после /, папка внутри него

# draft
remote_servers_kde_read_only = Сетевая папка KDE доступна только для чтения; измените её там, где ею управляют

# draft
remote_servers_kept_automatic = Автоматически

# draft
remote_servers_kept_dolphin = в точках входа Dolphin

# draft
remote_servers_kept_fstab = в системном fstab

# draft
remote_servers_kept_in = Где хранить серверы

# draft
remote_servers_kept_in_description = Где хранится сервер, добавленный по адресу.

# draft
remote_servers_kept_in_description_more = Автоматически: в рабочей среде KDE — в сетевых папках KDE, где их показывает и Dolphin, в остальных случаях — в собственном списке Skwir; типы, которые KIO не открывает (FTPS, AFP), всегда хранятся в списке Skwir.

# draft
remote_servers_kept_kde = в сетевых папках KDE

# draft
remote_servers_kept_rclone = в конфигурации rclone

# draft
remote_servers_kept_skwir = в списке Skwir

# draft
remote_servers_kio_opens_no = KIO не открывает адреса { $protocol }

# draft
remote_servers_list = Серверы, добавленные по адресу, которые хранит сам Skwir: имя и адрес каждого

# draft
remote_servers_no_kde_folder = нет папки данных для сетевых папок KDE

# draft
remote_servers_none_kept = нет сохранённого сервера с адресом { $address }

# draft
remote_servers_other_there = с этим адресом уже сохранён другой сервер

# draft
remote_servers_taken = сервер с таким адресом уже есть: { $name }

# draft
remote_sftp_from_here = sftp копирует с этого компьютера на сервер или в пределах одного сервера

# draft
remote_sftp_onto_server = sftp копирует на сервер

# draft
remote_sftp_unsaid = путь { $path } нельзя передать sftp

# draft
remote_share_label = { $share } на { $server }

# draft
remote_ssh_still_there = { $path } всё ещё на месте

# draft
remote_sshfs_connection_refused = сервер отклонил соединение

# draft
remote_sshfs_identity_changed = подлинность сервера изменилась с прошлого раза: ssh её отклоняет (см. ~/.ssh/known_hosts)

# draft
remote_sshfs_identity_unconfirmed = подлинность сервера не подтверждена

# draft
remote_sshfs_login_refused = сервер отклонил вход (неверный пароль или нет подходящего ключа)

# draft
remote_sshfs_name_not_found = имя сервера не найдено

# draft
remote_sshfs_no_answer = сервер не ответил

# draft
remote_sshfs_not_windows = sshfs не работает в Windows

# draft
remote_system_shares_elsewhere = системные сетевые папки есть в Windows и macOS: здесь их подключают sshfs, GVfs, KIO или rclone

# draft
remote_system_shares_login_refused = сервер отказал во входе

# draft
remote_system_shares_no_share = в { $address } не указана сетевая папка: smb://server/share

# draft
remote_thumbnails = Миниатюры в удалённых папках

# draft
remote_thumbnails_always = Всегда

# draft
remote_thumbnails_automatic = Автоматически

# draft
remote_thumbnails_choice = Миниатюры

# draft
remote_thumbnails_description = Для удалённых папок, в меню которых вы ничего не выбрали. «Автоматически» показывает миниатюры только в локальной сети: читать каждое изображение через интернет было бы долго.

# draft
remote_thumbnails_menu_always = Всегда

# draft
remote_thumbnails_menu_automatic = Автоматически

# draft
remote_thumbnails_menu_never = Никогда

# draft
remote_thumbnails_menu_small = Небольшие файлы

# draft
remote_thumbnails_never = Никогда

# draft
remote_thumbnails_not_saved = Не удалось сохранить выбор, когда показывать миниатюры файлов удалённой папки: { $error }

# draft
remote_thumbnails_of = Миниатюры удалённой папки

# draft
remote_thumbnails_of_description = Выбрать, когда файлы удалённой папки показывают миниатюры: automatic, never, small или always

# draft
remote_thumbnails_rule = правило может быть automatic, never, small или always

# draft
remote_thumbnails_small = Небольшие файлы

# draft
remote_thumbnails_submenu = Миниатюры

# draft
remote_tool_failed = { $tool }: { $error }

# draft
remote_tool_unknown = Skwir не знает инструмент, который выполнил подключение

# draft
remote_tools_failed = { $failures }

# draft
remote_unfinished_data = Хранилища rclone, настройку которых Skwir начал и не закончил, по имени

# draft
remote_uploads_mount_gone = папка rclone { $path } отключилась раньше, чем сервер получил записанное

# draft
remote_uploads_never_queued = файл { $path } так и не попал в очередь rclone: программа всё ещё держит его открытым, и на сервере его нет

# draft
remote_uploads_no_answer = rclone не ответил за { $seconds } с: возможно, его сервер перестал отвечать

# draft
remote_uploads_no_cache_mode = rclone не сообщил, какой кеш он использует

# draft
remote_uploads_refused = сервер отклонил { $name } { $tries ->
        [one] { $tries } раз
        [few] { $tries } раза
        [many] { $tries } раз
       *[other] { $tries } раза
    }: rclone хранит файл на этом диске и пробует снова

# draft
remote_winfsp_loopback = подключение в Windows отвечает через локальный сетевой адрес

# draft
remote_winfsp_missing = WinFsp не установлен: через него rclone выполняет подключение в Windows

# draft
remote_winfsp_no_login_folder = нет папки для его данных входа

# draft
remote_remembered_group = Серверы
