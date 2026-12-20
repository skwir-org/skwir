# Russian catalog of skwir-plugin-open-with, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
open_with_already_opens = { $app } уже открывает { $kind ->
        [folder] папки
        [unnamed] файлы этого типа
       *[file] файлы типа { $description }
    }

# draft
open_with_always_use = Всегда использовать для { $kind ->
        [folder] папок
        [unnamed] файлов этого типа
       *[file] файлов типа { $description }
    }

# draft
open_with_cancelled = открытие отменено

# draft
open_with_change = Изменить…

# draft
open_with_choices = Перечислить приложения для выделенного

# draft
open_with_choices_description = Перечислить приложения, которые открывают выделенные элементы (или, с `here`, папку панели), сначала рекомендуемые, каждое — с вызовом `open_with`, который открывает в нём; с `defaults` каждое — с вызовом `open_with.set_default`, который назначает его приложением по умолчанию для их типа

# draft
open_with_chooser = Открыть с помощью

# draft
open_with_chooser_title = { $count ->
        [1] Открыть { $name } с помощью
        [one] Открыть { $count } элемент с помощью
        [few] Открыть { $count } элемента с помощью
        [many] Открыть { $count } элементов с помощью
       *[other] Открыть { $count } элемента с помощью
    }

# draft
open_with_default = По умолчанию

# draft
open_with_default_generic = По умолчанию · { $generic }

# draft
open_with_does_not_exist = { $path } не существует

# draft
open_with_edit_associations = Переписать строки приложений по умолчанию для типа

# draft
open_with_edit_associations_description = Задать строки типа MIME в одном файле mimeapps.list (приложение по умолчанию, добавленные и удалённые связи); это выполняют отмена и повтор выбора приложения по умолчанию

# draft
open_with_file_manager = Файловый менеджер по умолчанию

# draft
open_with_file_manager_another = Другая программа

# draft
open_with_file_manager_description = Какое приложение открывает папки для всех программ: тот же выбор, что «Всегда использовать» в «Открыть с помощью» для папки и в настройках самой рабочей среды.

# draft
open_with_file_manager_description_more = Если выбран Skwir, команда «Показать в папке» другой программы открывает папку в Skwir с выделенными файлами, даже когда Skwir не запущен.

# draft
open_with_file_manager_held = { $program } по-прежнему показывает файлы, которые другие программы просят показать в папке, пока не завершит работу

# draft
open_with_file_manager_list = Файловый менеджер по умолчанию

# draft
open_with_file_manager_list_description = Приложение, которое открывает папки для всех программ, как его показывают Настройки: приложения на выбор, открывающие папки, каждое — с вызовом `open_with.set_default`, который назначает его приложением по умолчанию, и показывает ли Skwir файлы, которые другие программы просят показать в папке. Отвечает по памяти

# draft
open_with_file_manager_not_installed = Здесь нельзя выбрать Skwir: его ярлык приложения (desktop-файл) не установлен

# draft
open_with_file_manager_offer = Если выбрать Skwir, он будет показывать и файлы, которые другие программы просят показать в папке

# draft
open_with_file_manager_reading = Чтение списка приложений, открывающих папки…

# draft
open_with_file_manager_shows = Skwir также показывает файлы, которые другие программы просят показать в папке

# draft
open_with_file_manager_unchosen = Не выбран

# draft
open_with_file_manager_unchosen_opens = Не выбран ({ $app })

# draft
open_with_is_a_program = { $name } — программа

# draft
open_with_is_a_program_not_runnable = { $name } — программа, но у вас нет прав на запуск её файла

# draft
open_with_menu = Указать в меню приложение по умолчанию

# draft
open_with_menu_description = Пункт меню «Открыть» для выделенного или для указанных файлов (для предпросмотра: `entries`, как их показывает панель) с именем их общего приложения по умолчанию и другие приложения для их типов в подменю «Открыть с помощью»; без пунктов, пока их типы или приложения неизвестны. Отвечает по памяти

# draft
open_with_no_application = Нет приложения

# draft
open_with_no_applications = Приложения не найдены

# draft
open_with_no_location = у панели нет расположения

# draft
open_with_no_such_pane = такой панели нет

# draft
open_with_none_opens = Ни одно приложение не открывает { $kind ->
        [folder] папки
        [unnamed] файлы этого типа
       *[file] файлы типа { $description }
    }

# draft
open_with_not_a_file = { $name } — не файл: Skwir не открывает такое

# draft
open_with_not_a_program = Нельзя запустить { $name }: это не программа или у вас нет прав на её запуск

# draft
open_with_not_changed = Не удалось изменить приложение по умолчанию: { $error }

# draft
open_with_not_installed = приложение { $id } не установлено

# draft
open_with_not_your_list = { $path } — не один из ваших списков приложений по умолчанию

# draft
open_with_nothing_to_open = нечего открывать

# draft
open_with_now = Сейчас

# draft
open_with_now_opens = Теперь { $app } открывает { $kind ->
        [folder] папки
        [unnamed] файлы этого типа
       *[file] файлы типа { $description }
    }

# draft
open_with_one_package = выделите один пакет, чтобы показать его содержимое

# draft
open_with_one_program = Выделите одну программу для запуска

# draft
open_with_one_type_at_a_time = Приложение по умолчанию выбирается только для одного типа файлов за раз

# draft
open_with_open = Открыть

# draft
open_with_open_description = Войти в выделенную папку или открыть выделенные файлы приложением по умолчанию для их типа, как его определяют списки рабочей среды (тем, что указано в контекстном меню)

# draft
open_with_open_files_with = Открывать { $kind ->
        [folder] папки
        [unnamed] файлы этого типа
       *[file] файлы типа { $description }
    } с помощью

# draft
open_with_open_in_button = Открыть в { $app }

# draft
open_with_open_terminal = Открыть терминал здесь

# draft
open_with_open_terminal_description = Открыть терминал в выделенной папке, иначе в показанной, иначе (в поиске) в папке, где находится выделенное

# draft
open_with_open_terminal_menu = Открыть терминал здесь

# draft
open_with_open_with = Открыть приложением по его desktop ID

# draft
open_with_open_with_app = Открыть с помощью { $app }

# draft
open_with_open_with_description = Открыть выделенные элементы (или, с `here`, папку панели) приложением, чей ID desktop-файла указан в `app`

# draft
open_with_opens_with = Приложение

# draft
open_with_other_application = Другое приложение…

# draft
open_with_other_applications = Другие приложения

# draft
open_with_plugin_description = Открывать файлы приложением по умолчанию или выбранным вами и открывать терминал в этой папке

# draft
open_with_plugin_title = Открыть с помощью

# draft
open_with_programs = Открытие программы

# draft
open_with_programs_ask = Спрашивать каждый раз

# draft
open_with_programs_description = Что делает двойной щелчок или Enter с программой, которую вы можете запустить: скомпилированной программой, скриптом, AppImage.

# draft
open_with_programs_description_more = Это касается только файла, открытого отдельно от других, который является программой и по имени, и по содержимому: фотография, отмеченная как исполняемая, или программа с именем документа никогда не запускаются. Если выбрано «Открывать», скрипт показывается в приложении, которое открывает файлы его типа, а программу, которую ничто не открывает, предлагается запустить.

# draft
open_with_programs_open = Открывать

# draft
open_with_programs_run = Запускать

# draft
open_with_properties = Указать в Свойствах приложение по умолчанию

# draft
open_with_properties_description = Строка «Приложение» в Свойствах одного файла: приложение, которое открывает файлы его типа, и возможность его сменить

# draft
open_with_recommended = Рекомендуемые

# draft
open_with_related = Связанные

# draft
open_with_run = Запустить

# draft
open_with_run_button = Запустить

# draft
open_with_run_description = Запустить в фоне одну выделенную программу (файл, который пользователь может запускать и имя которого говорит, что это программа, скрипт или AppImage, либо ничего об этом не говорит) или указанную в `path` (на тех же условиях) в её папке; её вывод никуда не попадает

# draft
open_with_run_ended = Сбой программы { $name }: { $why }

# draft
open_with_run_failed = не удалось запустить { $name }: { $error }

# draft
open_with_run_in_terminal = Запустить в терминале

# draft
open_with_run_in_terminal_button = Запустить в терминале

# draft
open_with_run_in_terminal_description = Запустить одну выделенную программу или указанную в `path`, как это делает «Запустить», но в терминале в её папке; после её завершения терминал остаётся открытым в оболочке пользователя

# draft
open_with_run_in_terminal_menu = Запустить в терминале

# draft
open_with_run_menu = Запустить

# draft
open_with_run_program = Запустить { $name }?

# draft
open_with_search_applications = Поиск приложений

# draft
open_with_section_opening = Открытие файлов

# draft
open_with_set_default = Задать приложение по умолчанию для типа

# draft
open_with_set_default_description = Назначить приложение, чей ID desktop-файла указан в `app`, приложением по умолчанию для типа MIME `mime` в файле mimeapps.list пользователя; уведомление предлагает отмену. В Windows, где ни одна программа не может сделать этот выбор сама, для файла из `entries` показывается системный диалог «Открыть с помощью», где выбирает пользователь

# draft
open_with_show_package_contents = Показать содержимое пакета

# draft
open_with_show_package_contents_description = Показать содержимое выделенного пакета (папки, которую macOS показывает как один файл: приложение, документ .rtfd) как папку, вместо того чтобы открывать его

# draft
open_with_windows_names_a_file = В Windows приложение по умолчанию выбирается в системном диалоге «Открыть с помощью» для конкретного файла: укажите один (entries)

# draft
open_with_windows_others_left = { $count ->
        [1] Другой файл не открыт
        [one] Ещё { $count } файл не открыт
        [few] Ещё { $count } файла не открыты
        [many] Ещё { $count } файлов не открыты
       *[other] Ещё { $count } файла не открыты
    }: Windows не сообщает, какое приложение было выбрано
