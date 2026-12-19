access_ace_group = группа { $group }: {
    $how ->
    [deny] отказано { $rights }
   *[allow] { $rights }
    }

access_ace_user = пользователь { $user }: {
    $how ->
    [deny] отказано { $rights }
   *[allow] { $rights }
    }

access_acl = Список доступа

access_acl_default = По умолчанию для новых элементов

access_acl_group = группа { $group }: { $permissions }

access_acl_mask = максимум { $permissions }

access_acl_others = другие: { $permissions }

access_acl_owner = владелец: { $permissions }

access_acl_owning_group = группа: { $permissions }

access_acl_user = пользователь { $user }: { $permissions }

access_capabilities = Возможности

access_rights_full = полный контроль

access_rights_modify = изменить

access_rights_read = читать

access_rights_read_run = читай и беги

access_rights_special = особые права

access_rights_write = писать

apps_default_refused = система не сделала { $app } по умолчанию

apps_default_unanswered = система не сказала, является ли { $app } значением по умолчанию

apps_ended = Ошибка { $app }: { $why }

apps_launch_failed = запустить { $app }: { $error }

apps_list_read_only = список приложений по умолчанию доступен только для чтения; измените его там, где он управляется

apps_no_command = { $app } не имеет команды для запуска

apps_no_config_dir = нет каталога конфигурации

apps_windows_dialog_open = Диалоговое окно «Открыть с помощью» Windows уже открыто и ожидает выбора

apps_windows_gone = { $app } не удалось запустить: Windows больше не отображает его

apps_windows_no_shell = Оболочка Windows не ответила

archive_changed = Архив изменен с момента его появления в списке; выберите его еще раз

archive_gone = Архив пропал

archive_handing_failed = передача файлов не удалась

archive_helper_exited = помощник по архивированию неожиданно завершил работу

archive_helper_failed = не удалось выполнить помощник по архивированию ({ $status })

archive_helper_not_started = помощник по архивированию не смог запуститься

archive_helper_timed_out = Время ожидания помощника по архивированию истекло

archive_install = Установите { $program }, чтобы открывать архивы

archive_member_missing = Отсутствует член архива

archive_member_nowhere = Некуда написать члена

archive_member_too_large = Предварительный просмотр участника превышает лимит { $size }

archive_nowhere = Некуда записать архив

archive_part_changed = { $name } изменился по мере прочтения

archive_part_unread = { $name } не удалось прочитать

archive_password_zip_only = Только ZIP-архив может иметь пароль

archive_quarantine_unheld = { $name } не удалось поместить на карантин

archive_quarantine_unread = карантин архива не может быть прочитан

ark_not_asked = Арк не смог извлечься в { $folder }: { $error }

ark_not_yet = Извлечение того, что вытащили из Ark, пока недоступно на { $system }

askpass_unsupported = запрос пароля через ssh пока недоступен в этой системе

desktop_dock_percent = { $percent }%

desktop_notice_show = Показывать

desktop_notice_stop = Остановить все

desktop_open = Открыть Skwir

desktop_style_portal = портал

desktop_tray_go_on = Продолжать

desktop_tray_open = Открыть Skwir

desktop_tray_pause = Приостановить все

desktop_tray_stop = Остановить все и уйти

diagram_failed = Диаграмму невозможно нарисовать: { $said }

diagram_install = Установите { $program } для рисования диаграмм

diagram_install_nix = Включите { $flag } в пакете Skwir Nix, чтобы рисовать диаграммы

diagram_too_long = Схема слишком длинная, чтобы ее можно было нарисовать

document_changed = документ изменен; снова открыть предварительный просмотр

document_compose_folder = папка, в которую будет помещен документ

document_compose_keep = сохранить составленный документ

document_locate_too_long = текст для поиска превышает лимит

document_reopen = документ-работник был запущен снова, но не открыл документ

document_search_too_long = поисковый запрос превышает лимит

document_worker_exited = документ-работник неожиданно завершил работу

document_worker_stopped = документ-работник остановлен во время запуска

document_worker_timed_out = Время ожидания документаторщика истекло

exec_backslash = обратная косая черта вне кавычек сохраняет символ после него как есть: поместите путь с обратной косой чертой в кавычки или запишите каждую обратную косую черту как \\

exec_code_alone = `{ $code }` обозначает несколько файлов, поэтому является отдельным аргументом

exec_code_in_quotes = `{ $code }` не заменяется внутри кавычек: вынесите его из них

exec_empty = строка пуста: она начинается с запуска программы

exec_lone_percent = знак процента пишется %%

exec_one_code = строка называет свои файлы один раз, используя один из %f, %u, %F или %U

exec_open_quote = котировка открывается и никогда не закрывается

exec_program_first = строка начинается с программы, которую нужно запустить

exec_shell_character = `{ $character }` что-то значит для оболочки, и ни одна оболочка не читает эту строку: заключите ее в цитирование или запустите строку как sh -c "…" sh %F

exec_unknown_code = `{ $code }` здесь не является кодом поля: %f, %u, %F и %U называют файлы, а %% — это знак процента

exif_aperture = Диафрагма

exif_aperture_value = f/{ $f }

exif_artist = Художник

exif_camera = Камера

exif_copyright = Авторское право

exif_exposure = Контакт

exif_exposure_fraction = 1/{ $denominator } s

exif_exposure_seconds = { $seconds } s

exif_flash = Вспышка

exif_focal_length = Фокусное расстояние

exif_focal_length_value = { $mm } мм

exif_iso = ИСО

exif_latitude_longitude = { $latitude }, { $longitude }

exif_lens = Объектив

exif_orientation = Ориентация

exif_position = Позиция

exif_software = Программное обеспечение

exif_taken = Взятый

file_manager_not_yet = Ответ другим программам на { $system } пока недоступен

file_no_folder = { $path } не имеет папки

git_bare = В пустом репозитории нет извлеченных файлов

git_history_failed = Невозможно прочитать историю: { $said }

git_install_history = Установите { $program }, чтобы показать историю коммитов

git_install_status = Установите { $program }, чтобы показать состояние файлов в Git

git_not_commit = Не коммит: { $id }

git_patch_not_written = Патч не был написан

git_status_failed = Невозможно прочитать состояние Git файлов: { $said }

grammars_config_invalid = его конфигурация недействительна в формате JSON ({ $error }), поэтому ни один из каталогов парсера, которые он называет, не читается

grammars_config_unreadable = его конфигурация не может быть прочитана, поэтому ни один из каталогов парсера, которые он называет, не читается

grammars_emacs_no_colors = Emacs не хранит цвета в своих грамматиках: поместите репозиторий грамматик в папку грамматик Skwir (его не обязательно создавать)

grammars_library_outside = его библиотека { $library } лежит вне его папки

grammars_library_refused = {
    $source ->
    [skwir] библиотека в папке Skwir
    [tree-sitter] библиотека CLI Tree-Sitter
    [zed] библиотека Зеда
    [helix] Библиотека Хеликса
    [neovim] Библиотека Неовима
    [emacs] библиотека Emacs
   *[system] системная библиотека
    } нельзя использовать ({ $why })

grammars_no_highlights = для этого языка не найден запрос выделения основных моментов: поместите репозиторий грамматики в папку грамматик Skwir (его не обязательно создавать)

grammars_no_highlights_repository = нет запроса Highlights ни в своем репозитории, ни в системе

grammars_no_library = нет библиотеки: создайте грамматику (`tree-sitter build`)

grammars_parser_dir_missing = его конфигурация называет этот каталог парсера, который не существует

grammars_queries_not_lent = с ним не установлены никакие запросы, и {
    $editor ->
    [zed] Зеда
    [helix] Хеликс
    [emacs] Emacs's
   *[neovim] Неовим
    } не передаются в чужую библиотеку: поместите репозиторий грамматики в папку grammars Skwir (его не обязательно собирать)

grammars_repository_queries_refused = запросы его репозитория не подходят {
    $source ->
    [skwir] библиотека в папке Skwir
    [tree-sitter] библиотека CLI Tree-Sitter
    [zed] библиотека Зеда
    [helix] Библиотека Хеликса
    [neovim] Библиотека Неовима
    [emacs] библиотека Emacs
   *[system] системная библиотека
    } ({ $why }): проверьте репозиторий той версии, из которой была создана его библиотека

grammars_source_label = {
    $source ->
    [skwir] Skwir
    [tree-sitter] интерфейс командной строки для сидения на дереве
    [zed] Зед
    [helix] спираль
    [neovim] Неовим
    [emacs] Эмакс
   *[system] система
    }

grammars_source_short = {
    $source ->
    [skwir] Папка Skwir
    [tree-sitter] CLI для сидения на дереве
    [zed] Зед
    [helix] спираль
    [neovim] Неовим
    [emacs] Эмакс
   *[system] Система
    }

grammars_system_queries_refused = системные запросы не подходят {
    $source ->
    [skwir] библиотека в папке Skwir
    [tree-sitter] библиотека CLI Tree-Sitter
    [zed] библиотека Зеда
    [helix] Библиотека Хеликса
    [neovim] Библиотека Неовима
    [emacs] библиотека Emacs
   *[system] системная библиотека
    } ({ $why }): поместите репозиторий грамматики в той версии, из которой была собрана ее библиотека, в папку грамматик Skwir

grammars_too_deep_cli = одна папка слишком глубока: читается только папки непосредственно в { $folder }; добавьте { $inner } в его каталоги парсера или свяжите репозиторий с папкой грамматик Skwir

grammars_too_deep_skwir = одна папка слишком глубока: Skwir читает только папки непосредственно в ней ({ $folder }); переместить или связать репозиторий туда

highlight_bat_first = бита первой

highlight_block_too_long = блок длиннее { $size }

highlight_default = По умолчанию

highlight_not_found = { $theme } (не найден)

highlight_tree_sitter_first = Сначала сидит на дереве

http_bad_redirect = сервер отправил запрос в другое место, где за ним не последовало

http_broke_off = соединение с сервером прервалось

http_cancelled = загрузка была остановлена

http_no_route = сеть не доходит до сервера

http_not_address = не адрес

http_not_secure = невозможно установить безопасное соединение с сервером

http_proxy_unspoken = доступ к набору прокси осуществляется через TLS, который Skwir не поддерживает

http_refused = сервер отказал в соединении

http_stalled = сервер перестал отправлять

http_status = сервер ответил { $status }

http_stopped = запросы прекратились

http_timed_out = сервер не ответил вовремя

http_too_large = ответ сервера больше, чем ожидалось

http_unreachable = сервер не может быть достигнут

inspection_blocks_notice = {
    $count ->
    [1] Показан только первый блок · Источник показывает остальные
   *[other] Показаны только первые блоки { $count } · Источник показывает остальные
    }

inspection_count = { $count }

inspection_drawing_inflated = Рисунок слишком большой, чтобы его можно было прочитать

inspection_drawing_too_large = Рисунок превышает предел предварительного просмотра { $size }

inspection_embedded_image_limit = Встроенное изображение превышает лимит предварительного просмотра { $size }

inspection_hex_offset = Компенсировать

inspection_image_too_large = Встроенное изображение превышает { $size }

inspection_lines = {
    $count ->
    [one] Линия { $count }
    [few] { $count } строки
    [many] { $count } строк
   *[other] Строки { $count }
    }

inspection_not_regular = для предварительного просмотра нужен обычный файл

inspection_read_as = Читать как { $encoding }

inspection_show_on_map = Показать на карте

inspection_svg_no_size = Изображение SVG не имеет размера

inspection_text_too_large = Текст превышает лимит предварительного просмотра { $size }

inspection_xml_doctype = его тип документа не читается

inspection_xml_entities = ее предприятия выходят за рамки { $size }

inspection_xml_too_deep = он вкладывает свои элементы глубже, чем {
    $count ->
    [one] Уровень { $count }
    [few] { $count } уровня
    [many] { $count } уровней
   *[other] Уровни { $count }
    }

line_channel_closed = работник закрыл свои запросы

line_channel_not_reading = работник не читает свои запросы

line_channel_start = начать { $program }

math_failed = Формулы не могут быть набраны: { $said }

math_install = Установите { $program } для набора формул

math_install_nix = Включите { $flag } в пакете Skwir Nix для набора формул

media_control_refused = Игрок не смог этого сделать: { $why }

media_controls_busy = элементы управления видео заняты или сеанс закрыт

media_frame_slot = создать слот видеокадра

media_missing_plugin = Для воспроизведения необходим плагин GStreamer, который не установлен: { $what }. Плохие и уродливые наборы плагинов GStreamer поддерживают большинство форматов.

media_missing_plugin_carried = Skwir не может это воспроизвести: в поставляемом с ним GStreamer отсутствует { $what }.

media_missing_plugin_elsewhere = Для воспроизведения необходим плагин GStreamer, который не установлен: { $what }. Ни один из установленных здесь наборов плагинов GStreamer не имеет его.

media_missing_plugin_full = Для воспроизведения необходим плагин GStreamer, который не установлен: { $what }. Плохие и уродливые наборы плагинов GStreamer поддерживают большинство форматов; { $package } устанавливает их.

media_missing_plugin_nix = Для воспроизведения необходим плагин GStreamer, который не установлен: { $what }. Плохие и уродливые наборы плагинов GStreamer поддерживают большинство форматов; они есть в полном варианте пакета Skwir Nix, или назовите их в gstPlugins.

media_worker_exited = видеоработник вышел

media_worker_stopped = видеоработник остановился во время запуска

media_worker_timed_out = время ожидания видеоработника истекло

mime_kind_archives = Архивы

mime_kind_audio = Музыка и аудио

mime_kind_documents = Документы

mime_kind_folders = Папки

mime_kind_fonts = Шрифты

mime_kind_images = Изображения

mime_kind_presentations = Презентации

mime_kind_programs = Программы

mime_kind_spreadsheets = Таблицы

mime_kind_text = Текст и код

mime_kind_videos = Видео

mime_unnamed = Файл

mime_unnamed_extension = Файл { $extension }

model_failed = Модель невозможно нарисовать: { $said }

model_install = Установите { $program } для рисования 3D-моделей

mp4_position = Позиция

open_launch_failed = запустить { $program }: { $error }

open_no_command = нет команды для запуска

open_no_terminal = эмулятор терминала не найден (установите $TERMINAL)

open_not_geo = не местоположение на карте

open_not_web_or_mail = отсюда открываются только веб-ссылки и почтовые ссылки

open_opener_failed = { $opener }: { $ending }

open_path_failed = открыть { $path }: { $error }

open_terminal_never_ran = терминал не выполнил команду

open_with_package_failed = открыть с помощью { $app }: { $error }

open_with_package_not_an_application = { $app } не является приложением

open_with_package_not_yet = Открытие файлов с помощью пакета приложений пока недоступно на { $system }

packs_cancelled = загрузка модели была остановлена

packs_fetch_removing = модель удаляется: получите ее после завершения удаления

packs_fetch_under_way = модель уже загружается

packs_file_altered = { $file } — это не файл, в котором названа модель

packs_line_carried = { $task } · { $size } · находится в посылке Skwir

packs_line_own = { $task } · { $size } · в папке данных

packs_line_system = { $task } · { $size } · установлен у каждого пользователя этого компьютера

packs_manifest_broken = описание модели не соответствует действительности

packs_not_own = эта модель была установлена ​​системой или пакетом, а не вами

packs_original_not_static = матрица оригинальной модели не из тех, которые Skwir может уменьшить

packs_remove_fetching = модель извлекается: удалите ее после завершения выборки

packs_task_text_embedding = Читает, что означают тексты

packs_task_unknown = Для задачи этот Skwir не знает

places_bitlocker_asks = Windows сама запрашивает пароль диска BitLocker: откройте диск

places_bookmarks_read_only = файл закладок доступен только для чтения; измените его там, где он управляется

places_device_gone = { $device } больше нет

places_diskutil_no_mount_point = diskutil не сказал, куда он смонтировал том

places_diskutil_unrun = diskutil не удалось запустить: { $error }

places_drive = { $label } ({ $letter })

places_kept_by_finder = Finder сохраняет { $name } на боковой панели: измените его в Finder

places_kept_by_quick_access = Проводник называет и упорядочивает папки быстрого доступа: измените там { $name }

places_local_disk = Локальный диск ({ $letter })

places_mount_not_yet = Монтирование тома пока недоступно на { $system }

places_no_config_dir = нет каталога конфигурации

places_not_pinned = Быстрый доступ не закрепил { $name }

places_not_unpinned = Быстрый доступ не открепил { $name }

places_passphrase_refused = Парольная фраза не принята

places_password_unasked = необходим пароль, и ни одна программа, запрашивающая его, не запущена (агент аутентификации polkit)

places_pin_unanswered = Быстрый доступ еще не ответил: { $name } добавляется в закладки, как только он его закрепляет

places_root = Корень
    .accusative = Корень
    .dative = Корню
    .gender = masculine
    .genitive = Корня
    .instrumental = Корнем
    .locative = Корне
    .nominative = Корень

places_system_asks_not = Эта система не запрашивает парольную фразу тома

places_udisks_silent = удикс не ответил вовремя

places_udisks_unreached = удиски не могут быть доступны: { $error }

places_unmount_not_yet = Размонтирование тома пока недоступно на { $system }

places_unpin_unanswered = Быстрый доступ пока не ответил: { $name } оставляет закладки, как только открепляет их

portals_changed_since = файл был изменен с тех пор, как его написал Skwir, и сохраняется в том виде, в каком он есть

portals_linked = это ссылка на { $target }, которую хранит другая программа: выбираем там

portals_no_config_folder = Нет папки конфигурации, в которой можно было бы записать выбор

portals_not_utf8 = это не написано в UTF-8

preview_changed = файл изменен во время предварительного просмотра

preview_changed_converting = файл изменен во время конвертации

preview_changed_opening = файл изменен при открытии документа

preview_install_audio = Установите плагины воспроизведения { $program } и GStreamer, чтобы воспроизвести это

preview_install_audio_nix = Включите { $flag } в пакете Skwir Nix, чтобы поиграть в это

preview_install_audio_package = Установите { $package }, чтобы играть в это

preview_install_engine = Установите { $program } и его библиотеку для чтения документов с помощью { $engine }

preview_install_engine_nix = Включите { $flag } в пакете Skwir Nix, чтобы читать документы с помощью { $engine }

preview_install_engine_package = Установите { $package } для чтения документов с помощью { $engine }

preview_install_video = Установите плагины воспроизведения { $program } и GStreamer, чтобы воспроизвести это, или выберите «Стоп-кадры» в качестве видеодвижка

preview_install_video_nix = Включите { $flag } в пакете Skwir Nix, чтобы воспроизвести это, или выберите «Неподвижные кадры» в качестве видеодвижка

preview_install_video_package = Установите { $package }, чтобы воспроизвести это, или выберите «Стоп-кадры» в качестве видеодвижка

preview_no_pages = PDF не имеет читаемых страниц

preview_office_no_pdf = LibreOffice не создал PDF-файл (возможно, файл зашифрован или не поддерживается)

preview_office_not_pdf = преобразование не привело к созданию PDF-файла

preview_output_too_large = выходные данные предварительного просмотра слишком велики

preview_pdfium_library_missing = Библиотека PDFium не находится по адресу { $path }, как указано в настройках (Настройки > Чтение > Документы > Библиотека PDFium)

preview_too_wide = размеры предварительного просмотра превышают лимит

preview_unknown_backend = неизвестный PDF-сервер; выберите auto, pdfium, poppler или mupdf

print_accept = Распечатать

print_dialog_ended = диалог печати завершился ({ $code })

print_dialog_pages = страницы диалогового окна печати { $ranges }: { $refused }

print_dialog_stopped = диалог печати остановлен

print_job_empty_pdf = помощник по печати написал пустой PDF-файл

print_job_failed = Не удалось создать PDF-файл ({ $status }): { $said }

print_job_install = Установите { $program } для печати

print_job_lines_cut = {
    $count ->
    [1] Печатается только первая строка
   *[other] Печатаются только первые строки { $count }.
    }

print_job_no_pdf = помощник по печати не написал PDF

print_job_silent = помощник по печати ничего не сказал

print_job_unwritten = { $path } не удалось записать

print_needs_pdfium = для печати нужен PDFium, которого там нет

print_no_dialog = на этом рабочем столе нет диалогового окна печати (портал печати: { $error })

print_no_token = диалог печати не ответил ни на один токен

print_not_taken = печать с десктопа не взяла ({ $code })

print_not_yet = Печать на { $system } пока недоступна

print_portal_silent = печатный портал перестал отвечать

print_portal_stopped = печатный портал остановился

print_portal_unheard = печатный портал нельзя прослушивать

print_refused = принтер отказался от него: { $error }

print_settings_short = настройки принтера неполные

process_crashed = он разбился ({ $signal })

process_ended_by_signal = он был остановлен сигналом { $signal }

process_ended_saying = { $ending }: { $errors }

process_ended_status = это закончилось статусом { $status }

process_failed = Ошибка { $program } ({ $status }): { $said }

process_interpreter_cannot_start = его первая строка называет { $interpreter } для его запуска, который не может запуститься: { $why }

process_interpreter_missing = его первая строка называет { $interpreter } для его запуска, которого там нет

process_interpreter_windows_lines = его строки заканчиваются, как в Windows, поэтому система ищет { $interpreter } с возвратом каретки после него

process_loader_missing = он был создан для системы с { $loader }, которой нет в этой

process_not_installed = { $program } не установлен

process_older_build = { $error }. { $program } взят из более старой сборки Skwir, возможно, поэтому: пересоберите или переустановите его

process_other_build = { $error }. { $program } — из другой сборки Skwir ({ $theirs }; Skwir — { $ours }), возможно, поэтому: пересоберите или переустановите его

process_stalled_minutes = { $program } остановился: он ничего не сказал о своем прогрессе в течение {
    $count ->
    [one] { $count } минута
    [few] { $count } минуты
    [many] { $count } минут
   *[other] { $count } минут
    }

process_stalled_seconds = { $program } остановился: он ничего не сказал о своем прогрессе в течение {
    $count ->
    [one] { $count } секунда
    [few] { $count } секунды
    [many] { $count } секунд
   *[other] { $count } секунд
    }

process_start = начать { $program }

process_timed_out = Время ожидания { $program } истекло

process_too_much_input = { $program }: ввод слишком большой

process_too_much_output = { $program }: чрезмерная мощность

process_updated_build = { $error }. Skwir был обновлен до { $version }, пока он был открыт: перезапустите его, чтобы завершить обновление

recent_list_unread = Не удалось прочитать список последних файлов на рабочем столе: { $error }

recent_list_unreadable = Список последних файлов на рабочем столе не тот, который Skwir может прочитать

recent_read_only = Список недавно использованных файлов доступен только для чтения; измените его там, где он управляется

recent_spotlight_refused = Spotlight отказался перечислить последние файлы

recent_spotlight_slow = Spotlight не ответил вовремя: не удалось отобразить последние файлы

recent_windows_no_folder = Windows не указала, где находится папка «Недавние»

recent_windows_unread = Не удалось прочитать недавнюю папку Windows: { $error }

rich_preview_page_no_size = страница не имеет размера

rich_preview_stylesheet_limit = Таблица стилей превышает ограничение предварительного просмотра { $size }

sandbox_converter_not_yet = Запуск конвертера, изолированного от ваших файлов, пока недоступен на { $system }

sandbox_needs_bubblewrap = Для этого требуется пузырьковая пленка, чтобы работать изолированно от ваших файлов

sandbox_needs_sandbox = Для этого требуется системная песочница, чтобы работать изолированно от ваших файлов

sandbox_plugin_not_yet = Запуск программы плагина изолированно от ваших файлов пока недоступен на { $system }

secrets_no_keyring = Ни один брелок не ответил: { $error }

secrets_not_text = Секрет брелока - это не текст

secrets_unsupported = В этой системе пока не поддерживается связка ключей

service_entry_control_character = { $part } содержит символ, который не читает менеджер служб

service_entry_ended = оно закончилось ({ $status })

service_entry_journal = { $error } (journalctl --user -u { $unit } говорит, почему)

service_entry_no_config = нет папки конфигурации

service_entry_no_home = нет домашней папки

service_entry_no_schtasks = Схтаски планировщика задач отсутствуют

service_entry_no_systemd = systemd здесь нет (нет systemctl)

service_entry_no_user = Windows не сообщает, кто пользователь (ИМЯ ПОЛЬЗОВАТЕЛЯ)

service_entry_not_text = { $part } — это не текст, который читает менеджер служб

service_entry_not_yet = Запуск программы через системный сервис-менеджер пока недоступен на { $system }

service_entry_read_only = { $file } доступен только для чтения; измените его там, где он управляется

shares_login_refused = сервер отказал во входе

shares_netfs_not_yet = Монтирование общего ресурса через NetFS пока недоступно на { $system }

shares_no_address = { $address } — это не адрес, который читает система

shares_no_mount_point = NetFS сказала, что нет точки монтирования

shares_windows_not_yet = Общий ресурс Windows пока недоступен на { $system }

shell_environment_failed = { $shell } закончился на { $status }

shrink_copy_unread = копию помощника сжатия невозможно прочитать

shrink_empty_copy = помощник по термоусадке написал пустую копию

shrink_failed = Уменьшить копию невозможно ({ $status }): { $said }

shrink_gone = { $path } там нет

shrink_install = Установите { $program }, чтобы делать копии меньшего размера

shrink_no_copy = помощник по термоусадке не написал копию

shrink_no_smaller = помощник сжатия написал копию размером не меньше файла

shrink_silent = помощник психолога ничего не сказал

shrink_unread = { $path } не удалось прочитать

shrink_unwritten = { $path } не удалось записать

tree_sitter_ended = помощник садовника закончился

tree_sitter_ended_why = помощник няни на дереве закончил: { $why }

tree_sitter_exited = помощник няни на дереве неожиданно вышел

tree_sitter_install = Установите { $program } для цветового кода с грамматикой сидения на дереве

tree_sitter_no_answer = помощник няньки на дереве не ответил {
    $count ->
    [one] { $count } секунда
    [few] { $count } секунды
    [many] { $count } секунд
   *[other] { $count } секунд
    }

tree_sitter_not_started = помощник няни на дереве не начал {
    $count ->
    [one] { $count } секунда
    [few] { $count } секунды
    [many] { $count } секунд
   *[other] { $count } секунд
    }

tree_sitter_timed_out = время ожидания помощника няни на дереве истекло

tree_sitter_too_large = текст превышает { $size }

tree_sitter_too_many = найденных грамматик больше, чем сразу рассказывают помощнику сидящего на дереве

windows_no_user = Windows не говорит, кто пользователь

windows_unlock_silent = Диалоговое окно разблокировки Windows не ответило

windows_unlock_unopened = Не удалось открыть диалоговое окно разблокировки Windows: { $error }
