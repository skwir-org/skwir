# Russian catalog of skwir-plugin-custom-actions, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
custom_actions_add = Добавить действие

# draft
custom_actions_add_command = Добавить своё действие для выделенного

# draft
custom_actions_add_command_description = Открыть в настройках форму для нового действия: для чего оно показывается и его типы заполняются по `entries`, иначе по выделенному на панели

# draft
custom_actions_add_menu = Добавить своё действие…

# draft
custom_actions_applies_both = Файлы и папки

# draft
custom_actions_applies_files = Файлы

# draft
custom_actions_applies_folders = Папки

# draft
custom_actions_applies_here = Показанная папка

# draft
custom_actions_copied = вывод действия { $action }

# draft
custom_actions_count_any = Любое число

# draft
custom_actions_count_one = Один

# draft
custom_actions_count_several = Несколько

# draft
custom_actions_describe = Описать, что запускает команда действия

# draft
custom_actions_describe_description = Что запускает командная строка `text` действия, остальные поля которого содержат `values` (`applies`, `runs`): ответ в `says` или причина, по которой её нельзя запустить; то же самое форма действия пишет под полем во время ввода

# draft
custom_actions_ends_close = Закрыть терминал

# draft
custom_actions_ends_keep = Оставить открытым

# draft
custom_actions_failed = Не удалось выполнить { $action }: { $error }

# draft
custom_actions_field_applies = Для чего показывать

# draft
custom_actions_field_count = Сколько выделено

# draft
custom_actions_field_count_description = Показывать при любом числе выделенных элементов, только для одного или только для нескольких сразу.

# draft
custom_actions_field_enabled = Показывать в меню

# draft
custom_actions_field_ends = По завершении

# draft
custom_actions_field_group = Группа меню

# draft
custom_actions_field_group_description = Часть меню, в которой стоит действие, среди названных пунктов.

# draft
custom_actions_field_icon = Значок

# draft
custom_actions_field_label = Название

# draft
custom_actions_field_label_placeholder = Открыть в моём редакторе

# draft
custom_actions_field_line = Команда

# draft
custom_actions_field_line_description = Программа и её аргументы: %F передаёт ей все выделенные пути, %f запускает её отдельно для каждого.

# draft
custom_actions_field_line_placeholder = editor %F

# draft
custom_actions_field_runs = Запуск

# draft
custom_actions_field_submenu = Подменю

# draft
custom_actions_field_submenu_description = Ваше собственное, где собираются все действия с этим подменю, или одно из уже имеющихся в меню.

# draft
custom_actions_field_submenu_icon = Значок подменю

# draft
custom_actions_field_submenu_placeholder = Нет

# draft
custom_actions_field_types = Типы

# draft
custom_actions_field_types_description = Виды, типы или расширения через запятую; пусто — любые.

# draft
custom_actions_field_types_placeholder = image, .gpx, application/pdf

# draft
custom_actions_for_files = Действие { $action } предназначено для файлов

# draft
custom_actions_for_folders = Действие { $action } предназначено для папок

# draft
custom_actions_for_one = Действие { $action } предназначено только для одного элемента

# draft
custom_actions_for_several = Действие { $action } предназначено для нескольких элементов сразу

# draft
custom_actions_for_types = Действие { $action } предназначено для типов: { $types }

# draft
custom_actions_form = Выполнить { $action }

# draft
custom_actions_form_in = Выполнить { $action } из { $submenu }

# draft
custom_actions_form_in_kept = Выполнить { $action } из { $submenu } ({ $manager })

# draft
custom_actions_form_in_kept_here = Выполнить { $action } из { $submenu } в показанной папке ({ $manager })

# draft
custom_actions_form_kept = Выполнить { $action } ({ $manager })

# draft
custom_actions_form_kept_here = Выполнить { $action } в показанной папке ({ $manager })

# draft
custom_actions_found_code = в его команде есть { $code }, а этот код понимает только { $manager }

# draft
custom_actions_found_code_format = в его команде есть { $code }, а этот код есть только в формате FileManager-Actions

# draft
custom_actions_found_condition = оно показывается при условии, которого Skwir не знает

# draft
custom_actions_found_count = оно для такого числа элементов, которое Skwir не проверяет

# draft
custom_actions_found_description = Действия, которые хранят для вас Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt и Caja, выполняются так же, как ваши.

# draft
custom_actions_found_description_more = Читаются только ваши действия, там, где их хранит каждый файловый менеджер; если действию нужно то, чего Skwir не умеет, оно показано в списке с причиной.

# draft
custom_actions_found_desktop = оно показывается в других рабочих средах, не в вашей

# draft
custom_actions_found_expands = в его команде внутри двойных кавычек есть { $character }: оболочка его обрабатывает, а Skwir — нет

# draft
custom_actions_found_first_only = оно показывается для нескольких элементов, а получает только первый из них

# draft
custom_actions_found_folder = оно выполняется в своей собственной папке, а не в папке выделенных элементов

# draft
custom_actions_found_follow = Читать действия другого файлового менеджера или нет

# draft
custom_actions_found_follow_description = Предлагать или нет, как указано в `on`, действия, которые хранит файловый менеджер `manager` (dolphin, nemo, thunar, nautilus или file-manager-actions для PCManFM-Qt и Caja)

# draft
custom_actions_found_here = { $action } (в показанной папке)

# draft
custom_actions_found_left_out = Не предлагается: { $why }

# draft
custom_actions_found_list = Перечислить действия других файловых менеджеров

# draft
custom_actions_found_list_description = Действия, которые хранят для вас Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt и Caja, как их перечисляют настройки: по файловым менеджерам, каждое с отметкой или с причиной, по которой оно не предлагается

# draft
custom_actions_found_missing = оно запускает { $program }, а эта программа не установлена

# draft
custom_actions_found_names_and_types = оно задаёт и имена, и типы сразу, а Skwir проверяет только что-то одно

# draft
custom_actions_found_not_executable = Dolphin выполняет ваше служебное меню, только если его файл помечен как исполняемый

# draft
custom_actions_found_not_files = оно для других мест, а не для файлов на этом компьютере

# draft
custom_actions_found_pattern = оно для имён, которые Skwir не может прочитать как типы

# draft
custom_actions_found_profiles = у него нет профилей или их несколько, и они выбираются по условиям, которых Skwir не читает

# draft
custom_actions_found_setting = Из других файловых менеджеров

# draft
custom_actions_found_terminal_each = оно открывает терминал для каждого выделенного элемента, а показывается для нескольких

# draft
custom_actions_found_tick = Включить или выключить действие другого файлового менеджера

# draft
custom_actions_found_tick_description = Предлагать или нет, как указано в `on`, в меню Skwir действие `id`, которое хранит другой файловый менеджер

# draft
custom_actions_found_type = оно для { $word }, а Skwir не может прочитать это как тип

# draft
custom_actions_group_change = Изменение

# draft
custom_actions_group_describe = Описание

# draft
custom_actions_group_keep = Копирование и хранение

# draft
custom_actions_group_make = Создание и поиск

# draft
custom_actions_group_open = Открытие

# draft
custom_actions_group_tools = Виды и инструменты

# draft
custom_actions_hidden_data = Выключенные действия, которые хранят другие файловые менеджеры, по их id

# draft
custom_actions_line_example_compare = Сравнить выделенные файлы

# draft
custom_actions_line_example_editor = Открыть выделенное в одном окне редактора

# draft
custom_actions_line_example_shell = Запустить оболочку: её команда в кавычках, пути после sh

# draft
custom_actions_line_examples = Примеры

# draft
custom_actions_line_files = Выделенные файлы

# draft
custom_actions_line_files_note = Не больше одного такого кода, вне кавычек. Команда для файлов должна его содержать: сам он не добавляется. На фоне папки %f — сама папка.

# draft
custom_actions_line_many = Все выделенные пути, за один запуск

# draft
custom_actions_line_many_uris = Все выделенные файлы в виде адресов (file://…), за один запуск

# draft
custom_actions_line_one = Один путь: команда запускается отдельно для каждого

# draft
custom_actions_line_one_uri = Один адрес: команда запускается отдельно для каждого

# draft
custom_actions_line_percent = Знак процента

# draft
custom_actions_line_quoted = Один аргумент вместе с пробелами; внутри \ оставляет ", `, $ и \ как есть

# draft
custom_actions_line_reference = Команда

# draft
custom_actions_line_shell = Команду не читает оболочка: вне кавычек | > < ; & $ * ? ~ # ( ) и ` не допускаются. Чтобы запустить оболочку, напишите sh -c "…" sh %F.

# draft
custom_actions_line_single = Один аргумент, все символы как есть

# draft
custom_actions_line_writing = Как писать

# draft
custom_actions_list = Перечислить свои действия

# draft
custom_actions_list_description = Свои действия, которые можно выполнить, по порядку: сначала ваши, затем те, что хранят другие файловые менеджеры. Для каждого: `id`, `label`, команда `line`, к чему оно относится `applies` (files, folders, both, here), `count` (any, one, several), `types`, как оно выполняется `runs` (background, operation, terminal, output), что делает терминал по завершении `ends` (close, keep), группа меню `group`, `submenu` (ваше название или `@` и id подменю, которое уже есть в меню: `@open_with`), его значок `icon` и значок подменю `submenu_icon`, каждый — имя значка Skwir (`archive`) или `theme:` и имя из темы значков рабочей среды, и включено ли оно `enabled`

# draft
custom_actions_names_no_files = в команде не указаны файлы: добавьте %F для всех сразу или %f, чтобы запускать её отдельно для каждого

# draft
custom_actions_needs_id = каждому действию нужен id: задайте его так: id = "…"

# draft
custom_actions_needs_label = каждому действию нужно название

# draft
custom_actions_no_manager = { $manager } — не тот файловый менеджер, действия которого читает Skwir: dolphin, nemo, thunar, nautilus или file-manager-actions

# draft
custom_actions_no_such = среди ваших действий нет действия с id { $id }: возможно, оно удалено

# draft
custom_actions_not_a_type = { $word } не обозначает тип: укажите вид (image), тип (image/png, image/*) или расширение (.png)

# draft
custom_actions_off = Действие { $action } выключено

# draft
custom_actions_off_data = Файловые менеджеры, действия которых не читаются: dolphin, nemo, thunar, nautilus, file-manager-actions (для PCManFM-Qt и Caja)

# draft
custom_actions_output_too_much = все запуски вместе вывели больше { $size }: это слишком много для копирования

# draft
custom_actions_plugin_description = Запускать ваши собственные программы для выделенных элементов из их меню, палитры или по клавише

# draft
custom_actions_plugin_title = Свои действия

# draft
custom_actions_run = Выполнить своё действие

# draft
custom_actions_run_description = Выполнить своё действие `action` (его id, как его даёт `custom-actions.list`) для `entries`, иначе для выделенного на панели, или для показанной папки, если это действие для фона папки

# draft
custom_actions_runs_background = В фоне

# draft
custom_actions_runs_failed = Запусков с ошибкой — { $failed } из { $count }: { $error }

# draft
custom_actions_runs_operation = Как операция

# draft
custom_actions_runs_output = С копированием вывода

# draft
custom_actions_runs_terminal = В терминале

# draft
custom_actions_says_all = Запускает { $program } один раз со всеми выделенными элементами.

# draft
custom_actions_says_alone = Запускает { $program } в показанной папке.

# draft
custom_actions_says_each = Запускает { $program } отдельно для каждого выделенного элемента.

# draft
custom_actions_says_folder = Запускает { $program } и передаёт показанную папку.

# draft
custom_actions_setting = Ваши действия

# draft
custom_actions_setting_description = Программы, которые запускаются для выделенных элементов из их меню, палитры или по клавише.

# draft
custom_actions_setting_description_more = Команда — это программа и её аргументы, оболочка её не читает: %F передаёт все выделенные пути, %f запускает её отдельно для каждого, %u и %U передают их в виде адресов, %% — знак процента. Чтобы запустить оболочку, напишите sh -c "…" sh %F.

# draft
custom_actions_stopped = Действие { $action } остановлено

# draft
custom_actions_terminal_once = в терминале действие получает все файлы сразу: используйте %F или %U

# draft
custom_actions_twice = в одном меню два действия с названием { $action }: назовите одно из них иначе

# draft
custom_actions_twice_in_palette = есть два действия с названием { $action }, и ни одно не находится в вашем подменю: в палитре их не отличить, назовите одно из них иначе

# draft
custom_actions_types_any = Любой тип изображений: только часть до /

# draft
custom_actions_types_extension = Последнее расширение имени, каким бы ни был тип

# draft
custom_actions_types_kinds = Виды

# draft
custom_actions_types_known = Типы, известные рабочей среде

# draft
custom_actions_types_note = Через запятую, подойдёт любой из них; каждый выделенный файл должен подходить под один из них.

# draft
custom_actions_types_one = Один тип и те, что он охватывает (text/plain охватывает код)

# draft
custom_actions_types_reference = Типы

# draft
custom_actions_types_types = Типы и расширения

# draft
custom_actions_working_many = { $count ->
        [one] { $action }: { $count } элемент
        [few] { $action }: { $count } элемента
        [many] { $action }: { $count } элементов
       *[other] { $action }: { $count } элемента
    }

# draft
custom_actions_working_one = { $action }: { $name }

# draft
custom_actions_wrong = { $action }: { $error }
