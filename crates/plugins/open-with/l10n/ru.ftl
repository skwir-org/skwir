open_with_already_opens = { $app } уже открывается {
    $kind ->
    [folder] папки
    [unnamed] файлы этого типа
   *[file] { $description } файлы
    }

open_with_always_use = Всегда используйте для {
    $kind ->
    [folder] папки
    [unnamed] файлы этого типа
   *[file] { $description } файлы
    }

open_with_cancelled = открытие отменено

open_with_change = Изменять…

open_with_choices = Список заявок на выбор

open_with_choices_description = Перечислите приложения, которые открывают выбранные записи (или папку панели с `here`), рекомендуемые в первую очередь, каждое с вызовом `open_with`, который их открывает; с `defaults`, каждый с `open_with.set_default`, что делает его значением по умолчанию для своего типа

open_with_chooser = Открыть с помощью

open_with_chooser_title = {
    $count ->
    [1] Откройте { $name } с помощью
   *[other] Откройте элементы { $count } с помощью
    }

open_with_default = По умолчанию

open_with_default_generic = По умолчанию · { $generic }

open_with_does_not_exist = { $path } не существует

open_with_edit_associations = Переписать строки приложения типа по умолчанию

open_with_edit_associations_description = Установите строки, которые тип MIME имеет в одном mimeapps.list (по умолчанию, добавлены и удалены ассоциации); что отменить и повторить при запуске по умолчанию

open_with_file_manager = Файловый менеджер по умолчанию

open_with_file_manager_another = Другая программа

open_with_file_manager_description = Какое приложение открывает папки для каждой программы: тот же выбор, что и при использовании «Открывать с помощью всегда» для папки, а также собственные настройки рабочего стола.

open_with_file_manager_description_more = Если выбран Skwir, команда «Показать в папке» другой программы открывает папку в Skwir с выбранными файлами, даже если Skwir не запущен.

open_with_file_manager_held = { $program } по-прежнему показывает файлы, которые другие программы показывают в своей папке, пока она не закончится

open_with_file_manager_list = Файловый менеджер по умолчанию

open_with_file_manager_list_description = Приложение, которое открывает папки для каждой программы, в разделе «Настройки» указано: приложения, которые открывают папки на выбор, каждое с `open_with.set_default`, что делает его значением по умолчанию, и показывает ли Skwir файлы, которые другие программы показывают в своей папке. Ответы по памяти

open_with_file_manager_not_installed = Здесь нельзя выбрать Skwir: его запись на рабочем столе не установлена

open_with_file_manager_offer = При выборе Skwir также показывает файлы, которые другие программы показывают в своей папке

open_with_file_manager_reading = Чтение приложений, открывающих папки…

open_with_file_manager_shows = Skwir также показывает файлы, которые другие программы показывают в своей папке

open_with_file_manager_unchosen = Не выбрано

open_with_file_manager_unchosen_opens = Не выбрано ({ $app })

open_with_is_a_program = { $name } — это программа

open_with_is_a_program_not_runnable = { $name } — это программа, но ее файл не помечен как файл, который можно запускать

open_with_menu = Назовите приложение по умолчанию в меню

open_with_menu_description = Меню «Открыть» для выбора или для названных файлов (предварительный просмотр: `entries`, поскольку они перечислены на панели), именования общего приложения по умолчанию и других приложений для их типов в подменю «Открыть с помощью»; нет элементов, когда их типы или применение еще не известны. Ответы по памяти

open_with_no_application = Нет приложения

open_with_no_applications = Приложений не найдено

open_with_no_location = панель не имеет местоположения

open_with_no_such_pane = нет такой панели

open_with_none_opens = Ни одно приложение не открывается {
    $kind ->
    [folder] папки
    [unnamed] файлы этого типа
   *[file] { $description } файлы
    }

open_with_not_a_file = { $name } не файл: Skwir его не открывает

open_with_not_a_program = { $name } — это не программа, которую вы можете запускать

open_with_not_changed = Приложение по умолчанию не изменилось: { $error }

open_with_not_installed = ни одно приложение { $id } не установлено

open_with_not_your_list = { $path } не входит в список приложений по умолчанию

open_with_nothing_to_open = нечего открывать

open_with_now = Сейчас

open_with_now_opens = { $app } теперь открывается {
    $kind ->
    [folder] папки
    [unnamed] файлы этого типа
   *[file] { $description } файлы
    }

open_with_one_package = выберите один пакет, чтобы показать, что в нем есть

open_with_one_program = Выберите одну программу для запуска

open_with_one_type_at_a_time = Приложение по умолчанию выбирается для одного типа файлов одновременно

open_with_open = Открыть

open_with_open_description = войти в выбранный каталог или откройте выбранные файлы с помощью приложения по умолчанию того типа, который выбран в списках рабочего стола (тот, который назван в контекстном меню)

open_with_open_files_with = Открыть {
    $kind ->
    [folder] папки
    [unnamed] файлы этого типа
   *[file] { $description } файлы
    } с

open_with_open_in_button = Открыть в { $app }

open_with_open_terminal = Открыть терминал здесь

open_with_open_terminal_description = Откройте терминал в выбранной папке, иначе показанную папку, иначе (при поиске) папку, содержащую выбор

open_with_open_terminal_menu = Откройте терминал здесь

open_with_open_with = Открыть с помощью приложения по идентификатору рабочего стола

open_with_open_with_app = Открыть с помощью { $app }

open_with_open_with_description = Откройте выбранные записи (или папку панели с `here`) с помощью приложения, идентификатор файла рабочего стола которого — `app`

open_with_opens_with = Открывается с помощью

open_with_other_application = Другое приложение…

open_with_other_applications = Другие приложения

open_with_plugin_description = Открывайте файлы с помощью приложения по умолчанию или с помощью выбранного вами приложения и откройте здесь терминал

open_with_plugin_title = Открыть с помощью

open_with_programs = Открытие программы

open_with_programs_ask = Спрашивайте каждый раз

open_with_programs_description = Что двойной щелчок или Enter делает с программой, которую вы можете запустить: скомпилированную программу, скрипт, AppImage.

open_with_programs_description_more = Учитывается только файл, открытый отдельно, который является программой по своему названию и содержимому: фотография, помеченная как исполняемый файл, или программа, названная как документ, никогда не запускаются. Открывая, в приложении показывает скрипт, который открывает свой тип файла, а программа, которая ничего не открывает, предлагает его запустить.

open_with_programs_open = Откройте его

open_with_programs_run = Запусти это

open_with_properties = Назовите приложение по умолчанию в свойствах

open_with_properties_description = Свойства' Открывается строкой для одного файла: приложение, с помощью которого открывается его тип, и способ его изменения

open_with_recommended = Рекомендуется

open_with_related = Связанный

open_with_run = Бегать

open_with_run_button = Бегать

open_with_run_description = Запустите одну выбранную программу (файл, который может запустить пользователь, имя которого говорит, что это программа, сценарий, AppImage или ничего об этом не говорит) или тот, который `path` называет (похожий), в своей папке, в фоновом режиме: то, что он пишет, никуда не денется

open_with_run_ended = Ошибка { $name }: { $why }

open_with_run_failed = запустить { $name }: { $error }

open_with_run_in_terminal = Запустить в терминале

open_with_run_in_terminal_button = Запустить в терминале

open_with_run_in_terminal_description = Запустите одну выбранную программу или программу с именем `path`, как это делает «Выполнить», в терминале в ее папке, которая остается открытой в оболочке пользователя после ее завершения

open_with_run_in_terminal_menu = Запустить в терминале

open_with_run_menu = Бегать

open_with_run_program = Запустить { $name }?

open_with_search_applications = Поиск приложений

open_with_section_opening = Открытие файлов

open_with_set_default = Установите приложение по умолчанию для типа

open_with_set_default_description = Сделайте приложение, идентификатор файла рабочего стола которого равен `app`, значением по умолчанию для типа MIME `mime` в пользовательском mimeapps.list; уведомление предлагает отменить. В Windows, которая не позволяет ни одной программе выбирать один из них, для файла с именем `entries` отображается собственное диалоговое окно «Открыть с помощью», где пользователь выбирает

open_with_show_package_contents = Показать содержимое пакета

open_with_show_package_contents_description = Показывать содержимое выбранного пакета (папка macOS отображается как один файл: приложение, документ.rtfd) как папка, а не открывать ее

open_with_windows_names_a_file = В Windows приложение по умолчанию выбирается в диалоговом окне «Открыть с помощью», для файла: имя (записи)

open_with_windows_others_left = {
    $count ->
    [one] Другой файл не открылся: Windows не сообщает, какое приложение было выбрано
    [few] Остальные { $count } файла не открылись: Windows не сообщает, какое приложение было выбрано
    [many] Остальные { $count } файлов не открылись: Windows не говорит, какое приложение было выбрано
   *[other] Другие файлы { $count } не открывались: Windows не говорит, какое приложение было выбрано
    }
