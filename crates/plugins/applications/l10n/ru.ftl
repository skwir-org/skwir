# Russian catalog of skwir-plugin-applications, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
applications_another_at_work = Ничего не изменено: другая программа уже больше минуты устанавливает или удаляет пакеты. Повторите попытку, когда она закончит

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
applications_cannot_install = { $manager } не может установить { $name }: { $why }

# draft
applications_cannot_uninstall = { $manager } не может удалить { $name }: { $why }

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
applications_flatpak_has = { $name } уже установлено: его обновляет flatpak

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
applications_format_deb = Пакет Debian

# draft
applications_format_pacman = Пакет Arch Linux

# draft
applications_format_rpm = Пакет RPM

# draft
applications_gone = { $name } больше нет на месте

# draft
applications_in_settings = { $name } удаляется в Параметрах Windows, в разделе «Приложения»

# draft
applications_install = Установить приложение

# draft
applications_install_description = Установить приложения из выделенных файлов (план), в Linux: AppImage, архив или Flatpak — только для вас, пакет системы — для всех, с паролем администратора. При проверке файлов ничего не запускается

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
applications_needed = { $name } нельзя удалить. { $count ->
        [one] Этот пакет нужен другому: { $packages }
        [few] Этот пакет нужен другим: { $packages }
        [many] Этот пакет нужен другим: { $packages }
       *[other] Этот пакет нужен другим: { $packages }
    }

# draft
applications_no_agent = Ничего не изменено: не запущена ни одна программа, которая спрашивает пароль администратора. Большинство рабочих столов запускают её вместе с сеансом; в Hyprland, Sway и подобных установите агент polkit (hyprpolkitagent, lxqt-policykit…) и настройте его запуск вместе с сеансом

# draft
applications_no_application = { $name } — не приложение, которое Skwir может установить

# draft
applications_no_helper = { $name } — пакет системы: чтобы установить его отсюда, сам Skwir тоже должен быть установлен пакетом вашего дистрибутива вместе с помощником для пакетов

# draft
applications_no_memory = Не хватает памяти, чтобы установить { $name }: файл на зашифрованном диске, поэтому его копия не записывается на другой диск

# draft
applications_no_room = На системном диске нет места, чтобы установить { $name }

# draft
applications_not_a_package = { $name } — не имя пакета

# draft
applications_not_a_program = { $file } в { $name } — не программа

# draft
applications_not_allowed = Ничего не изменено: пароль администратора не введён или неверный, или этому пользователю так делать нельзя

# draft
applications_not_beside = { $name } нельзя установить, пока установлены: { $packages }. Ради него { $manager } пришлось бы их удалить. Сначала удалите то, что вам больше не нужно.

# draft
applications_not_from_here = { $name } пока нельзя удалить отсюда: приложение пришло с системой, либо его установили вручную

# draft
applications_not_yet = установка { $name } отсюда пока недоступна в { $system }: откройте сам файл

# draft
applications_note_adds = Среди ваших приложений оно будет называться: { $names }.

# draft
applications_note_arch = { $name } собрано для процессоров { $arch }, а в этом компьютере { $here }: скорее всего, оно не запустится.

# draft
applications_note_brings = { $manager } также загрузит и установит или обновит: { $packages }. Отмена их не уберёт.

# draft
applications_note_brings_unknown = { $manager } может также загрузить и установить или обновить то, что ему нужно. Что именно и возможна ли установка, он не сообщил: если нет, ничего не изменится. Отмена не уберёт того, что пришло вместе с ним.

# draft
applications_note_brought = Вместе с пакетом { $package } будут удалены и другие его приложения: { $names }.

# draft
applications_note_brought_unknown = Вместе с пакетом { $package } удаляется всё, что он принёс, и другие приложения, если они в нём есть.

# draft
applications_note_download = В файле указано только, где находится приложение: flatpak загрузит его с { $host }.

# draft
applications_note_download_rest = Остальное, что ему нужно, и его обновления flatpak загрузит с { $host }.

# draft
applications_note_files = { $format }, { $size } после установки. Приложение будет только у вас, пароль не нужен. Отмена удалит его.

# draft
applications_note_flatpak = Оно будет только у вас, пароль не нужен. Skwir не знает, какие файлы и ссылки оно открывает и что на вашем компьютере ему доступно: это выбрал его автор.

# draft
applications_note_flatpak_undo = Отмена удалит приложение. То, что flatpak установит для его работы, останется.

# draft
applications_note_flatpak_unsigned = В файле нет ключа для проверки загружаемого: продолжайте, только если доверяете этим сайтам.

# draft
applications_note_flatpak_update = Оно уже установлено: на его место встанет то, что в файле, и отмена не вернёт прежнее.

# draft
applications_note_from = Оно берётся из { $file }.

# draft
applications_note_from_archive = Оно берётся из { $file } и запускает оттуда { $program }.

# draft
applications_note_given = Этот план составил скрипт или агент. Запущенное приложение работает с вашими правами: продолжайте, только если знаете, что это.

# draft
applications_note_leaves = Файл находится на зашифрованном диске: после установки приложение окажется вне его и больше не будет им защищено.

# draft
applications_note_opens = Оно заявляет, что открывает: { $kinds }. Файлы и ссылки этих видов будут открываться в нём там, где вы не выбрали другое приложение.

# draft
applications_note_package = Система запросит пароль администратора. Скрипты пакета выполняются с правами администратора.

# draft
applications_note_package_again = Эта версия уже установлена: она будет установлена заново из этого файла. Отмена не вернёт файлы, которые есть сейчас.

# draft
applications_note_package_older = Он старее, чем { $before }: эта версия установлена, и он встанет на её место. Отмена её не вернёт.

# draft
applications_note_package_remove = Система запросит пароль администратора. Отмена его не вернёт.

# draft
applications_note_package_update = Он встанет на место { $before }, и отмена не вернёт прежний.

# draft
applications_note_removes = Ради него { $manager } удалит: { $packages }. Отмена этого не вернёт.

# draft
applications_note_signed = Этот пакет подписан автором, которому этот компьютер доверяет.

# draft
applications_note_stranger = Этот пакет подписан кем-то, кого этот компьютер не знает: здесь ничто не скажет, кто его сделал. Продолжайте, только если доверяете месту, откуда он взят.

# draft
applications_note_takes_over = Это займёт место приложения { $old }, у которого другое название: продолжайте, только если { $new } — новое название { $old }.

# draft
applications_note_uninstall = То, что оно хранит в вашей домашней папке, — его настройки и ваши документы — останется.

# draft
applications_note_unread = Он также добавляет приложения, которые не удалось прочитать: неизвестно, как они называются и что открывают.

# draft
applications_note_unsigned = Этот пакет не подписан: здесь ничто не скажет, кто его сделал и не меняли ли его потом. Продолжайте, только если доверяете месту, откуда он взят.

# draft
applications_note_update = { $format }, { $size } после установки. Приложение будет только у вас, пароль не нужен. Прежняя версия отправится в корзину.

# draft
applications_open = Открыть приложение

# draft
applications_open_description = Запустить приложения, выделенные в месте «Приложения», или указанное

# draft
applications_other_manager = { $name } нельзя установить отсюда ({ $format }): пакеты этой системы другого вида или её менеджер пакетов пока не поддерживается в Skwir

# draft
applications_other_system = { $name } — для { $system }: в { $here } его установить нельзя

# draft
applications_others = { $count ->
        [one] ещё { $count }
        [few] ещё { $count }
        [many] ещё { $count }
       *[other] ещё { $count }
    }

# draft
applications_package_install_from = установить { $application } из { $file } для всех с помощью { $manager }

# draft
applications_package_installed = приложение { $application } установлено

# draft
applications_package_not_there = { $name }: уже удалено

# draft
applications_package_there = { $application }: уже установлено

# draft
applications_package_unclear = { $name } не сообщает ясно, что устанавливает: возможно, файл повреждён или сделан, чтобы ввести в заблуждение

# draft
applications_package_uninstall = удалить { $name } (пакет { $package }) для всех с помощью { $manager }

# draft
applications_package_uninstalled = удалено: { $name }

# draft
applications_plugin_description = Показывает приложения на этом компьютере: откройте или удалите любое, а в Linux перетащите туда AppImage, архив, Flatpak или пакет, чтобы установить, увидев сначала, что произойдёт

# draft
applications_plugin_off = Для установки приложений нужен включённый плагин «Приложения»

# draft
applications_plugin_title = Приложения

# draft
applications_read_only = { $name } нельзя установить отсюда ({ $format }): файлы этой системы меняются только её обновлениями. Можно установить AppImage или Flatpak этого приложения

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
applications_requirement_packages = Установка и удаление пакетов системы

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
applications_uninstall_description = Удалить приложения, выделенные в месте «Приложения», или указанное (план): установленное только для вас отправится в корзину или будет удалено через Flatpak; пакет системы удалит для всех его менеджер, с паролем администратора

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
applications_would_remove = Ничего не установлено: { $manager } удалил бы также { $packages }, о чём не было сказано при просмотре плана
