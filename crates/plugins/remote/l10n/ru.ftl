remote_address_bad_device = { $text } — это не имя устройства

remote_address_bad_port = { $port } — это не порт

remote_address_bad_remote = { $name } — это не имя пульта

remote_address_bad_server = { $host } — это не имя сервера

remote_address_bad_ssh_user = { $user } — имя пользователя, которое нельзя указать по ssh

remote_address_bad_user = { $user } — это не имя пользователя

remote_address_device_user = { $text }: адрес устройства не называет пользователя

remote_address_ipv6 = { $text } не имеет ] для завершения своего IPv6-адреса

remote_address_no_protocol = { $text } не называет протокол

remote_address_no_server = { $text } не называет сервер

remote_address_no_slashes = { $text } нуждается // перед сервером

remote_address_not_protocol = { $scheme } не является протоколом, который открывает Skwir

remote_address_password = адрес не содержит пароля: сервер запрашивает его

remote_ask_connect = Соединять

remote_ask_password = Пароль

remote_bucket_label = { $bucket } ({ $profile })

remote_cancelled = отменен

remote_chosen_data = Миниатюры, выбранные для каждого пульта по его адресу

remote_configure_add_as_server = Добавить как сервер…

remote_configure_add_record = Добавить сервер

remote_configure_add_server = Добавить сервер…

remote_configure_add_server_description = Добавьте сервер: удаленный сервер rclone (облачное хранилище, S3, WebDAV, SFTP и еще семьдесят) в форме, которую заполняет пользователь; с чего это начинается можно сказать, никогда не секрет

remote_configure_add_server_menu = Добавить сервер…

remote_configure_added = { $server } добавлен

remote_configure_added_obscured = Добавлен { $server }. rclone хранит свои секреты только в тайне: зашифровать его конфигурацию?

remote_configure_answers = { $server } ответы

remote_configure_at_login = Подключиться при входе

remote_configure_at_login_encrypted = {
    $count ->
    [1] { $remotes } подключается при входе в систему, чего не может сделать зашифрованная конфигурация: никто не может сообщить свой пароль. Сначала отключите «Подключение при входе в систему».
   *[other] { $remotes } подключается при входе в систему, чего не может сделать зашифрованная конфигурация: никто не может сообщить свой пароль. Сначала отключите «Подключение при входе в систему».
    }

remote_configure_at_login_failed = { $server } не был настроен на подключение при входе в систему: { $error }

remote_configure_at_login_on = Подключиться при входе в систему ✓

remote_configure_at_login_which = только пульты rclone и SFTP-серверы подключаются при входе в систему

remote_configure_bookmark_stays = его закладка остается: { $error }

remote_configure_connect_at_login = Подключиться при входе

remote_configure_connect_at_login_description = Попросите системного менеджера служб подключать сервер при входе пользователя в систему (пользовательский модуль systemd, агент запуска, задача входа в систему) или больше; подключает его и сейчас. Только то, что ничего не спрашивает при входе в систему: удаленная конфигурация rclone не зашифрована, вход на SFTP-сервер по ключу

remote_configure_connects_at_login = { $server } подключается при входе в систему

remote_configure_copied_what = общедоступная ссылка

remote_configure_copy_public_link = Скопировать общедоступную ссылку

remote_configure_does_not_answer = { $server } не отвечает: { $error }

remote_configure_edit_server = Изменить сервер…

remote_configure_edit_server_description = Изменить сервер по его виду: удаленный от rclone или добавленный по его адресу

remote_configure_edit_server_menu = Изменить сервер…

remote_configure_encrypt = Зашифровать конфигурацию rclone…

remote_configure_encrypt_accept = Шифровать

remote_configure_encrypt_again = То же самое снова

remote_configure_encrypt_button = Зашифровать…

remote_configure_encrypt_description = Зашифруйте файл конфигурации rclone, который скрывает секреты его пультов дистанционного управления, с помощью пароля, который вводит пользователь и который может храниться в связке ключей

remote_configure_encrypt_intro = rclone хранит ключи и пароли своих пультов дистанционного управления в своем файле конфигурации, только в скрытом виде: любой, кто прочитает файл, может их использовать. Зашифрованный, он открывается с помощью пароля.

remote_configure_encrypt_keep = Держите это в брелоке

remote_configure_encrypt_keep_help = Затем Skwir открывает конфигурацию без запроса. rclone в терминале запрашивает его или читает из RCLONE_CONFIG_PASS.

remote_configure_encrypt_password = Пароль

remote_configure_encrypt_title = Зашифровать конфигурацию rclone

remote_configure_encrypted = Конфигурация rclone зашифрована

remote_configure_encrypted_already = Конфигурация rclone уже зашифрована

remote_configure_finish = Завершить настройку…

remote_configure_forget_password = Забыть пароль

remote_configure_keep_as_server = Сохранить как сервер

remote_configure_keep_as_server_description = Сделать адрес удаленной папки сервером раздела «Сеть», хранящимся в списке Skwir или сетевых папках KDE, под именем ее закладки; его закладка, если она есть, удаляется

remote_configure_keep_as_server_item = Сохранить как сервер

remote_configure_keep_as_server_menu = Предложение «Сохранить как сервер» в меню заведения

remote_configure_keep_as_server_menu_description = На боковой панели расположен параметр «Сохранить как сервер» для адреса удаленной папки, которая еще не является сервером (закладки). Ответы по памяти

remote_configure_kept_as_server = { $server } — сервер раздела Сеть, сохранен { $kept }

remote_configure_kept_by_tools = { $protocol } хранится с помощью rclone или инструментов AWS

remote_configure_kept_elsewhere = { $server } — это { $kept }: измените его там

remote_configure_kept_stays = То, что Skwir оставил для { $server }, остается: { $error }

remote_configure_key_login = Настроить вход с помощью ключа…

remote_configure_key_login_failed = Вход по ключу не был настроен на { $server }: { $error }

remote_configure_key_login_sftp = ключ входа в систему — ssh: только SFTP-серверы

remote_configure_mount_options = Варианты крепления…

remote_configure_mount_options_button = Варианты крепления…

remote_configure_mount_options_description = Выберите, как сервер будет монтироваться при следующем подключении: только чтение, файловый кеш и пропускная способность rclone, сжатие sshfs

remote_configure_moved_off_login = { $server } больше не подключается при входе: его адрес изменился

remote_configure_nearby_menu = Меню ближайшего сервера

remote_configure_nearby_menu_description = Пункты контекстного меню для одного сервера, выбранного в разделе «Рядом»: «Добавить как сервер…», его форма заполнена объявленным им именем и адресом, при этом ни один сервер не содержит этот адрес. Ответы по памяти

remote_configure_no_longer_at_login = { $server } больше не подключается при входе в систему

remote_configure_no_options = без инструмента Skwir монтирует { $protocol } с опциями Takes

remote_configure_no_public_link = Публичная ссылка не была сделана: { $error }

remote_configure_not_done = {
    $done ->
    [added] Не был добавлен сервер: { $error }
    [saved] Сервер не сохранился: { $error }
    [signed_in] Не удалось войти на сервер: { $error }.
    [tested] Сервер не тестировался: { $error }
    [kept] Сервер не сохранился: { $error }
   *[removed] Сервер не был удален: { $error }
    }

remote_configure_not_encrypted = Конфигурация rclone не была зашифрована: { $error }

remote_configure_not_remote = его нет в удаленной папке

remote_configure_nothing_to_link = не на что ссылаться

remote_configure_options_not_at_login = Параметры монтирования были сохранены, но подключение при входе в систему монтируется, как и раньше: { $error }

remote_configure_options_saved = { $server } смонтирован, поэтому при следующем подключении

remote_configure_options_unsaved = Параметры монтирования не сохранились: { $error }

remote_configure_password_stays = Пароль, который Skwir хранит для { $server }, остается в связке ключей: { $error }

remote_configure_passwords_differ = Два пароля различаются

remote_configure_public_link = Скопировать общедоступную ссылку

remote_configure_public_link_description = Сделайте общедоступную ссылку на файл удаленного устройства, в хранилище которого он есть (ссылка на общий доступ к облаку), и поместите ее в буфер обмена

remote_configure_public_link_menu = Предлагайте публичную ссылку в контекстном меню

remote_configure_public_link_menu_description = Копировать общедоступную ссылку контекстного меню для файла удаленного устройства, хранилище которого создает его. Ответы по памяти

remote_configure_reconnect = Войдите снова…

remote_configure_reconnect_description = Снова войдите в систему удаленного клона через браузер, срок его доступа истек или был отозван

remote_configure_record_kept = { $kind } · { $kept }

remote_configure_record_kind = Добрый

remote_configure_record_name = Имя

remote_configure_record_unfinished = { $kind } · { $kept } · настройка не завершена

remote_configure_remove = Удалять

remote_configure_remove_intro = Skwir забывает сервер, сохраняет { $kept }: то, что он хранит, остается там, где есть, и добавление его снова возвращает его обратно.

remote_configure_remove_intro_password = Skwir забывает сервер, сохраняет { $kept } и пароль для него в связке ключей: то, что он хранит, остается там, где оно есть, и добавление его снова возвращает его обратно.

remote_configure_remove_server = Удалить сервер…

remote_configure_remove_server_description = Удалите сервер, как только пользователь подтвердит, где он хранится (конфигурация rclone, список Skwir, сетевые папки KDE), с его параметрами монтирования и записью, соединяющей его при входе в систему: то, что он хранит, остается там, где находится

remote_configure_remove_server_menu = Удалить сервер…

remote_configure_remove_title = Удалить { $server }?

remote_configure_removed = { $server } удален

remote_configure_saved = { $server } сохранен

remote_configure_server_records = Серверы

remote_configure_server_records_description = На каждом сервере в настройках он указан: имя каждого, тип и место его хранения, что делает его строка и меняет ли ее Skwir (`fixed`: другая программа делает)

remote_configure_servers = Серверы

remote_configure_servers_description = Серверы раздела «Сеть» боковой панели, каждый из которых изменяется там, где он хранится.

remote_configure_servers_description_more = Те, кто добавлен по своему адресу, находятся в списке Skwir или в сетевых папках KDE; пульты rclone в собственной конфигурации rclone, где их также находит rclone в терминале.

remote_configure_setup_key_login = Настроить вход с помощью ключа…

remote_configure_setup_key_login_description = Разрешить ssh входить на SFTP-сервер по ключу, без пароля: ключ, который хранит агент ssh, ключ пользователя по умолчанию или новый, его публичная половина добавляется к авторизованным ключам сервера после того, как пользователь его выбрал

remote_configure_sign_in_again = Войдите снова…

remote_configure_signed_in = { $server } снова вошел в систему

remote_configure_stays_mounted = он остается установленным: { $error }

remote_configure_test = Тест

remote_configure_test_server = Тестовый сервер

remote_configure_test_server_description = Перечислите верхнюю часть пульта rclone, как будет осуществляться подключение, и скажите, отвечает ли он

remote_configure_test_server_menu = Тестовый сервер

remote_configure_turned_off = удаленные папки отключены

remote_configure_unknown_server = сервер по адресу { $address } неизвестен

remote_configure_window_needed = это задается в форме, заполненной в окне Skwir: сначала откройте ее

remote_connect = Подключиться к серверу

remote_connect_description = Открыть удаленную папку по ее адресу (sftp://, smb://, dav://, ftp://, nfs://, afp://, rclone://)

remote_connecting = Подключение…

remote_connectors = Инструменты, открывающие адреса

remote_connectors_description = Инструменты, монтирующие sftp://, smb:// или другой адрес, опробованы в следующем порядке среди установленных: sshfs, kmtp (телефон поддерживает KDE), gvfs, kio, rclone, fstab.

remote_connectors_description_more = На рабочем столе KDE kio предшествует gvfs.

remote_device_held = {
    $count ->
    [1] { $programs } имеет
   *[other] У { $programs } есть
    } он открыт, и одновременно может использовать только одна программа {
    $device ->
    [phone] телефон
   *[camera] камера
    }. Покидать {
    $count ->
    [1] { $programs }
   *[other] их
    }, затем повторите попытку.

remote_device_held_through = {
    $count ->
    [1] { $programs } имеет
   *[other] У { $programs } есть
    } он открыт, и одновременно может использовать только одна программа {
    $device ->
    [phone] телефон
   *[camera] камера
    }. Skwir открыл бы его через { $holder }, но { $why }; иначе уйди {
    $count ->
    [1] { $programs }
   *[other] их
    }, затем повторите попытку.

remote_device_not_mounted = Не смонтирован. Нажмите, чтобы смонтировать и открыть его.

remote_disconnect = Отключить

remote_disconnect_description = Отпустите удаленную папку: то, что показывает, говорит об этом, и показывает ее снова после подключения

remote_disconnected = Отключено от { $name }

remote_disconnected_kept = Отключено от { $name }: {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    } еще не отправлено, остается в кеше rclone и отправляется при следующем подключении

remote_disconnecting = Отключение…

remote_forget_password = Забыть пароль

remote_forget_password_description = Удалите из брелока пароль, который Skwir хранит для сервера (никогда не хранит ни одна другая программа)

remote_forget_password_menu = Забыть пароль

remote_fstab = крепления системы

remote_fstab_administrator = система смонтировала его: отпустить его может только администратор

remote_fstab_linux_only = fstab читается только в Linux

remote_fstab_no_entry = нет записи в /etc/fstab, которую вы можете смонтировать, не называет его

remote_fstab_not_mounted = система не смонтировала { $folder }: возможно, она все еще пытается

remote_gvfs_camera_label = { $device } (камера)

remote_gvfs_connect_to = Подключиться к { $host }?

remote_gvfs_device_silent = он не ответил в течение {
    $seconds ->
    [one] { $seconds } секунда
    [few] { $seconds } секунды
    [many] { $seconds } секунд
   *[other] { $seconds } секунд
    }

remote_gvfs_ios_label = { $device } (iOS)

remote_gvfs_linux_only = GVfs работает только на Linux

remote_gvfs_mtp_label = { $device } (MTP)

remote_gvfs_no_address = GVfs говорит, что для этого монтирования нет адреса

remote_gvfs_no_bridge = GVfs смонтировал { $address }, но его мост FUSE не работает: установлен ли gvfsd-fuse?

remote_gvfs_no_folder = GVfs смонтировал { $address }, но его папки там нет

remote_gvfs_other_label = { $host } ({ $kind })

remote_gvfs_proxy_user = GVfs запрашивает имя пользователя, отличное от имени сервера (прокси), которое Skwir не может запросить

remote_gvfs_server_silent = { $host } не ответил в течение {
    $seconds ->
    [one] { $seconds } секунда
    [few] { $seconds } секунды
    [many] { $seconds } секунд
   *[other] { $seconds } секунд
    }

remote_gvfs_without_bridge = GVfs работает без моста FUSE (gvfsd-fuse)

remote_gvfs_you_cancelled = ты отменил

remote_half_made = { $name } не завершил настройку: Завершить настройку… в его меню

remote_keys_already_there = ключ на { $path } уже есть

remote_keys_comment_line = ключевой комментарий занимает одну строку

remote_keys_form_accept = Настраивать

remote_keys_form_again = То же самое снова

remote_keys_form_intro = Открытая половина вашего ключа добавляется к авторизованным ключам сервера: затем вы входите в систему по ssh без пароля. Его личная половина никогда не покидает эту машину. Пароль сервера запрашивается один раз.

remote_keys_form_key = Ключ

remote_keys_form_passphrase = Парольная фраза нового ключа

remote_keys_form_passphrase_help = Шифрует новый ключ: спрашивается, когда он используется, если только агент не владеет им. Пусто ни для кого.

remote_keys_form_title = Настройте вход по ключу на { $server }

remote_keys_had_it = У { $server } уже был ключ: с его помощью можно войти в систему по ssh

remote_keys_in_agent = { $key }, в ssh-агенте

remote_keys_in_file = { $key }, в { $file }

remote_keys_key = { $comment } ({ $kind })

remote_keys_keygen_failed = Ошибка ssh-keygen: { $said }

remote_keys_keygen_no_passphrase = ssh-keygen не получил парольную фразу

remote_keys_keygen_no_public = ssh-keygen не написал открытый ключ

remote_keys_new = Новый ключ

remote_keys_new_made_in = Сделано в { $folder }

remote_keys_no_home = нет домашней папки для ключей ssh

remote_keys_no_runtime = нет папки времени выполнения

remote_keys_no_such_key = нет такого ключа

remote_keys_none_chosen = ключ не был выбран

remote_keys_none_offered = ssh не предлагает ключа, и новый будет создан поверх ключа по адресу { $path }

remote_keys_not_added = серверу не удалось добавить ключи: { $why }

remote_keys_not_added_unsaid = сервер не смог добавить ключи: он не сказал почему

remote_keys_not_taken = Ключ есть на { $server }, но с ним не заходит по ssh: сервер может не принять ключи

remote_keys_passphrases_differ = Две парольные фразы различаются

remote_keys_refused = сервер отказался от ключей: { $said }

remote_keys_set_up = Вход по ключу настроен на { $server }

remote_keys_sftp_only = вход по ключу настроен для SFTP-серверов

remote_keys_unread = не удалось прочитать авторизованные ключи сервера: { $said }

remote_kio_could_not = КИО не смог его открыть: { $reason }

remote_kio_could_not_open = КИО не смог его открыть

remote_kio_keeps = КИО сохраняет свои папки до завершения сеанса

remote_kio_linux_only = Папки КИО (kio-fuse) есть только в Linux

remote_kio_no_answer = кио-фьюз не ответил

remote_kio_no_folder = kio-fuse установил его, но его папки там нет

remote_kio_opens_no = КИО не открывает адрес { $protocol }

remote_kmtp_not_held = kmtpd KDE не поддерживает этот телефон

remote_kmtpd = kmtpd KDE

remote_kmtpd_linux_only = KDE kmtpd доступен только в Linux

remote_login_needs_password = серверу нужен пароль или кодовая фраза ключа: при входе в систему никто не может его дать (агент ssh-ключа удерживается или тот, у кого нет парольной фразы, входит в систему один)

remote_login_no_folder = нет папки для монтирования

remote_login_no_runtime = нет папки времени выполнения для монтирования

remote_login_not_reached = он не был достигнут, чтобы знать, что он входит в систему один: { $why }

remote_login_rclone_encrypted = Конфигурация rclone зашифрована: при входе в систему никто не сообщает свой пароль

remote_login_rclone_no_remote = имена конфигурации rclone нет удаленного { $remote }

remote_login_rclone_not_yet = Установка пультов rclone пока недоступна на { $system }

remote_login_rclone_remotes_only = только удаленная часть конфигурации rclone (rclone://name/) подключается при входе в систему через rclone: ​​никто не может дать пароль сервера

remote_login_sshfs_sftp_only = sshfs соединяет только адреса SFTP

remote_login_unknown_host = ssh еще не знает личность сервера: сначала подключитесь к нему один раз

remote_lost = Соединение потеряно: откройте его, чтобы подключиться снова

remote_macfuse_missing = macFUSE или FUSE-T не установлен

remote_mount_options_menu = Варианты крепления…

remote_mounter_connected_already = оно уже подключено

remote_mounter_ended = оно закончилось ({ $status })

remote_mounter_no_runtime_folder = нет папки времени выполнения для монтирования

remote_mounter_no_runtime_folder_at_all = нет папки времени выполнения

remote_mounter_nothing_mounted = написано, что смонтировано, но там ничего не смонтировано

remote_mounter_trust = Подключиться к этому серверу?

remote_mounter_used_by = {
    $count ->
    [1] { $programs } использует его
   *[other] { $programs } используют его
    }

remote_mounter_used_by_another = другая программа использует его

remote_mounter_you_cancelled = ты отменил

remote_nearby_browser_failed = { $finder }: { $error }

remote_nearby_empty = Сервер поблизости не найден

remote_nearby_empty_detail = Здесь появляются серверы, которые заявляют о себе в этой сети (NAS, Mac, ПК с Windows), найденные Avahi и wsdd, пока отображается это место.

remote_nearby_failures = { $first }; { $then }

remote_nearby_no_runtime = нет папки времени выполнения

remote_nearby_none_answers = Серверы поблизости не найдены Avahi или wsdd, и здесь нет ответов ({ $why })

remote_nearby_not_yet = Поиск серверов поблизости пока недоступен на { $system }

remote_nearby_server_kind = { $protocol } сервер

remote_nearby_title = Поблизости
    .accusative = Поблизости
    .dative = Поблизости
    .gender = neuter
    .genitive = Поблизости
    .instrumental = Поблизости
    .locative = Поблизости
    .nominative = Поблизости

remote_nearby_wsdd_ended = wsdd завершился так же, как и начался ({ $status }): возможно, он слишком стар, чтобы его можно было обнаружить

remote_nearby_wsdd_no_start = wsdd не запустился

remote_needs_gio = Открытие адресов через GVfs, пульты настольного компьютера

remote_needs_kmtp = Открытие телефона занимает kmtpd в KDE

remote_needs_rclone = Открытие пультов rclone и других адресов

remote_needs_sshfs = Открытие SFTP-адресов через ваш ssh

remote_no_password_kept = Skwir не хранит пароль для { $server }

remote_no_tool = ни один инструмент, известный Skwir, не открывает адреса { $protocol }

remote_not_disconnected = { $name } не был отключен: { $error }

remote_not_installed = { $program } не установлен

remote_not_mounted_there = там нет удаленной папки

remote_nothing_installed = ничего установленного не может открыть его: { $why }

remote_options_bandwidth = Ограничение пропускной способности

remote_options_bandwidth_help = rclone: ​​10M или загрузка и выгрузка как 10M:1M; пусто ни для кого

remote_options_bandwidth_refused = Пропускная способность — это скорость, например 10M или 512k, или скорость загрузки и выгрузки, например 10M:1M

remote_options_cache = Кэш файлов

remote_options_cache_automatic = автоматический

remote_options_cache_automatic_detail = { $cache } здесь: {
    $why ->
    [wraps] он шифрует или оборачивает другие пульты, чьи файлы Full будет хранить на этом диске
    [near] это в локальной сети
   *[far] то, что читается, читается снова с этого диска
    }

remote_options_cache_full = Прочитанное и записанное хранится на этом диске час: снова прочитал с него, отправил после закрытия, попробовал еще раз

remote_options_cache_help = Какие файлы rclone хранит на этом диске

remote_options_cache_minimal = Каждое чтение запрашивает сервер; файл, записанный целиком, находится на нем после закрытия

remote_options_cache_off = На этом диске ничего не хранится: некоторые программы не умеют писать

remote_options_cache_writes = Записанные файлы сохраняются на этом диске и отправляются после закрытия; каждое чтение запрашивает сервер

remote_options_compression = Сжатие

remote_options_compression_help = ssh сжимает отправляемые данные (sshfs): быстрее в медленной сети, медленнее в быстрой

remote_options_data = Варианты монтирования, выбранные для каждого сервера по его адресу

remote_options_intro = Используется при следующем подключении с помощью rclone или sshfs. GVfs и KIO монтируются так же, как настольный компьютер.

remote_options_read_only = Только чтение

remote_options_read_only_help = Там ничего не написано, ни одной программой

remote_options_save = Сохранять

remote_options_title = Варианты крепления { $server }

remote_password_for = Пароль для { $label }

remote_password_forgotten = Пароль забыт

remote_password_not_forgotten = Пароль не забыт: { $error }

remote_password_not_kept = Пароль не запомнился: { $why }

remote_plugin_description = Открывайте адреса SFTP, SMB, WebDAV, FTP, NFS и rclone как папки через sshfs, GVfs, rclone или монтирование системы; телефоны и камеры через GVfs

remote_plugin_title = Удаленные папки

remote_provider_agent_connects = Агент просит подключиться к { $host }

remote_provider_agent_connects_detail = Он попросил открыть { $address }. Соединение сообщает серверу, кто вы.

remote_provider_agent_opens = Агент просит открыть { $label }

remote_provider_agent_opens_detail = Он попросил открыть { $address }.

remote_provider_camera_on = Камера показывает свои файлы, когда она включена.

remote_provider_connecting = Подключение к { $label }…

remote_provider_not_allowed = ты не позволил этого

remote_provider_not_connected = Не удалось подключиться к { $label }: { $error }

remote_provider_not_opened = Не удалось открыть { $label }: { $error }

remote_provider_opening = Открытие { $label }…

remote_provider_phone_unlocked = Телефон показывает свои файлы после разблокировки.

remote_provider_quitting = Skwir уходит

remote_provider_window_asks = Если сервер запрашивает пароль или требует доверия в первый раз, окно спросит вас.

remote_rclone_add = Добавлять

remote_rclone_add_kind = Добавить { $kind }

remote_rclone_add_server = Добавить сервер

remote_rclone_add_server_intro = Сервер по его адресу, хранящийся в списке Skwir или сетевых папках KDE, или удаленный сервер rclone, хранящийся в собственной конфигурации rclone, где rclone в терминале также находит его.

remote_rclone_answer = Отвечать

remote_rclone_config_open = Открыть

remote_rclone_config_password = Пароль конфигурации rclone

remote_rclone_config_unsaid = rclone не сказал, где его конфигурация

remote_rclone_connected_already = оно уже подключено

remote_rclone_connection_refused = сервер отказал в соединении

remote_rclone_continue = Продолжать

remote_rclone_edit = Редактировать { $remote }

remote_rclone_include = Включить { $remote }

remote_rclone_keep_it = Держи это

remote_rclone_keeps_no_link = { $path }: rclone не сохраняет ссылку

remote_rclone_kind_detail = { $kind }: пульт от rclone

remote_rclone_kind_field = Вид хранилища

remote_rclone_login_refused = сервер отказал во входе (неправильный пароль?)

remote_rclone_login_refused_rc = его вход в систему был отклонен

remote_rclone_mount_late = rclone не смонтировал его вовремя

remote_rclone_name = Имя

remote_rclone_name_end = Имя пульта заканчивается без пробела

remote_rclone_name_help = Как его называют на боковой панели и в rclone: ​​буквы a–z, цифры и _ -. +

remote_rclone_name_letters = Имя пульта содержит буквы, цифры, пробелы и _ -. только + @

remote_rclone_name_needed = Пульту нужно имя

remote_rclone_name_start = Имя пульта начинается ни с пробела, ни с пробела

remote_rclone_name_taken = У rclone уже есть удаленный компьютер с именем { $remote }

remote_rclone_next = Следующий

remote_rclone_no_answer = { $remote } не отвечает

remote_rclone_no_kind = rclone не имеет хранилища { $kind }

remote_rclone_no_link = rclone не сделал ссылку

remote_rclone_no_log_folder = нет папки для его журнала

remote_rclone_no_mounts_folder = нет папки для монтирования

remote_rclone_no_option = { $kind } не имеет опции { $option }

remote_rclone_no_reason = причина не указана

remote_rclone_no_remote = нет удаленного подключения

remote_rclone_no_remote_named = имена конфигурации rclone нет удаленного { $remote }

remote_rclone_no_runtime_folder = нет папки времени выполнения

remote_rclone_no_such_host = имя сервера не найдено

remote_rclone_no_such_name = rclone не имеет такого имени

remote_rclone_no_such_remote = в именах конфигураций rclone такого пульта нет

remote_rclone_not_asked = Skwir его не монтировал, поэтому rclone нельзя спрашивать

remote_rclone_not_obscured = rclone не скрыл пароль

remote_rclone_not_ours = Skwir его не монтировал, поэтому не может его отпустить

remote_rclone_not_reached = rclone не был достигнут, чтобы отпустить его

remote_rclone_not_serving = rclone не начал обслуживать свою конфигурацию

remote_rclone_ok = ХОРОШО

remote_rclone_on_remotes = На других пультах

remote_rclone_option_advanced = { $option } — расширенная опция: пользователь задает ее в окне

remote_rclone_option_secret = { $option } — секрет: пользователь вводит его в окно

remote_rclone_provider = Поставщик

remote_rclone_rc_login = rclone отказал { $method }: ему было отказано в входе в систему

remote_rclone_rc_no_http = ответ rclone на { $method } — отсутствие HTTP

remote_rclone_rc_refused = rclone отказался от { $method }: { $why }

remote_rclone_remove = Удалять

remote_rclone_remove_intro = Конфигурация rclone забывает { $remote }: то, что он содержит, остается там, где оно есть, и добавление его снова возвращает его обратно.

remote_rclone_remove_mounted_intro = Конфигурация rclone забывает { $remote }: то, что он содержит, остается там, где оно есть, и добавление его снова возвращает его обратно. Skwir первым отключает его.

remote_rclone_remove_title = Удалить { $remote }?

remote_rclone_save = Сохранять

remote_rclone_scheme = rclone не открывает адреса { $scheme }

remote_rclone_server_label = { $name } ({ $kind })

remote_rclone_set_up = Настройка { $remote }

remote_rclone_sign_in = Войдите в { $remote }

remote_rclone_sign_in_page = Откройте страницу входа

remote_rclone_sign_in_waiting = Завершите вход в браузер: rclone ожидает ответа. Если ни одна страница не открылась, откройте ее здесь.

remote_rclone_stopped = клон остановлен

remote_rclone_storage = Хранилище

remote_rclone_trash_box = корзина из коробки

remote_rclone_trash_drive = корзина Google Диска

remote_rclone_trash_jottacloud = корзина Jottacloud

remote_rclone_trash_mega = корзинаное ведро МЕГА

remote_rclone_trash_onedrive = Корзина OneDrive

remote_rclone_trash_pcloud = корзина pCloud

remote_rclone_trash_yandex = корзина яндекс диска

remote_rclone_trying = Пробую { $remote }

remote_rclone_trying_what = rclone перечисляет его вершину, как это было бы при подключении.

remote_rclone_unlisted = rclone не смог его перечислить: { $why }. Оставьте все как есть или вернитесь и измените его.

remote_rclone_unlisted_new = rclone не смог его перечислить: { $why }. Оставьте все как есть или вернитесь и измените его. Кнопка Отмена удаляет его.

remote_rclone_unmount_late = rclone не отпустил его

remote_rclone_unsaid = { $path } нельзя назвать клоном

remote_rclone_you_cancelled = ты отменил

remote_refresh = Обновить удаленные папки

remote_refresh_description = Прочтите еще раз, что смонтировано и какие серверы известны инструментам

remote_remembered_data = Серверы, пароли которых хранятся в связке ключей, по их адресу

remote_reopen_connect = Подключиться к { $name }

remote_reopen_lost = Соединение с { $name } потеряно

remote_reopen_not_connected = { $name } не подключен

remote_rsync_between = rsync копирует между этим компьютером и сервером

remote_rsync_failed = Ошибка rsync ({ $status }): { $said }

remote_rsync_unnamed = { $path } имеет имя, которое rsync не может быть присвоено

remote_runs_failed = Ошибка { $tool } ({ $status }): { $said }

remote_sending = Отправка {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    } на сервер…

remote_server_form_add = Добавлять

remote_server_form_add_afp = Добавить объем AFP

remote_server_form_add_dav = Добавить сервер WebDAV

remote_server_form_add_davs = Добавить сервер WebDAV (HTTPS)

remote_server_form_add_ftp = Добавить FTP-сервер

remote_server_form_add_ftps = Добавить FTP-сервер (TLS)

remote_server_form_add_intro = Сервер по его адресу. С установленным rclone появляется еще семьдесят видов памяти.

remote_server_form_add_nfs = Добавить экспорт NFS

remote_server_form_add_other = Добавить { $kind }

remote_server_form_add_server = Добавить сервер

remote_server_form_add_sftp = Добавить SFTP-сервер

remote_server_form_add_smb = Добавить общий ресурс Windows

remote_server_form_afp = Объем АФП

remote_server_form_afp_detail = Общий том старого Mac или NAS

remote_server_form_already = { $server } уже есть сервер по этому адресу

remote_server_form_dav = ВебДАВ-сервер

remote_server_form_dav_detail = Nextcloud, ownCloud и другие, через HTTP

remote_server_form_davs = WebDAV-сервер (HTTPS)

remote_server_form_davs_detail = Nextcloud, ownCloud и другие

remote_server_form_domain = Домен

remote_server_form_domain_help = Домен или рабочая группа Windows, если он нужен серверу

remote_server_form_edit = Редактировать { $server }

remote_server_form_edit_intro = Сохранил { $kept }. Его параметры монтирования следуют за ним по новому адресу.

remote_server_form_export = Экспорт

remote_server_form_export_help = Путь к экспортированной папке на сервере: /srv/photos

remote_server_form_folder = Папка

remote_server_form_folder_help = Где открыть, на сервере: сверху пусто (SFTP: ваш дом)

remote_server_form_ftp = FTP-сервер

remote_server_form_ftp_detail = Файлы сервера через FTP

remote_server_form_ftps = FTP-сервер (TLS)

remote_server_form_ftps_detail = Файлы сервера по FTP с TLS

remote_server_form_host = Сервер

remote_server_form_host_help = Его имя или адрес: nas.local, files.example.com, 192.168.1.20

remote_server_form_host_needed = Требуется сервер

remote_server_form_intro_kde = Хранится в сетевых папках KDE, где его также перечисляет Dolphin. Его пароль запрашивается при первом подключении.

remote_server_form_intro_skwir = Хранится в списке серверов Skwir. Его пароль запрашивается при первом подключении.

remote_server_form_kind = Тип сервера

remote_server_form_name = Имя

remote_server_form_name_help = Как это называется на боковой панели; собственное имя его адреса, где пусто

remote_server_form_next = Следующий

remote_server_form_nfs = Экспорт NFS

remote_server_form_nfs_detail = Общая папка сервера Unix

remote_server_form_no_part = адрес сервера не имеет части { $key }

remote_server_form_port = Порт

remote_server_form_port_refused = Порт — это число от 1 до 65535

remote_server_form_save = Сохранять

remote_server_form_section = Серверы по их адресу

remote_server_form_sftp = SFTP-сервер

remote_server_form_sftp_detail = Компьютер подключен по ssh

remote_server_form_share = Делиться

remote_server_form_share_help = Имя общей папки и ее папка после /

remote_server_form_smb = Общий ресурс Windows (SMB)

remote_server_form_smb_detail = Общая папка NAS или компьютера

remote_server_form_user = Пользователь

remote_server_form_user_help = Имя, под которым вы входите в систему; пустой для вас (SFTP: как указано в вашей конфигурации ssh)

remote_server_form_volume = Объем

remote_server_form_volume_help = Имя общего тома и его папка после /

remote_servers_kde_read_only = Сетевая папка KDE доступна только для чтения; измените его там, где он управляется

remote_servers_kept_automatic = Автоматический

remote_servers_kept_dolphin = одно из мест Дельфина

remote_servers_kept_fstab = в системном fstab

remote_servers_kept_in = Где хранятся серверы

remote_servers_kept_in_description = Где хранится сервер, добавленный по его адресу.

remote_servers_kept_in_description_more = Автоматически: в сетевых папках KDE на рабочем столе KDE, где их также перечисляет Dolphin, а также в собственном списке Skwir в другом месте; вид КИО не открывается (ФТПС, АФП) всегда в Skwir.

remote_servers_kept_kde = в сетевых папках KDE

remote_servers_kept_rclone = в конфигурации rclone

remote_servers_kept_skwir = в списке Skwir

remote_servers_kio_opens_no = КИО не открывает адрес { $protocol }

remote_servers_list = Серверы, добавленные по их адресам, которые Skwir хранит сам: имя и адрес каждого из них

remote_servers_no_kde_folder = для сетевых папок KDE нет папки данных

remote_servers_none_kept = ни один сервер не находится по адресу { $address }

remote_servers_other_there = по этому адресу хранится другой сервер

remote_servers_taken = { $name } уже есть сервер по этому адресу

remote_sftp_from_here = sftp копирует с этого компьютера на сервер или в пределах одного

remote_sftp_onto_server = sftp копирует на сервер

remote_sftp_unsaid = { $path } нельзя передать на sftp

remote_share_label = { $share } на { $server }

remote_ssh_still_there = { $path } все еще здесь

remote_sshfs_connection_refused = сервер отказал в соединении

remote_sshfs_identity_changed = личность сервера изменилась с момента его последнего посещения: ssh отклоняет его (см. ~/.ssh/known_hosts)

remote_sshfs_identity_unconfirmed = личность сервера не подтверждена

remote_sshfs_login_refused = сервер отклонил вход в систему (неправильный пароль или ключ, который он не принимает)

remote_sshfs_name_not_found = имя сервера не найдено

remote_sshfs_no_answer = сервер не ответил

remote_sshfs_not_windows = sshfs не работает в Windows

remote_system_shares_elsewhere = собственные общие ресурсы системы — это Windows и macOS: здесь их монтируют sshfs, GVfs, KIO или rclone

remote_system_shares_login_refused = сервер отказал во входе

remote_system_shares_no_share = { $address } не называет общий ресурс: smb://server/share

remote_thumbnails = Миниатюры в удаленных папках

remote_thumbnails_always = Всегда

remote_thumbnails_automatic = Автоматический

remote_thumbnails_choice = Миниатюры

remote_thumbnails_description = Для пульта вы ничего не выбрали в его меню: Автоматически показывает их только в локальной сети, так как чтение каждого изображения через Интернет будет медленным.

remote_thumbnails_menu_always = Всегда

remote_thumbnails_menu_automatic = Автоматический

remote_thumbnails_menu_never = Никогда

remote_thumbnails_menu_small = Маленькие файлы

remote_thumbnails_never = Никогда

remote_thumbnails_not_saved = Выбор того, когда файлы на пульте будут показывать миниатюры, не был сохранен: { $error }

remote_thumbnails_of = Миниатюры пульта

remote_thumbnails_of_description = Выберите, когда файлы в удаленной папке будут показывать миниатюры: автоматически, никогда, маленькие или всегда

remote_thumbnails_rule = правило автоматическое, никогда, маленькое или всегда

remote_thumbnails_small = Маленькие файлы

remote_thumbnails_submenu = Миниатюры

remote_tool_failed = { $tool }: { $error }

remote_tool_unknown = Skwir не знает, какой инструмент его смонтировал

remote_tools_failed = { $failures }

remote_unfinished_data = Пульты Skwir rclone начал настраивать и не закончил, по названию

remote_uploads_mount_gone = монтирование { $path } в rclone исчезло до того, как на его сервере появилось то, что было написано

remote_uploads_never_queued = { $path } так и не попал в очередь rclone: ​​программа все еще держит его открытым, а на сервере его нет

remote_uploads_no_answer = rclone не ответил в течение { $seconds } с: возможно, его сервер перестал отвечать

remote_uploads_no_cache_mode = rclone не сказал, какой кеш он хранит

remote_uploads_refused = сервер отказался { $name } {
    $tries ->
    [one] { $tries } время
    [few] { $tries } раза
    [many] { $tries } раз
   *[other] { $tries } раз
    }: rclone сохраняет его на этом диске и пытается еще раз

remote_winfsp_loopback = монтирование на Windows отвечает на петлю

remote_winfsp_missing = WinFsp не установлен: rclone монтируется через него в Windows

remote_winfsp_no_login_folder = нет папки для входа в систему
