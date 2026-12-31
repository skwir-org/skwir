# Russian catalog of skwir-platform, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
access_ace_group = группа { $group }: { $how ->
        [deny] запрещено: { $rights }
       *[allow] { $rights }
    }

# draft
access_ace_user = пользователь { $user }: { $how ->
        [deny] запрещено: { $rights }
       *[allow] { $rights }
    }

# draft
access_acl = Список доступа

# draft
access_acl_default = По умолчанию для новых элементов

# draft
access_acl_group = группа { $group }: { $permissions }

# draft
access_acl_mask = не более { $permissions }

# draft
access_acl_others = остальные: { $permissions }

# draft
access_acl_owner = владелец: { $permissions }

# draft
access_acl_owning_group = группа: { $permissions }

# draft
access_acl_user = пользователь { $user }: { $permissions }

# draft
access_capabilities = Привилегии

# draft
access_rights_full = полный доступ

# draft
access_rights_modify = изменение

# draft
access_rights_read = чтение

# draft
access_rights_read_run = чтение и выполнение

# draft
access_rights_special = особые разрешения

# draft
access_rights_write = запись

# draft
apps_default_refused = система не назначила { $app } приложением по умолчанию

# draft
apps_default_unanswered = система не сообщила, назначено ли { $app } приложением по умолчанию

# draft
apps_ended = Сбой приложения { $app }: { $why }

# draft
apps_launch_failed = не удалось запустить { $app }: { $error }

# draft
apps_list_read_only = список приложений по умолчанию доступен только для чтения; измените его там, где он настраивается

# draft
apps_no_command = у приложения { $app } не указана команда запуска

# draft
apps_no_config_dir = нет папки конфигурации

# draft
apps_windows_dialog_open = Окно Windows «Открыть с помощью» уже открыто и ждёт вашего выбора

# draft
apps_windows_gone = Не удалось запустить { $app }: этого приложения больше нет в списке Windows

# draft
apps_windows_no_shell = Оболочка Windows не ответила

# draft
archive_changed = Архив изменился с тех пор, как был показан; выберите его снова

# draft
archive_gone = Архива больше нет

# draft
archive_handing_failed = не удалось передать файлы для архивации

# draft
archive_helper_exited = программа для работы с архивами неожиданно завершилась

# draft
archive_helper_failed = сбой программы для работы с архивами ({ $status })

# draft
archive_helper_not_started = не удалось запустить программу для работы с архивами

# draft
archive_helper_timed_out = программа для работы с архивами не ответила вовремя

# draft
archive_install = Чтобы открывать архивы, установите { $program }

# draft
archive_member_missing = Этого файла больше нет в архиве

# draft
archive_member_nowhere = Некуда записать файл из архива

# draft
archive_member_too_large = Файл в архиве больше, чем допускает предпросмотр ({ $size })

# draft
archive_nowhere = Некуда записать архив

# draft
archive_part_changed = { $name }: файл изменился во время чтения

# draft
archive_part_unread = не удалось прочитать { $name }

# draft
archive_password_zip_only = Защитить паролем можно только архив ZIP

# draft
archive_quarantine_unheld = не удалось поместить { $name } в карантин

# draft
archive_quarantine_unread = не удалось прочитать метку карантина этого архива

# draft
ark_not_asked = Ark не удалось распаковать файлы в { $folder }: { $error }

# draft
ark_not_yet = Распаковка файлов, перетащенных из Ark, пока недоступна в { $system }

# draft
askpass_unsupported = запрос пароля через ssh пока недоступен в этой системе

# draft
convert_calibre_empty = calibre создал пустую копию

# draft
convert_calibre_none = calibre не создал копию (книга может быть защищена)

# draft
convert_copy_unread = не удалось прочитать копию вспомогательной программы

# draft
convert_empty_copy = вспомогательная программа записала пустую копию

# draft
convert_failed = Не удалось создать копию в этом формате ({ $status }): { $said }

# draft
convert_install = Чтобы преобразовывать файлы, установите { $program }

# draft
convert_media_empty = ffmpeg создал пустую копию

# draft
convert_media_cut_short = ffmpeg не смог прочитать файл целиком: { $said }

# draft
convert_media_failed = ffmpeg не смог создать копию ({ $status }): { $said }

# draft
convert_media_none = ffmpeg не создал копию

# draft
convert_media_unread = ffmpeg не смог его прочитать

# draft
convert_no_copy = вспомогательная программа не создала копию

# draft
convert_no_pages = Ни одна страница не отрисована

# draft
convert_no_sound = В нём нет звука

# draft
convert_office_empty = LibreOffice создал пустую копию

# draft
convert_office_none = LibreOffice не создал копию (файл может быть защищён паролем или повреждён)

# draft
convert_pages_empty = Созданная копия пуста

# draft
convert_pages_none = Копия не создана

# draft
convert_pandoc_empty = Pandoc создал пустую копию

# draft
convert_pandoc_none = Pandoc не создал копию

# draft
convert_silent = программа преобразования ничего не ответила

# draft
convert_system_none = Система не создала копию

# draft
convert_system_not_yet = Запись { $format } средствами системы пока недоступна в { $system }

# draft
convert_unwritten = Не удалось записать { $path }

# draft
desktop_dock_percent = { $percent }%

# draft
desktop_notice_show = Показать

# draft
desktop_notice_stop = Остановить все

# draft
desktop_open = Открыть Skwir

# draft
desktop_style_portal = портал

# draft
desktop_tray_go_on = Продолжить

# draft
desktop_tray_open = Открыть Skwir

# draft
desktop_tray_pause = Приостановить все

# draft
desktop_tray_stop = Остановить все и выйти

# draft
diagram_failed = Не удалось нарисовать диаграмму: { $said }

# draft
diagram_install = Чтобы видеть диаграммы, установите { $program }

# draft
diagram_install_nix = Чтобы видеть диаграммы, включите { $flag } в пакете Skwir для Nix

# draft
diagram_too_long = Диаграмма слишком длинная, чтобы её нарисовать

# draft
document_changed = документ изменился; откройте предпросмотр заново

# draft
document_compose_folder = не удалось создать папку для сборки документа

# draft
document_compose_keep = не удалось сохранить собранный документ

# draft
document_locate_too_long = искомый фрагмент текста слишком длинный

# draft
document_reopen = программа чтения документов была перезапущена, но не открыла документ

# draft
document_search_too_long = поисковый запрос слишком длинный

# draft
document_worker_exited = программа чтения документов неожиданно завершилась

# draft
document_worker_stopped = программа чтения документов остановилась при запуске

# draft
document_worker_timed_out = программа чтения документов не ответила вовремя

# draft
exec_backslash = обратная косая черта вне кавычек оставляет следующий символ как есть: заключите путь с такими чертами в кавычки или пишите каждую черту как \\

# draft
exec_code_alone = `{ $code }` обозначает несколько файлов, поэтому должен быть отдельным аргументом

# draft
exec_code_in_quotes = `{ $code }` внутри кавычек не заменяется: вынесите его из кавычек

# draft
exec_empty = строка пуста: она должна начинаться с программы, которую нужно запустить

# draft
exec_lone_percent = знак процента пишется как %%

# draft
exec_one_code = файлы указываются в строке один раз: %f, %u, %F или %U

# draft
exec_open_quote = кавычка открыта, но не закрыта

# draft
exec_program_first = строка должна начинаться с программы, которую нужно запустить

# draft
exec_shell_character = `{ $character }` имеет особое значение для командной оболочки, но эту строку оболочка не читает: заключите символ в кавычки или запустите строку как sh -c "…" sh %F

# draft
exec_unknown_code = `{ $code }` здесь не является кодом поля: файлы обозначают %f, %u, %F и %U, а знак процента — %%

# draft
exif_aperture = Диафрагма

# draft
exif_aperture_value = f/{ $f }

# draft
exif_artist = Автор

# draft
exif_camera = Камера

# draft
exif_copyright = Авторские права

# draft
exif_exposure = Выдержка

# draft
exif_exposure_fraction = 1/{ $denominator } с

# draft
exif_exposure_seconds = { $seconds } с

# draft
exif_flash = Вспышка

# draft
exif_focal_length = Фокусное расстояние

# draft
exif_focal_length_value = { $mm } мм

# draft
exif_iso = ISO

# draft
exif_latitude_longitude = { $latitude }; { $longitude }

# draft
exif_lens = Объектив

# draft
exif_orientation = Ориентация

# draft
exif_position = Координаты

# draft
exif_software = Программа

# draft
exif_taken = Дата съёмки

# draft
file_manager_not_yet = Ответы на запросы других программ пока недоступны в { $system }

# draft
file_no_folder = в пути { $path } нет папки

git_bare = В bare-репозитории нет рабочих файлов

# draft
git_history_failed = Не удалось прочитать историю: { $said }

# draft
git_install_history = Чтобы видеть историю коммитов, установите { $program }

# draft
git_install_status = Чтобы видеть состояние файлов в Git, установите { $program }

# draft
git_not_commit = Это не коммит: { $id }

# draft
git_patch_not_written = Не удалось записать изменения коммита

# draft
git_status_failed = Не удалось прочитать состояние файлов в Git: { $said }

# draft
grammars_config_invalid = файл конфигурации не является правильным JSON ({ $error }), поэтому указанные в нём папки парсеров не читаются

# draft
grammars_config_unreadable = не удаётся прочитать файл конфигурации, поэтому указанные в нём папки парсеров не читаются

# draft
grammars_emacs_no_colors = Emacs не хранит цвета вместе с грамматиками: поместите репозиторий грамматики в папку грамматик Skwir (собирать её не нужно)

# draft
grammars_library_outside = библиотека { $library } находится вне папки грамматики

# draft
grammars_library_refused = не удаётся использовать { $source ->
        [skwir] библиотеку из папки Skwir
        [tree-sitter] библиотеку tree-sitter CLI
        [zed] библиотеку Zed
        [helix] библиотеку Helix
        [neovim] библиотеку Neovim
        [emacs] библиотеку Emacs
       *[system] системную библиотеку
    } ({ $why })

# draft
grammars_no_highlights = для этого языка не найден запрос подсветки (highlights): поместите репозиторий грамматики в папку грамматик Skwir (собирать её не нужно)

# draft
grammars_no_highlights_repository = запроса подсветки (highlights) нет ни в репозитории, ни в системе

# draft
grammars_no_library = нет библиотеки: соберите грамматику (`tree-sitter build`)

# draft
grammars_parser_dir_missing = эта папка парсеров указана в файле конфигурации, но не существует

# draft
grammars_queries_not_lent = вместе с ней не установлены запросы, а запросы { $editor ->
        [zed] Zed
        [helix] Helix
        [emacs] Emacs
       *[neovim] Neovim
    } не применяются к чужой библиотеке: поместите репозиторий грамматики в папку грамматик Skwir (собирать её не нужно)

# draft
grammars_repository_queries_refused = запросы из репозитория не подходят к { $source ->
        [skwir] библиотеке из папки Skwir
        [tree-sitter] библиотеке tree-sitter CLI
        [zed] библиотеке Zed
        [helix] библиотеке Helix
        [neovim] библиотеке Neovim
        [emacs] библиотеке Emacs
       *[system] системной библиотеке
    } ({ $why }): переключите репозиторий на ту ревизию, из которой собрана библиотека

# draft
grammars_source_label = { $source ->
        [skwir] Skwir
        [tree-sitter] tree-sitter CLI
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] система
    }

# draft
grammars_source_short = { $source ->
        [skwir] Папка Skwir
        [tree-sitter] tree-sitter CLI
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] Система
    }

# draft
grammars_system_queries_refused = системные запросы не подходят к { $source ->
        [skwir] библиотеке из папки Skwir
        [tree-sitter] библиотеке tree-sitter CLI
        [zed] библиотеке Zed
        [helix] библиотеке Helix
        [neovim] библиотеке Neovim
        [emacs] библиотеке Emacs
       *[system] системной библиотеке
    } ({ $why }): поместите в папку грамматик Skwir репозиторий грамматики той ревизии, из которой собрана библиотека

# draft
grammars_too_deep_cli = на одну папку глубже, чем нужно: читаются только папки непосредственно в { $folder }; добавьте { $inner } в parser-directories или создайте ссылку на репозиторий в папке грамматик Skwir

# draft
grammars_too_deep_skwir = на одну папку глубже, чем нужно: Skwir читает только папки непосредственно в своей папке грамматик ({ $folder }); переместите репозиторий туда или создайте там ссылку на него

# draft
highlight_bat_first = Сначала bat

# draft
highlight_block_too_long = блок больше { $size }

# draft
highlight_default = По умолчанию

# draft
highlight_not_found = { $theme } (не найдена)

# draft
highlight_tree_sitter_first = Сначала tree-sitter

# draft
http_bad_redirect = сервер перенаправил запрос туда, куда переходить нельзя

# draft
http_broke_off = соединение с сервером прервалось

# draft
http_cancelled = загрузка остановлена

# draft
http_no_route = сервер недоступен из этой сети

# draft
http_not_address = это не адрес

# draft
http_not_secure = не удалось установить защищённое соединение с сервером

# draft
http_proxy_unspoken = заданный прокси-сервер работает через TLS, а Skwir это не поддерживает

# draft
http_refused = сервер отклонил соединение

# draft
http_stalled = сервер перестал передавать данные

# draft
http_status = сервер ответил { $status }

# draft
http_stopped = выполнение запросов прекратилось

# draft
http_timed_out = сервер не ответил вовремя

# draft
http_too_large = ответ сервера больше, чем ожидалось

# draft
http_unreachable = не удалось связаться с сервером

# draft
inspection_blocks_notice = { $count ->
        [1] Показан только первый блок · остальное — по кнопке «Исходный текст»
        [one] Показаны только первые { $count } блок · остальное — по кнопке «Исходный текст»
        [few] Показаны только первые { $count } блока · остальное — по кнопке «Исходный текст»
        [many] Показаны только первые { $count } блоков · остальное — по кнопке «Исходный текст»
       *[other] Показаны только первые { $count } блока · остальное — по кнопке «Исходный текст»
    }

# draft
inspection_count = { $count }

# draft
inspection_drawing_inflated = Рисунок слишком большой, чтобы его прочитать

# draft
inspection_drawing_too_large = Рисунок больше, чем допускает предпросмотр ({ $size })

# draft
inspection_embedded_image_limit = Встроенное изображение больше, чем допускает предпросмотр ({ $size })

# draft
inspection_hex_offset = Смещение

# draft
inspection_image_too_large = Встроенное изображение больше { $size }

# draft
inspection_lines = { $count ->
        [one] { $count } строка
        [few] { $count } строки
        [many] { $count } строк
       *[other] { $count } строки
    }

# draft
inspection_not_regular = предпросмотр возможен только для обычного файла

# draft
inspection_read_as = Прочитано в кодировке { $encoding }

# draft
inspection_show_on_map = Показать на карте

# draft
inspection_svg_no_size = У рисунка SVG нет размера

# draft
inspection_text_too_large = Текст больше, чем допускает предпросмотр ({ $size })

# draft
inspection_xml_doctype = его объявление типа документа (DOCTYPE) не поддерживается

# draft
inspection_xml_entities = после раскрытия сущностей он больше { $size }

# draft
inspection_xml_too_deep = вложенность его элементов больше { $count ->
        [one] { $count } уровня
        [few] { $count } уровней
        [many] { $count } уровней
       *[other] { $count } уровня
    }

# draft
line_channel_closed = вспомогательная программа закрыла приём запросов

# draft
line_channel_not_reading = вспомогательная программа не читает запросы

# draft
line_channel_start = не удалось запустить { $program }

# draft
math_failed = Не удалось отобразить формулы: { $said }

# draft
math_install = Чтобы видеть формулы, установите { $program }

# draft
math_install_nix = Чтобы видеть формулы, включите { $flag } в пакете Skwir для Nix

# draft
media_control_refused = Проигрыватель не смог этого сделать: { $why }

# draft
media_controls_busy = проигрыватель занят или уже закрыт

# draft
media_frame_slot = не удалось выделить память для кадров видео

# draft
media_missing_plugin = Для воспроизведения нужен плагин GStreamer, который не установлен: { $what }. Большинство форматов поддерживают наборы плагинов GStreamer bad и ugly.

# draft
media_missing_plugin_carried = Skwir не может это воспроизвести: в поставляемом с ним GStreamer нет нужного плагина: { $what }.

# draft
media_missing_plugin_elsewhere = Для воспроизведения нужен плагин GStreamer, который не установлен: { $what }. Его нет ни в одном из установленных здесь наборов плагинов GStreamer.

# draft
media_missing_plugin_full = Для воспроизведения нужен плагин GStreamer, который не установлен: { $what }. Большинство форматов поддерживают наборы плагинов GStreamer bad и ugly; их устанавливает { $package }.

# draft
media_missing_plugin_nix = Для воспроизведения нужен плагин GStreamer, который не установлен: { $what }. Большинство форматов поддерживают наборы плагинов GStreamer bad и ugly; они есть в варианте full пакета Skwir для Nix, или укажите их в gstPlugins.

# draft
media_worker_exited = программа воспроизведения завершилась

# draft
media_worker_stopped = программа воспроизведения остановилась при запуске

# draft
media_worker_timed_out = программа воспроизведения не запустилась вовремя

# draft
mime_kind_archives = Архивы

# draft
mime_kind_audio = Музыка и аудио

# draft
mime_kind_documents = Документы

# draft
mime_kind_folders = Папки

# draft
mime_kind_fonts = Шрифты

# draft
mime_kind_images = Изображения

# draft
mime_kind_presentations = Презентации

# draft
mime_kind_programs = Программы

mime_kind_spreadsheets = Таблицы

# draft
mime_kind_text = Текст и код

# draft
mime_kind_videos = Видео

# draft
mime_own_age = Зашифрованный файл (age)

# draft
mime_own_cryptomator = Хранилище Cryptomator

# draft
mime_own_gocryptfs = Хранилище gocryptfs

# draft
mime_own_veracrypt = Том VeraCrypt

# draft
mime_unnamed = Файл

# draft
mime_unnamed_extension = Файл { $extension }

# draft
model_failed = Не удалось нарисовать модель: { $said }

# draft
model_install = Чтобы видеть 3D-модели, установите { $program }

# draft
mp4_position = Координаты

# draft
open_launch_failed = не удалось запустить { $program }: { $error }

# draft
open_no_command = не указана команда для запуска

# draft
open_no_terminal = не найден эмулятор терминала (задайте $TERMINAL)

# draft
open_not_geo = это не место на карте

# draft
open_not_web_or_mail = отсюда открываются только ссылки на веб-страницы и почтовые адреса

# draft
open_opener_failed = { $opener }: { $ending }

# draft
open_path_failed = не удалось открыть { $path }: { $error }

# draft
open_terminal_never_ran = терминал не выполнил команду

# draft
open_with_package_failed = не удалось открыть с помощью { $app }: { $error }

# draft
open_with_package_not_an_application = { $app } — не приложение

# draft
open_with_package_not_yet = Открытие файлов с помощью пакета приложения пока недоступно в { $system }

# draft
packs_cancelled = загрузка модели остановлена

# draft
packs_fetch_removing = модель удаляется: загрузите её, когда удаление закончится

# draft
packs_fetch_under_way = модель уже загружается

# draft
packs_file_altered = { $file } — не тот файл, который указан в описании модели

# draft
packs_line_carried = { $task } · { $size } · входит в пакет Skwir

# draft
packs_line_own = { $task } · { $size } · в вашей папке данных

# draft
packs_line_system = { $task } · { $size } · установлена для всех пользователей этого компьютера

# draft
packs_manifest_broken = описание модели содержит ошибки

# draft
packs_not_own = эту модель установили не вы, а система или пакет

# draft
packs_original_not_static = Skwir не может уменьшить матрицу исходной модели

# draft
packs_remove_fetching = модель загружается: удалите её, когда загрузка закончится

# draft
packs_task_text_embedding = Понимает смысл текстов

# draft
packs_task_unknown = Для задачи, неизвестной этой версии Skwir

# draft
places_bitlocker_asks = Windows сама запрашивает пароль диска BitLocker: откройте диск

# draft
places_bookmarks_read_only = файл закладок доступен только для чтения; измените его там, где он настраивается

# draft
places_device_gone = устройства { $device } больше нет

# draft
places_diskutil_no_mount_point = diskutil не сообщил, куда подключил том

# draft
places_diskutil_unrun = не удалось запустить diskutil: { $error }

# draft
places_drive = { $label } ({ $letter })

# draft
places_image_partitions = В этом образе есть разделы, как на целом диске: Skwir пока их не открывает

# draft
places_kept_by_finder = { $name } — элемент боковой панели Finder: изменить его можно только в Finder

# draft
places_kept_by_quick_access = Имена и порядок папок быстрого доступа задаёт Проводник: измените { $name } там

# draft
places_local_disk = Локальный диск ({ $letter })

# draft
places_mount_not_yet = Подключение томов пока недоступно в { $system }

# draft
places_no_config_dir = нет папки конфигурации

# draft
places_no_filesystem = в нём нет файловой системы, известной этой системе

# draft
places_not_pinned = не удалось закрепить { $name } на панели быстрого доступа

# draft
places_not_unpinned = не удалось открепить { $name } от панели быстрого доступа

# draft
places_passphrase_refused = Парольная фраза не принята

# draft
places_password_unasked = нужен пароль, но не запущена программа, которая бы его запросила (агент аутентификации polkit)

# draft
places_pin_unanswered = Быстрый доступ пока не ответил: { $name } появится в закладках, когда будет там закреплено

# draft
places_root = Корневая папка
    .gender = feminine
    .genitive = Корневой папки
    .accusative = Корневую папку
    .in = в Корневой папке

# draft
places_system_asks_not = Эта система сама не запрашивает парольную фразу тома

# draft
places_udisks_silent = служба udisks не ответила вовремя

# draft
places_udisks_unreached = не удалось связаться с udisks: { $error }

# draft
places_unmount_not_yet = Отключение томов пока недоступно в { $system }

# draft
places_unpin_unanswered = Быстрый доступ пока не ответил: { $name } исчезнет из закладок, когда будет там откреплено

# draft
portals_changed_since = файл был изменён после того, как его записал Skwir, и оставлен как есть

# draft
portals_linked = это ссылка на { $target }, которой управляет другая программа: сделайте выбор там

# draft
portals_no_config_folder = Нет папки конфигурации, в которую можно записать выбор

# draft
portals_not_utf8 = он не в кодировке UTF-8

# draft
preview_changed = файл изменился во время предпросмотра

# draft
preview_changed_converting = файл изменился во время преобразования

# draft
preview_changed_opening = файл изменился во время открытия документа

# draft
preview_install_audio = Чтобы воспроизвести этот файл, установите { $program } и плагины воспроизведения GStreamer

# draft
preview_install_audio_nix = Чтобы воспроизвести этот файл, включите { $flag } в пакете Skwir для Nix

# draft
preview_install_audio_package = Чтобы воспроизвести этот файл, установите { $package }

# draft
preview_install_engine = Чтобы читать документы с помощью { $engine }, установите { $program } и нужную библиотеку

# draft
preview_install_engine_nix = Чтобы читать документы с помощью { $engine }, включите { $flag } в пакете Skwir для Nix

# draft
preview_install_engine_package = Чтобы читать документы с помощью { $engine }, установите { $package }

# draft
preview_install_video = Чтобы воспроизвести этот файл, установите { $program } и плагины воспроизведения GStreamer; иначе выберите «Стоп-кадры» в настройке «Движок видео»

# draft
preview_install_video_nix = Чтобы воспроизвести этот файл, включите { $flag } в пакете Skwir для Nix; иначе выберите «Стоп-кадры» в настройке «Движок видео»

# draft
preview_install_video_package = Чтобы воспроизвести этот файл, установите { $package }; иначе выберите «Стоп-кадры» в настройке «Движок видео»

# draft
preview_no_pages = в PDF нет страниц, которые можно прочитать

# draft
preview_office_no_pdf = LibreOffice не удалось создать PDF (возможно, файл зашифрован или не поддерживается)

# draft
preview_office_not_pdf = результат преобразования — не PDF

# draft
preview_output_too_large = полученный предпросмотр слишком большой

# draft
preview_pdfium_library_missing = Библиотеки PDFium нет по пути { $path }, указанному в настройках (Настройки › Чтение › Документы › Библиотека PDFium)

# draft
preview_too_wide = размеры предпросмотра превышают предел

# draft
preview_unknown_backend = неизвестный движок PDF; выберите auto, pdfium, poppler или mupdf

# draft
print_accept = Напечатать

# draft
print_dialog_ended = диалог печати завершился ({ $code })

# draft
print_dialog_pages = страницы { $ranges } из диалога печати: { $refused }

# draft
print_dialog_stopped = диалог печати прервался

# draft
print_job_empty_pdf = программа подготовки к печати создала пустой PDF

# draft
print_job_failed = Не удалось создать PDF ({ $status }): { $said }

# draft
print_job_install = Чтобы печатать, установите { $program }

# draft
print_job_lines_cut = { $count ->
        [1] Печатается только первая строка
        [one] Печатаются только первые { $count } строка
        [few] Печатаются только первые { $count } строки
        [many] Печатаются только первые { $count } строк
       *[other] Печатаются только первые { $count } строки
    }

# draft
print_job_no_pdf = программа подготовки к печати не создала PDF

# draft
print_job_silent = программа подготовки к печати ничего не ответила

# draft
print_job_unwritten = не удалось записать { $path }

# draft
print_needs_pdfium = для печати нужна библиотека PDFium, а её нет

# draft
print_no_dialog = эта рабочая среда не показывает диалог печати (её портал печати: { $error })

# draft
print_no_token = диалог печати не вернул токен

# draft
print_not_taken = система печати рабочей среды не приняла задание ({ $code })

# draft
print_not_yet = Печать пока недоступна в { $system }

# draft
print_portal_silent = портал печати перестал отвечать

# draft
print_portal_stopped = портал печати прекратил работу

# draft
print_portal_unheard = не удаётся получать ответы портала печати

# draft
print_refused = принтер не принял документ: { $error }

# draft
print_settings_short = настройки принтера получены не полностью

# draft
process_crashed = аварийное завершение ({ $signal })

# draft
process_ended_by_signal = остановка по сигналу { $signal }

# draft
process_ended_saying = { $ending }: { $errors }

# draft
process_ended_status = завершение с кодом { $status }

# draft
process_failed = Сбой { $program } ({ $status }): { $said }

# draft
process_interpreter_cannot_start = в первой строке для запуска указан { $interpreter }, но он не запускается: { $why }

# draft
process_interpreter_missing = в первой строке для запуска указан { $interpreter }, но его здесь нет

# draft
process_interpreter_windows_lines = строки заканчиваются как в Windows, поэтому система ищет { $interpreter } с символом возврата каретки в конце

# draft
process_loader_missing = программа собрана для системы, в которой есть { $loader }, а здесь его нет

# draft
process_not_installed = программа { $program } не установлена

# draft
process_older_build = { $error }. Возможная причина: { $program } из более старой сборки Skwir. Пересоберите или переустановите эту программу

# draft
process_other_build = { $error }. Возможная причина: { $program } из другой сборки Skwir ({ $theirs }; версия Skwir — { $ours }). Пересоберите или переустановите эту программу

# draft
process_secret_descriptor_not_yet = Передача парольной фразы программе { $program } пока недоступна в { $system }

# draft
process_stalled_minutes = Программа { $program } остановлена: она не сообщала о ходе работы { $count ->
        [one] { $count } минуту
        [few] { $count } минуты
        [many] { $count } минут
       *[other] { $count } минуты
    }

# draft
process_stalled_seconds = Программа { $program } остановлена: она не сообщала о ходе работы { $count ->
        [one] { $count } секунду
        [few] { $count } секунды
        [many] { $count } секунд
       *[other] { $count } секунды
    }

# draft
process_start = не удалось запустить { $program }

# draft
process_timed_out = программа { $program } не завершилась вовремя

# draft
process_too_much_input = { $program }: слишком много входных данных

# draft
process_too_much_output = { $program }: слишком много выходных данных

# draft
process_updated_build = { $error }. Skwir был обновлён до версии { $version }, пока был открыт: перезапустите его, чтобы завершить обновление

# draft
recent_list_unread = Не удалось прочитать список недавних файлов рабочей среды: { $error }

# draft
recent_list_unreadable = Skwir не может разобрать список недавних файлов рабочей среды

# draft
recent_read_only = Список недавних файлов доступен только для чтения; измените его там, где он настраивается

# draft
recent_spotlight_refused = Spotlight отказался перечислить недавние файлы

# draft
recent_spotlight_slow = Spotlight не ответил вовремя: не удалось получить список недавних файлов

# draft
recent_windows_no_folder = Windows не сообщила, где находится её папка недавних файлов

# draft
recent_windows_unread = Не удалось прочитать папку недавних файлов Windows: { $error }

# draft
rich_preview_page_no_size = у страницы нет размера

# draft
rich_preview_stylesheet_limit = Таблица стилей больше, чем допускает предпросмотр ({ $size })

# draft
sandbox_converter_not_yet = Запуск преобразователя в изоляции от ваших файлов пока недоступен в { $system }

# draft
sandbox_needs_bubblewrap = Для работы в изоляции от ваших файлов нужна программа bubblewrap

# draft
sandbox_needs_sandbox = Для работы в изоляции от ваших файлов нужна системная песочница

# draft
sandbox_plugin_not_yet = Запуск программы плагина в изоляции от ваших файлов пока недоступен в { $system }

# draft
secrets_no_keyring = Связка ключей не ответила: { $error }

# draft
secrets_not_text = Секрет из связки ключей — не текст

# draft
secrets_unsupported = В этой системе связка ключей пока не поддерживается

# draft
service_entry_control_character = { $part } содержит символ, который диспетчер служб не читает

# draft
service_entry_ended = программа завершилась ({ $status })

# draft
service_entry_journal = { $error } (причину покажет journalctl --user -u { $unit })

# draft
service_entry_no_config = нет папки конфигурации

# draft
service_entry_no_home = нет домашней папки

# draft
service_entry_no_schtasks = нет программы schtasks Планировщика заданий

# draft
service_entry_no_systemd = здесь нет systemd (не найдена программа systemctl)

# draft
service_entry_no_user = Windows не сообщает имя пользователя (USERNAME)

# draft
service_entry_not_text = { $part } — не текст, который может прочитать диспетчер служб

# draft
service_entry_not_yet = Запуск программ диспетчером служб пока недоступен в { $system }

# draft
service_entry_read_only = файл { $file } доступен только для чтения; измените его там, где он настраивается

# draft
shares_login_refused = сервер отказал во входе

# draft
shares_netfs_not_yet = Подключение сетевых папок через NetFS пока недоступно в { $system }

# draft
shares_no_address = { $address } — не адрес, понятный системе

# draft
shares_no_mount_point = NetFS не сообщила точку подключения

# draft
shares_windows_not_yet = Сетевые папки Windows пока недоступны в { $system }

# draft
shell_environment_failed = сбой { $shell }: { $status }

# draft
shrink_copy_unread = не удалось прочитать уменьшенную копию

# draft
shrink_empty_copy = программа уменьшения создала пустую копию

# draft
shrink_failed = Не удалось создать уменьшенную копию ({ $status }): { $said }

# draft
shrink_gone = файла { $path } больше нет

# draft
shrink_install = Чтобы создавать уменьшенные копии, установите { $program }

# draft
shrink_no_copy = программа уменьшения не создала копию

# draft
shrink_no_smaller = программа уменьшения создала копию не меньше исходного файла

# draft
shrink_silent = программа уменьшения ничего не ответила

# draft
shrink_unread = не удалось прочитать { $path }

# draft
shrink_unwritten = не удалось записать { $path }

# draft
tree_sitter_ended = программа tree-sitter завершила работу

# draft
tree_sitter_ended_why = программа tree-sitter завершила работу: { $why }

# draft
tree_sitter_exited = программа tree-sitter неожиданно завершилась

# draft
tree_sitter_install = Чтобы подсвечивать код с помощью грамматик tree-sitter, установите { $program }

# draft
tree_sitter_no_answer = программа tree-sitter не ответила за { $count ->
        [one] { $count } секунду
        [few] { $count } секунды
        [many] { $count } секунд
       *[other] { $count } секунды
    }

# draft
tree_sitter_not_started = программа tree-sitter не запустилась за { $count ->
        [one] { $count } секунду
        [few] { $count } секунды
        [many] { $count } секунд
       *[other] { $count } секунды
    }

# draft
tree_sitter_timed_out = программа tree-sitter не ответила вовремя и была остановлена

# draft
tree_sitter_too_large = текст больше { $size }

# draft
tree_sitter_too_many = найдено больше грамматик, чем можно передать программе tree-sitter за один раз

# draft
windows_no_user = Windows не сообщает имя пользователя

# draft
windows_unlock_silent = диалог разблокировки Windows не ответил

# draft
windows_unlock_unopened = не удалось открыть диалог разблокировки Windows: { $error }

# draft
open_not_launcher = это не адрес программы запуска игр
