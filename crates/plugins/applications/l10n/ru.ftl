# Russian catalog of skwir-plugin-applications, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
applications_archive_device = В { $name } есть { $file } — устройство или канал: приложениям они не нужны

# draft
applications_archive_encrypted = { $name } зашифрован: сначала распакуйте его, затем установите то, что внутри

# draft
applications_archive_no_program = В { $name } нет приложения

# draft
applications_archive_too_large = В { $name } больше { $size }: приложения столько не занимают

# draft
applications_archive_too_many = В { $name } больше файлов, чем бывает в приложении

# draft
applications_archive_unsafe = Распаковывать { $name } небезопасно: { $file } окажется вне своей папки

# draft
applications_empty = Нет приложений

# draft
applications_empty_detail = Перетащите сюда файл приложения, чтобы установить его. Прежде чем что-либо изменится, вы увидите, что произойдёт.

# draft
applications_empty_detail_lists = Здесь перечислены установленные вами приложения

# draft
applications_file_changed = { $name } изменился после проверки: запустите установку ещё раз

# draft
applications_flatpak_gone = { $name }: уже удалено

# draft
applications_flatpak_install = установить { $name } ({ $id }) из { $file } с помощью flatpak

# draft
applications_flatpak_installed = установлено: { $name }

# draft
applications_flatpak_no_id = { $name } — не имя приложения Flatpak

# draft
applications_flatpak_remove = удалить { $name } ({ $id }) с помощью flatpak

# draft
applications_flatpak_removed = удалено: { $name }

# draft
applications_flatpak_there = { $name }: уже установлено

# draft
applications_flatpak_unread = { $name } не сообщает, что устанавливает: возможно, файл повреждён

# draft
applications_format_archive = Архив

# draft
applications_gone = { $name } больше нет на месте

# draft
applications_in_settings = { $name } удаляется в Параметрах Windows, в разделе «Приложения»

# draft
applications_install = Установить приложение

# draft
applications_install_description = Установить только для вас приложения из выделенных файлов (план): AppImage, архив или Flatpak, в Linux. При проверке файлов ничего не запускается

# draft
applications_install_into = установить { $application } в { $into }

# draft
applications_install_plan = установить { $application }

# draft
applications_install_several = установить { $count ->
        [one] { $count } приложение
        [few] { $count } приложения
        [many] { $count } приложений
       *[other] { $count } приложения
    }

# draft
applications_installed_into = приложение { $application } установлено

# draft
applications_installer_silent = { $name } передан установщику рабочей среды, который пока не ответил

# draft
applications_kept_elsewhere = У { $name } есть файлы там, где Skwir ничего не меняет ({ $path }): используйте установщик вашей рабочей среды

# draft
applications_kind = Приложение

# draft
applications_left = { $name } всё ещё на месте ({ $path }) и остаётся в списке установленных

# draft
applications_list = внести { $name } в список установленных

# draft
applications_list_all = Перечислить приложения

# draft
applications_list_all_description = Вернуть приложения, установленные на этом компьютере: идентификатор, имя и файл каждого и можно ли удалить его отсюда

# draft
applications_listed = приложение { $name } внесено в список установленных

# draft
applications_menu = Меню приложения

# draft
applications_menu_description = Пункты контекстного меню для выделенных приложений и «Установить» для файла с приложением. Отвечает по памяти

# draft
applications_menu_file = Показать файл в папке

# draft
applications_menu_install = Установить…

# draft
applications_menu_open = Открыть

# draft
applications_no_application = { $name } — не приложение, которое Skwir может установить

# draft
applications_not_a_program = { $file } в { $name } — не программа

# draft
applications_not_from_here = { $name } пока нельзя удалить отсюда: приложение пришло с системой или одним из её пакетов либо его установили вручную

# draft
applications_not_yet = установка { $name } отсюда пока недоступна в { $system }: откройте сам файл

# draft
applications_note_arch = { $name } собрано для процессоров { $arch }, а в этом компьютере { $here }: скорее всего, оно не запустится.

# draft
applications_note_download = В файле указано только, где находится приложение: flatpak загрузит его с { $host }.

# draft
applications_note_download_rest = Остальное, что ему нужно, и его обновления flatpak загрузит с { $host }.

# draft
applications_note_files = { $format }, { $size } после установки. Приложение будет только у вас, пароль не нужен. Отмена удалит его.

# draft
applications_note_flatpak_update = Оно уже установлено: на его место встанет то, что в файле, и отмена не вернёт прежнее.

# draft
applications_note_given = Этот план составил скрипт или агент. Запущенное приложение работает с вашими правами: продолжайте, только если знаете, что это.

# draft
applications_note_opens = Оно заявляет, что открывает: { $kinds }. Файлы и ссылки этих видов будут открываться в нём там, где вы не выбрали другое приложение.

# draft
applications_note_takes_over = Это займёт место приложения { $old }, у которого другое название: продолжайте, только если { $new } — новое название { $old }.

# draft
applications_note_uninstall = То, что оно хранит в вашей домашней папке, — его настройки и ваши документы — останется.

# draft
applications_note_update = { $format }, { $size } после установки. Приложение будет только у вас, пароль не нужен. Прежняя версия отправится в корзину.

# draft
applications_open = Открыть приложение

# draft
applications_open_description = Запустить приложения, выделенные в месте «Приложения», или указанное

# draft
applications_other_system = { $name } — для { $system }: в { $here } его установить нельзя

# draft
applications_plugin_description = Показывает приложения на этом компьютере: откройте любое, удалите то, что установлено только для вас, а в Linux перетащите туда AppImage, архив или Flatpak, чтобы установить, увидев сначала, что произойдёт

# draft
applications_plugin_off = Для установки приложений нужен включённый плагин «Приложения»

# draft
applications_plugin_title = Приложения

# draft
applications_record_changed = Список установленного тем временем изменился: повторите попытку

# draft
applications_record_held = Другая программа меняет список установленных приложений и никак не закончит: повторите попытку

# draft
applications_record_unread = Не удаётся прочитать список установленных приложений ({ $name })

# draft
applications_release = { $name } { $version }

# draft
applications_release_shown = { $shown } ({ $name }) { $version }

# draft
applications_release_shown_unknown = { $shown } ({ $name })

# draft
applications_release_unknown = { $name }

# draft
applications_requirement = Установка приложений, поставляемых в архиве

# draft
applications_says_other = { $name } — не то, что указано в этом плане: внутри { $application }

# draft
applications_show = Перейти к приложениям

# draft
applications_show_description = Показать на панели приложения, установленные на этом компьютере

# draft
applications_system_package = { $name } — пакет системы, который устанавливается для всех: такой вид пока нельзя установить отсюда

# draft
applications_task_look = Проверка { $name }

# draft
applications_task_look_several = Проверка { $count ->
        [one] { $count } файла
        [few] { $count } файлов
        [many] { $count } файлов
       *[other] { $count } файла
    }

# draft
applications_task_uninstall = Проверка установленного

# draft
applications_title = Приложения
    .gender = masculine
    .genitive = Приложений
    .accusative = Приложения
    .in = в Приложениях

# draft
applications_twice = { $name } указано дважды: устанавливайте по одному файлу за раз

# draft
applications_uninstall = Удалить приложение

# draft
applications_uninstall_description = Удалить приложения, выделенные в месте «Приложения», или указанное (план): установленное только для вас отправится в корзину или будет удалено через Flatpak. Приложения системы и её пакетов останутся

# draft
applications_uninstall_one = удалить { $name }

# draft
applications_uninstall_plan = удалить { $name }

# draft
applications_uninstall_several = удалить { $count ->
        [one] { $count } приложение
        [few] { $count } приложения
        [many] { $count } приложений
       *[other] { $count } приложения
    }

# draft
applications_uninstall_verb = Удалить…

# draft
applications_uninstalled_one = приложение { $name } удалено

# draft
applications_unknown = такое приложение не установлено

# draft
applications_unlist = убрать { $name } из списка установленных

# draft
applications_unlisted = приложение { $name } убрано из списка установленных

# draft
applications_update = заменить { $before } на { $now } в { $into }

# draft
applications_updated = приложение { $before } заменено на { $now }

# draft
applications_work_folder = Папка, куда скопировать файл

# draft
applications_note_from = Оно берётся из { $file }.

# draft
applications_note_from_archive = Оно берётся из { $file } и запускает оттуда { $program }.

# draft
applications_note_flatpak = Оно будет только у вас, пароль не нужен. Skwir не знает, какие файлы и ссылки оно открывает и что на вашем компьютере ему доступно: это выбрал его автор.

# draft
applications_note_flatpak_undo = Отмена удалит приложение. То, что flatpak установит для его работы, останется.

# draft
applications_note_flatpak_unsigned = В файле нет ключа для проверки загружаемого: продолжайте, только если доверяете этим сайтам.

# draft
applications_flatpak_has = { $name } уже установлено: его обновляет flatpak

# draft
applications_note_leaves = Файл находится на зашифрованном диске: после установки приложение окажется вне его и больше не будет им защищено.
