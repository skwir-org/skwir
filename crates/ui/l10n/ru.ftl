about_close = Закрывать

about_copied = Скопированная версия Skwir и то, на чем она работает

about_copy_details = Копировать детали

about_debug_build = { $version } (отладочная сборка)

about_detail = { $label }: { $value }

about_display = Отображать

about_display_forced = { $display }, масштаб { $scale }, GPUI_X11_SCALE_FACTOR={ $forced }

about_display_is = { $display }, масштаб { $scale }

about_graphics = Графика

about_graphics_software = { $graphics } (рисуется процессором)

about_language = Язык

about_language_draft = { $languages } ({ $draft }: черновой вариант, еще не полностью рассмотренный); числа { $numbers }, даты { $dates }

about_language_is = { $languages }; числа { $numbers }, даты { $dates }

about_licences = Лицензии

about_named = О Skwir

about_source = Исходный код

about_summary = Расширенный файловый менеджер для людей и агентов.

about_system = Система

about_text = { $font } { $px } px ({ $pt } pt) { $source }; размеры: интерфейс { $interface }, файлы { $files }, чтение { $reading }, код { $code }

about_text_from = от { $desktop }

about_text_label = Текст

about_text_own_size = Собственный размер Skwir

about_text_scaled = { $font } { $px } px ({ $pt } pt) { $source }, масштабирование текста { $scaling }; размеры: интерфейс { $interface }, файлы { $files }, чтение { $reading }, код { $code }

about_version = Версия { $version } · { $licence }

about_website = Веб-сайт

activity_actions = {
    $count ->
    [one] { $count } операция
    [few] { $count } операции
    [many] { $count } операций
   *[other] { $count } операции
    }

activity_announced = { $title } · { $doing }

activity_announced_heard = { $title } запущен

activity_announced_waiting = { $what } · { $why }

activity_announced_waiting_heard = { $what } { $why }

activity_announced_waits_turn = { $what } · ждет своей очереди

activity_at_left = { $percent } · { $left }

activity_cancel = Отмена

activity_cancel_all = Отменить все

activity_cancel_all_tip = {
    $count ->
    [1] Отменить 1 операцию
   *[other] Отменить все операции { $count }.
    }

activity_cancel_waiting = Отменить ожидание

activity_card_getting_ready = Готовимся, { $amount }

activity_card_going_on = Продолжаем, { $amount }

activity_card_paused = Приостановлено на { $amount }

activity_card_sending = { $sending }, { $amount }

activity_card_stopping = Остановка на { $amount }

activity_dismiss = Увольнять

activity_earlier = Ранее

activity_earlier_count = Раньше ({ $count })

activity_fold = Сложите в нижний колонтитул

activity_fold_tip = Сложите активность в нижний колонтитул

activity_getting_ready = готовлюсь…

activity_getting_ready_opening = Готовимся…

activity_how_waiting = { $how } · {
    $count ->
    [one] { $count } ждёт
    [few] { $count } ожидания
    [many] { $count } ожидание
   *[other] { $count } ждёт
    }

activity_into = В { $folders }

activity_into_more = {
    $count ->
    [one] { $count } другая папка
    [few] еще { $count } папки
    [many] еще { $count } папок
   *[other] { $count } другие папки
    }

activity_left_waiting = { $left } · {
    $count ->
    [one] { $count } ждёт
    [few] { $count } ожидания
    [many] { $count } ожидание
   *[other] { $count } ждёт
    }

activity_name = Активность

activity_next = { $what } · { $why }

activity_nothing_under_way = Ничего не происходит. То, что было сделано, находится в истории отмены.

activity_pause = Пауза

activity_pause_all = Приостановить все

activity_paused_at = остановился на { $percent }

activity_paused_at_opening = Приостановлено на { $percent }

activity_percent = { $percent }%

activity_queue = { $at } из { $of }

activity_queue_how = { $queue } · { $how }

activity_resume = Резюме

activity_resume_all = Возобновить все

activity_retry = Повторить попытку

activity_spell_at = { $at } из { $of } · { $percent }

activity_spell_label = {
    $at ->
    [one] { $at } из {
                  $of ->
                  [one] { $of } операция
                  [few] { $of } операции
                  [many] { $of } операций
                 *[other] { $of } операции
                  }
    [few] { $at } из {
                  $of ->
                  [one] { $of } операция
                 *[other] { $of } операции
                  }
    [many] { $at } из {
                   $of ->
                   [one] { $of } операция
                  *[other] { $of } операции
                   }
   *[other] { $at } из {
                    $of ->
                    [one] { $of } операция
                    [few] { $of } операции
                    [many] { $of } операций
                   *[other] { $of } операции
                    }
    }

activity_stopped = Остановлено

activity_stopped_heading = Остановлено

activity_stopped_title = { $title }: остановлено

activity_stopping = остановка…

activity_stopping_button = Остановка…

activity_stopping_opening = Остановка…

activity_strip_label = Активность: { $said }

activity_waiting_count = {
    $count ->
    [one] { $count } ждёт
    [few] { $count } ожидания
    [many] { $count } ожидание
   *[other] { $count } ждёт
    }

activity_waiting_heading = Ожидающий

activity_waiting_list = Ожидающий

activity_waiting_not_counted = Ожидающий · {
    $count ->
    [one] { $count } быстрый
    [few] { $count } быстрых
    [many] { $count } быстрых
   *[other] { $count } быстрые
    } не засчитано

activity_what_how = { $what } · { $how }

activity_what_queue_how = { $what } · { $queue } · { $how }

activity_working = работающий…

activity_working_opening = Работающий…

address_a_to_z = от А до Я

address_a_to_z_said = от А до Я

address_about = О Skwir

address_above = Выше { $place }

address_at_the_bottom = Внизу

address_auto = Авто

address_back_tip = Назад · удерживайте или щелкните правой кнопкой мыши, чтобы просмотреть историю

address_buttons = Кнопки…

address_buttons_tip = Выберите кнопки рядом с адресом: в каких представлениях они есть и стоит ли «Вверх» после «Назад» и «Вперед»

address_caption_accessed = Указывает ли каждая плитка под своим именем, когда она была прочитана в последний раз

address_caption_created = Указывает ли каждая плитка под своим названием время ее создания

address_caption_deleted = Указывает ли каждая плитка под своим именем дату ее удаления

address_caption_dimensions = Указываются ли размеры каждой плитки под ее названием

address_caption_duration = Указывает ли каждая плитка свою продолжительность под своим названием

address_caption_extension = Указывает ли каждая плитка свое расширение под своим именем

address_caption_folder = Указывает ли каждая плитка свою папку под своим именем

address_caption_kind = Указывает ли каждая плитка свой тип под своим названием

address_caption_modified = Указывает ли каждая плитка под своим названием, когда она была изменена

address_caption_name = Говорит ли каждая плитка свое название

address_caption_owner = Сообщает ли каждая плитка о своем владельце под своим именем

address_caption_rating = Указывает ли каждая плитка свой рейтинг под своим названием

address_caption_size = Указывает ли каждая плитка свой размер под своим названием

address_caption_tags = Указывает ли каждая плитка свои теги под своим именем

address_caption_taken = Указывает ли каждая плитка под своим названием, когда она была взята

address_caption_type = Указывает ли каждая плитка свой тип под своим названием

address_caption_vcs = Указывает ли каждый тайл свое состояние в Git под своим именем

address_changes_first = Изменения в первую очередь

address_changes_first_said = меняется первым

address_changes_last = Изменения в последнюю очередь

address_changes_last_said = изменения в последнюю очередь

address_collapse_all = Свернуть все

address_collapse_all_tip = Закройте все открытые папки на месте

address_companions = Сопутствующие файлы

address_companions_tip = Также перечислите файлы, в которых рядом с собой хранятся заметки другого файла (файлы._ Mac, дополнительные файлы)

address_default_buttons = Кнопки по умолчанию

address_default_buttons_tip = Вернемся к кнопкам, которые есть в Skwir

address_default_levels = Уровни по умолчанию

address_default_size = Размер по умолчанию

address_direction = Направление

address_edit_search = Изменить этот поиск

address_fewer_levels = Меньше уровней (или Ctrl и колесо)

address_folders_above = Папки выше { $folder }

address_folders_first = Сначала папки

address_folders_first_tip = Список папок перед файлами: в этой папке, где он помнит их порядок, иначе в каждой папке; уйди, рассортируй их вместе

address_forward_tip = Вперед · удерживайте или щелкните правой кнопкой мыши, чтобы просмотреть историю

address_grid_fill = Заполнить миниатюры

address_grid_fill_tip = Обрезать миниатюры в сетке, чтобы заполнить их поле

address_group_by = Группировать по { $key }

address_group_by_menu = Группировать по

address_group_none = Никто

address_group_none_tip = Не группировать

address_group_same = То же, что сортировка

address_group_same_tip = Группировать по тому, по чему отсортированы файлы, в направлении

address_hidden = Скрытые файлы

address_hidden_go_menu = Куда идут скрытые файлы

address_hidden_go_tip = Где перечислены скрытые файлы и папки, любого типа: в этой папке, где он помнит их порядок, иначе в каждой папке

address_hidden_tip = Показать скрытые файлы

address_highest = самый высокий

address_highest_first = Самый высокий первый

address_in = В { $place }

address_larger = Больше (или Ctrl и колесо)

address_largest = крупнейший

address_largest_first = Самый большой первый

address_layout_member = Файл в архиве

address_layout_preview = Предварительный просмотр

address_layout_split = Расколоть

address_least_relevant = наименее релевантный

address_least_relevant_first = Наименее релевантно в первую очередь

address_levels = Уровни

address_longest = самый длинный

address_longest_first = Самый длинный первый

address_lowest = самый низкий

address_lowest_first = Сначала самый низкий

address_member_auto = Автоматически: под файлами архива, пока превью справа, справа от них, пока он внизу

address_more = Более

address_more_levels = Больше уровней (или Ctrl и колесо)

address_most_relevant = самый актуальный

address_most_relevant_first = Самое актуальное в первую очередь

address_navigation_buttons = Кнопки навигации

address_new_tab = Новая вкладка

address_new_window = Новое окно

address_newest = новейший

address_newest_first = Сначала самые новые

address_oldest = самый старый

address_oldest_first = Сначала самый старый

address_on_the_right = Справа

address_one_above = Один над другим

address_palette = Палитра команд…

address_palette_tip = Палитра команд

address_panes_auto = Автоматически: одно над другим, если высота окна превышает ширину, в противном случае — рядом

address_path = Путь

address_preview = Предварительный просмотр

address_preview_auto = Автоматически: внизу, пока окно выше ширины, в противном случае справа

address_properties = Характеристики

address_quick_filters = Быстрые фильтры

address_quick_filters_tip = Предлагайте типы, годы и теги файлов этой панели над ними, с указанием количества файлов в каждом, чтобы отображались только те, которые пока не были удалены

address_quit = Покидать

address_quit_tip = Выйти из Skwir

address_redo = Повторить

address_redo_plan = Повторить { $plan }

address_remember_folder = Помните об этой папке

address_remember_folder_dialog_tip = Показывать эту папку в порядке, установленном выше, везде, где ее показывает окно, отвечающее на диалог другой программы, независимо от того, что помнят ваши собственные окна, в этом представлении, где панель отображает список или сетку, кроме собственной панели; выключено, оно занимает панель

address_remember_folder_tip = Покажите эту папку в указанном выше порядке везде, где ее показывают ваши окна, в этом представлении, где на панели отображается список или сетка, кроме собственной панели; выключено, оно занимает панель

address_remember_place = Помните об этом месте

address_remember_place_dialog_tip = Покажите это место в порядке, установленном выше, везде, где его показывает окно, отвечающее на диалог другой программы, независимо от того, что помнят ваши собственные окна, в этом представлении, где панель отображает список или сетку, кроме собственной панели; выключено, оно занимает панель

address_remember_place_tip = Показывать это место в порядке, установленном выше, везде, где оно отображается в ваших окнах, в этом представлении, где на панели отображается список или сетка, кроме собственной панели; выключено, оно занимает панель

address_remember_search_tip = Порядок поиска не запоминается: его условия такие, какие есть

address_remove_kept = Удалить с боковой панели

address_search_folder = Искать в этой папке и ее подпапках

address_search_place = Поиск { $place }

address_settings = Настройки…

address_settings_tip = Настройки

address_shortcuts = Ярлыки…

address_shortcuts_tip = Ярлыки здесь

address_shortest = самый короткий

address_shortest_first = Сначала кратчайший

address_side_by_side = Бок о бок

address_sidebar = Боковая панель

address_size = Размер

address_smaller = Меньше (или Ctrl и колесо)

address_smallest = самый маленький

address_smallest_first = Сначала самый маленький

address_sort_by = Сортировать по { $key }

address_sort_by_menu = Сортировать по

address_sort_said = { $key }, { $direction }

address_split = Расколоть

address_terminal = Терминал

address_timeline = Хронология

address_timeline_tip = Показывать, когда файлы на этой панели менялись под ними, панель для каждого дня, недели, месяца или года; нажатая полоска показывает только свои файлы

address_under_names_menu = Под именами

address_under_names_none = Никто

address_under_names_shown = { $captions }

address_undo = Отменить

address_undo_history = Отменить историю…

address_undo_history_tip = Отменить историю

address_undo_once_ended = Отменить { $plan } (как только оно закончится)

address_undo_plan = Отменить { $plan }

address_up_button = Вверх

address_up_button_tip = Стоит ли «Вверх» после «Назад» и «Вперед»: он переходит в папку, в которой находится эта папка, как это делает Alt+Up

address_up_tip = Вверх на один уровень

address_view_button_tip = Есть ли в представлении { $view } кнопка

address_view_buttons = Кнопки просмотра

address_view_buttons_tip = Имеются ли в представлениях кнопки рядом с адресом; выключено, одна кнопка, показанный вид, открывает меню «Вид»

address_view_menu = Сортировка, скрытые файлы и масштабирование

address_view_menu_of = { $view } просмотр, сортировка, скрытые файлы и масштабирование

address_view_menu_views = Просмотр, сортировка, скрытые файлы и масштабирование

address_views = Просмотры

address_z_to_a = от Я до А

address_z_to_a_said = от Я до А

address_zoom_default = По умолчанию

bytes_forward_only = Шестнадцатеричный вид выполняет поиск только вперед

bytes_no_view = нет просмотра байтов

bytes_offset_refused = Введите десятичное или шестнадцатеричное смещение

choose_choices = Выбор

choose_empty = Не из чего выбирать

choose_needs = { $command } нужен выбор или источник

choose_nothing = не из чего выбирать

choose_placeholder = Введите фильтр

choose_unreadable = нечитаемый выбор

chooser_accept_folder = Выбирать

chooser_accept_folders = {
    $count ->
    [one] Выберите папку { $count }.
    [few] Выберите { $count } папки
    [many] Выберите { $count } папок
   *[other] Выберите папки { $count }
    }

chooser_accept_open = Открыть

chooser_accept_open_files = {
    $count ->
    [one] Открыть файл { $count }
    [few] Открыть { $count } файла
    [many] Открыть { $count } файлов
   *[other] Открыть файлы { $count }
    }

chooser_accept_save = Сохранять

chooser_accept_save_files = {
    $count ->
    [one] Сохранить файл { $count }
    [few] Сохранить { $count } файла
    [many] Сохранить { $count } файлов
   *[other] Сохраните файлы { $count }.
    }

chooser_all_files = Все файлы

chooser_cancel = Отмена

chooser_choose_file = Сначала выберите файл

chooser_choose_folder = Сначала выберите папку

chooser_filter = Показаны файлы

chooser_folder_forgotten = { $folder } удален из последних папок

chooser_folder_put_back = { $folder } положить обратно в недавние папки

chooser_folder_taken = В { $folder } есть папка { $name }: выберите другую папку для сохранения

chooser_folders_cleared = Недавние папки очищены

chooser_folders_put_back = Недавние папки возвращены

chooser_name = Имя

chooser_name_placeholder = Имя файла

chooser_no_folder = Нет папки { $folder }

chooser_no_window_folder = Ни в одном из ваших окон не отображается папка, в которую можно перейти

chooser_not_given = Файлы в { $place } выбрать нельзя

chooser_replace = Заменить { $name }? Файл с таким именем уже есть в { $folder }.

chooser_replace_several = {
    $count ->
    [one] Заменить одноименный файл уже в { $folder }?
    [few] Заменить { $count } одноименных файла уже в { $folder }?
    [many] Заменить { $count } одноименных файлов уже в { $folder }?
   *[other] Заменить одноименные файлы { $count }, уже имеющиеся в { $folder }?
    }

chooser_save_in_folder = Перейти в папку для сохранения

chooser_title_folder = Выберите папку

chooser_title_open = Открыть

chooser_title_save = Сохранять

chooser_type_name = Введите имя для сохранения

clashes_cancel = Отмена

clashes_copy = Копировать

clashes_files_and_folders_for_all = Файлы и папки для всех

clashes_files_for_all = Файлы для всех

clashes_folders_for_all = Папки для всех

clashes_folders_onto_folders_for_all = Папки на папки, для всех

clashes_for_good = { $folder } находится в сетевой папке, в которой не хранится корзина: то, что там заменяется, удаляется навсегда.

clashes_keep_both = Держите оба

clashes_kept_as = → { $name }

clashes_kept_as_field = →

clashes_keys_naming = ↑↓ строка, ←→ его выбор, F2 его сохраненное имя · Enter продолжается, Escape отменяет

clashes_link = Связь

clashes_merge = Объединить

clashes_more_waiting = {
    $count ->
    [one] { $count } еще жду
    [few] еще { $count } ждут
    [many] еще { $count } жду
   *[other] { $count } еще жду
    }

clashes_move = Двигаться

clashes_name_label = Сохранено как

clashes_name_taken = { $name } взят там

clashes_named = Имена уже заняты

clashes_nothing_copied = Ничего не копируется, пока вы не выберете.

clashes_nothing_linked = Ничто не связано, пока вы не выберете.

clashes_nothing_moved = Ничто не будет перемещено, пока вы не выберете.

clashes_replace = Заменять

clashes_replace_if_newer = Замените, если новее

clashes_side_file = файл

clashes_side_file_at = файл, { $time }

clashes_side_folder = папка

clashes_side_folder_at = папка { $time }

clashes_side_size = { $size }

clashes_side_size_at = { $size }, { $time }

clashes_sides = Ваш: { $yours } — Там: { $theirs }

clashes_sides_theirs_newer = Ваш: { $yours } — Там: { $theirs } · новее

clashes_sides_yours_newer = Ваш: { $yours } · новее — Там: { $theirs }

clashes_skip = Пропускать

clashes_title = {
    $count ->
    [one] Имя { $count } уже в { $folder }
    [few] { $count } имени уже в { $folder }
    [many] { $count } имен уже в { $folder }
   *[other] Имена { $count } уже есть в { $folder }
    }

clipboard_all_gone = Скопированные элементы больше не существуют

clipboard_nothing_to_paste = Нечего вставлять

clipboard_some_gone = {
    $count ->
    [one] Скопированный элемент { $count } больше не существует.
    [few] { $count } скопированных элемента больше не существуют
    [many] { $count } скопированных элементов больше не существуют
   *[other] Скопированные элементы { $count } больше не существуют.
    }

clipboard_unreachable = {
    $count ->
    [one] В буфере обмена находится { $count } { $scheme }: объект Skwir не удается достичь.
    [few] В буфере обмена хранятся { $count } { $scheme }: объекты, до которых Skwir не может добраться.
    [many] В буфере обмена содержится { $count } { $scheme }: объекты, до которых Skwir не может добраться.
   *[other] В буфере обмена хранятся { $count } { $scheme }: объекты, до которых Skwir не может добраться.
    }

clipboard_unreachable_remote = {
    $count ->
    [one] В буфере обмена хранится удаленный элемент { $count }, к которому Skwir не может получить доступ.
    [few] В буфере обмена хранятся { $count } удаленных объекта, до которых Skwir не может добраться.
    [many] В буфере обмена хранятся { $count } удаленных объектов, до которых Skwir не может добраться.
   *[other] В буфере обмена хранятся удаленные элементы { $count }, к которым Skwir не может получить доступ.
    }

code_preview_folded = … {
    $count ->
    [one] Линия { $count }
    [few] { $count } строки
    [many] { $count } строк
   *[other] Строки { $count }
    }

commands_about = О Skwir

commands_about_description = Показать версию и лицензию Skwir, а также то, на чем он работает

commands_accept = Подтверждать

commands_accept_description = Ответьте да на заданный вопрос

commands_activity = Активность

commands_activity_cancel_all = Отменить все операции

commands_activity_cancel_all_description = Отменить каждую выполняемую операцию и каждую операцию, ожидающую своей очереди: то, что сделал каждый, остается невыполнимым, а то, что осталось наполовину выполненным, возвращается обратно

commands_activity_description = Откройте действие над его полосой в нижнем колонтитуле с помощью клавиатуры или сверните его, как только у него появится клавиатура: что выполняется, с помощью «Паузы» и «Отмена», что ожидает и что завершило этот сеанс, чего нет в истории отмены (что не удалось, было отменено или не может быть отменено, и ответы, которые не являются операциями), с помощью «Повторить» или «Отменить». Он остается открытым, пока не будет сложен, и открывается сам по себе после завершения операции, запрошенной в окне (Открыть действие после, по умолчанию 1.5 s) (ADR-114)

commands_activity_earlier = Показать ранее в активности

commands_activity_earlier_description = Развернуть ранее в нижней части действия или снова свернуть: что завершило этот сеанс, чего нет в истории отмены

commands_activity_pause_all = Приостановить все операции

commands_activity_pause_all_description = Приостанавливайте каждую выполняемую операцию или возобновляйте их все после приостановки каждой из них; то, что ждет, продолжает ждать

commands_agent_copies = для агента { $command } копирует через ui.preview_copy, который сначала запрашивает пользователя

commands_agent_follows_label = для агента { $command } следует по ссылке по своей цели (`link`), а не по введенной метке

commands_agent_opens_address = для агента { $command } открывает адрес через ui.open_url, который сначала запрашивает у пользователя

commands_ask = Запросить строку текста

commands_ask_description = Запросите у пользователя строку текста и запустите с ней команду

commands_choose = Спросите о выборе

commands_choose_description = Попросите пользователя выбрать один из вариантов, заданных или перечисленных в команде, и запустите выбранный вариант

commands_choose_option = Переключить опцию

commands_choose_option_description = Переключите вариант выбора (всегда использовать для…)

commands_chooser_accept = Ответьте на диалог

commands_chooser_accept_description = В окне, отвечающем на диалоговое окно «Открыть» или «Сохранить» другой программы: выберите то, что выбрано, или имя, введенное в показанную папку, как просила программа

commands_chooser_cancel = Отменить диалог

commands_chooser_cancel_description = В окне, отвечающем на диалог открытия или сохранения другой программы: ничего не выбирайте и закройте окно

commands_chooser_choice = Установить выбор диалога

commands_chooser_choice_description = В окне, отвечающем на диалог другой программы: установите для параметра `id` значение `value`, true или false для переключателя, идентификатор опции для списка

commands_chooser_clear_folders = Очистить последние папки

commands_chooser_filter = Показать файлы фильтра

commands_chooser_filter_description = В окне, отвечающем на диалог другой программы: показать файлы фильтра программы `index` (с 0), или все файлы без него

commands_chooser_forget_folders = Забудьте, где программа выбрала

commands_chooser_forget_folders_description = В окне, отвечающем на диалог другой программы: выньте `folder` из папок, которые программа выбрала в последний раз, или из всех папок без нее (если ничего не осталось, следующий диалог начнется так, как если бы он никуда не выбирал); с помощью `restore` вернуть заданные папки, сначала самые новые, и когда он в последний раз выбирал (`used`), как это делает Отмена удаления `folder` (или каждого из них), его Повтор удаляет его снова; `undo` говорит, что это отмена, сказано с помощью Redo

commands_chooser_last_window = Перейти в папку последнего окна

commands_chooser_last_window_description = В окне, отвечающем на диалог открытия или сохранения другой программы: перейдите в папку окна, использованного последним, первую из вкладок Skwir на боковой панели; Назад идет туда, где это было

commands_close_window = Закрыть окно

commands_close_window_description = Закройте это окно и его вкладки, которые возвращаются при повторном открытии закрытой вкладки; последнее окно закрывается так же, как и его кнопка закрытия, что происходит без нее

commands_columns = Показать или скрыть столбец

commands_columns_description = Показать или скрыть один из столбцов с подробными сведениями списка

commands_columns_reset = Сбросить ширину столбцов

commands_columns_reset_description = Присвойте столбцам подробных сведений списка и представлению «Столбцы» ширину по умолчанию

commands_compare_copied = Сравните с скопированным

commands_compare_copied_description = Скажите, содержит ли буфер обмена текст (контрольную сумму, которую дает страница загрузки, одно слово или все), игнорируя регистр

commands_contents_pin = Предварительный просмотр: держать содержимое открытым

commands_contents_pin_description = Держите содержимое открытым рядом с тем, что читается, содержимое сужается или позвольте выбору части закрыть их

commands_context_menu = Открыть меню

commands_context_menu_description = Откройте меню выбранного фрагмента или показанной папки

commands_copy_other = Копировать на другую панель

commands_copy_other_description = Скопируйте выделение в то, что отображается на другой панели

commands_copy_text = Копировать

commands_copy_text_description = Поместить текст в буфер обмена

commands_create_here = Новое здесь…

commands_create_here_description = Сделайте то, что делает местоположение (тег в папке тега)

commands_cursor = Переместите курсор

commands_cursor_description = переместить курсор списка файлов (`to`), а вместе с ним и выделение, как говорит `step`

commands_cursor_extend_to = {
    $to ->
    [up] Расширить выделение вверх
    [down] Расширить выделение вниз
    [left] Расширить выделение влево
    [right] Расширить выделение вправо
    [page_up] Расширить выделение на страницу вверх
    [page_down] Расширить выбор на страницу вниз
    [half_page_up] Расширить выделение на полстраницы вверх
    [half_page_down] Расширить выделение на полстраницы вниз
    [home] Расширить выбор до первого элемента
    [end] Расширить выбор до последнего элемента
    [here] Расширить выделение до элемента под курсором
    [previous] Расширить выбор до предыдущего элемента
   *[next] Расширить выбор до следующего элемента
    }

commands_cursor_family_extend = Расширить выбор

commands_cursor_family_extend_paged = Расширить выделение на страницу вверх или вниз

commands_cursor_family_go = Идти

commands_cursor_family_go_paged = Перейти на страницу вверх или вниз

commands_cursor_family_move = Переместите курсор

commands_cursor_family_move_paged = Переместить курсор на страницу вверх или вниз

commands_cursor_family_select = Выбирать

commands_cursor_family_select_paged = Выберите страницу вверх или вниз

commands_cursor_go_to = {
    $to ->
    [up] Поднимись
    [down] Спуститься
    [left] Иди налево
    [right] Идите направо
    [page_up] Перейти на страницу вверх
    [page_down] Перейти на страницу вниз
    [half_page_up] Перейти на полстраницы вверх
    [half_page_down] Перейти на полстраницы вниз
    [home] Перейти к первому пункту
    [end] Перейти к последнему элементу
    [here] Перейти к элементу под курсором
    [previous] Перейти к предыдущему элементу
   *[next] Перейти к следующему элементу
    }

commands_cursor_move_to = {
    $to ->
    [up] Переместить курсор вверх
    [down] Переместить курсор вниз
    [left] Переместить курсор влево
    [right] Переместите курсор вправо
    [page_up] Переместить курсор на страницу вверх
    [page_down] Переместить курсор на страницу вниз
    [half_page_up] Переместить курсор на полстраницы вверх
    [half_page_down] Переместить курсор на полстраницы вниз
    [home] Переместите курсор на первый элемент
    [end] Переместите курсор на последний элемент
    [here] Переместите курсор на элемент под курсором
    [previous] Переместить курсор к предыдущему элементу
   *[next] Переместите курсор к следующему элементу
    }

commands_cursor_pick = Выбрать или снять

commands_cursor_pick_description = Выберите или отмените выбор элемента под курсором, как знак Язи, затем перейдите к следующему

commands_cursor_select_to = {
    $to ->
    [up] Выберите вверх
    [down] Выберите вниз
    [left] Выбрать слева
    [right] Выберите правильно
    [page_up] Выберите страницу вверх
    [page_down] Выберите страницу вниз
    [half_page_up] Выбрать полстраницы вверх
    [half_page_down] Выбрать на полстраницы вниз
    [home] Выберите первый элемент
    [end] Выбрать до последнего элемента
    [here] Выбрать только элемент под курсором
    [previous] Перейти к предыдущему элементу
   *[next] Перейти к следующему элементу
    }

commands_cursor_toggle = Выбрать или отменить выбор

commands_cursor_toggle_description = Выберите или отмените выбор элемента под курсором

commands_dismiss = Отмена

commands_dismiss_description = Ответьте нет на заданный вопрос

commands_family_preview_page = Предварительный просмотр: переверните страницу

commands_family_preview_zoom = Предварительный просмотр: увеличить

commands_family_text_size = Размер текста

commands_family_zoom = Увеличить

commands_field_complete = Возьмите то, что предлагает поле

commands_field_complete_description = Среди того, что предлагает вводимое поле по мере его ввода (начало заполнителя, знак), переместите выделение на `step`, возьмите элемент `group` и имя `item` или тот, который освещен: он занимает место набранной части (ADR-137)

commands_field_edit = Редактировать текст поля

commands_field_edit_description = Сделайте с текстом поля, в котором есть клавиатура, то, что делает строка его меню (`edit`: отменить, повторить, вырезать, скопировать, вставить, удалить, выбрать_все), как это делают его клавиши

commands_field_reference = Что занимает поле

commands_field_reference_description = показать под вводимым полем, что для этого нужно: его заполнители, термины или знаки, каждый со своим значением и значением, взятую строку, написанную там, где стоит курсор (ADR-137); показано, F1 показывает клавиши места. Поле адреса говорит об этом на карточке; `field` (его `?`) включает и выключает это

commands_file_chooser_list = Какие ответы открывают и сохраняют диалоги

commands_file_chooser_list_description = Что соответствует диалоговым окнам открытия и сохранения других программ, как указано в настройках: для них установлены серверные части портала рабочего стола, каждый из которых имеет `dialogs.choose`, который его выбирает, а тот - его имена конфигурации. Ответы по памяти

commands_file_chooser_put_back = Верните ответ, что ответили, откройте и сохраните диалоги

commands_file_chooser_put_back_description = Верните конфигурацию портала пользователя так, как она была до выбора `done` (то, что выполняет Отмена `dialogs.choose`, из его уведомления), только пока файл содержит то, что записано этим выбором

commands_file_chooser_set = Выбирайте, какие ответы открывают и сохраняйте диалоги

commands_file_chooser_set_description = Имя `portal` (серверная часть портала рабочего стола по имени файла.portal; пустое, если его нет) для диалоговых окон открытия и сохранения других программ в конфигурации портала пользователя, остальные строки сохраняются; это применяется, когда портал запускается снова. Уведомление предлагает отменить

commands_filter = Фильтр…

commands_filter_description = Фильтруйте папку, отображаемую в поле адреса по мере ввода, исключая ее подпапки, начиная с `text`, где она указана; то что там набрано ищется только в папке

commands_find = Найдите имя…

commands_find_description = Найдите имя на панели по мере его ввода, после курсора или перед ним

commands_find_next = Найдите следующее имя

commands_find_next_description = Снова найдите имя, которое искали последним, после курсора (или перед ним)

commands_focus_address = Адресная строка фокуса

commands_focus_address_description = Изменить путь активной панели

commands_focus_next_part = Фокус на следующей части окна

commands_focus_next_part_description = Подведите клавиатуру к следующей части отображаемого окна: боковой панели, файлам, предварительному просмотру

commands_focus_other_pane = Фокус на другой панели

commands_focus_other_pane_description = Перенесите клавиатуру на другую панель разделения

commands_focus_pane = Список файлов фокуса

commands_focus_pane_description = Отдать клавиатуру на активную панель

commands_focus_player = Фокус игрока

commands_focus_player_description = Отдайте клавиатуру закрепленному игроку, иначе — пользователю предварительного просмотра; оттуда обратно к файлам

commands_focus_preview = Предварительный просмотр фокуса

commands_focus_preview_description = Отдать клавиатуру в режим предварительного просмотра, если он выключен; из предварительного просмотра вернуться к файлам

commands_focus_sidebar = Боковая панель фокуса

commands_focus_sidebar_description = Отдать клавиатуру на боковую панель

commands_focus_timeline = Временная шкала фокуса

commands_focus_timeline_description = Отдать клавиатуру временной шкале, откроется, если она закрыта; из временной шкалы обратно к файлам

commands_folders_hide = Скрыть из папок

commands_form_complete = Заполните папку

commands_form_complete_description = Заполните папку, введенную в диалоговом окне. Сохранить как: папка, выделенная в ее списке, в противном случае запустите папки, завершающие ее, в общем доступе, иначе первая из них, имя сохранится

commands_form_up = Папка выше

commands_form_up_description = В диалоговом окне «Сохранить как» в папке над введенной папкой имя сохраняется

commands_full_width = Переключить чтение в полную ширину

commands_full_width_description = Читать текст по всей панели

commands_fullscreen_controls = Полный экран: элементы управления

commands_fullscreen_controls_description = Показать или скрыть панель над предпросмотром на весь экран

commands_fullscreen_step = Полный экран: следующий

commands_fullscreen_step_description = На весь экран показать следующее или предыдущее изображение панели или перевернуть страницу

commands_give_other = Отправить на другую панель…

commands_give_other_description = Спросите, что делает выделение в том, что показывает другая панель, как спрашивает капля: переместить, скопировать или связать его туда, или что предлагает плагин (извлечь архив)

commands_grammar_choose = Выберите грамматику языка

commands_grammar_choose_description = Раскрасьте `language` (его имя в нижнем регистре) с помощью `grammar`: auto (как говорит Автоматическое использование), bat, Plain или там, где была найдена его грамматика Tree-sitter (skwir, Tree-sitter, Zed, Helix, Neovim, System, emacs)

commands_grammar_folders = Где искали грамматики

commands_grammar_folders_description = Где искали грамматики сидящих на дереве, когда они были найдены в последний раз: что было почти найдено, каждая из которых говорила, что делать, затем каждая прочитанная папка и языки, которые она содержала

commands_grid_caption = Показать или скрыть заголовок сетки

commands_grid_caption_description = Произнесите одну подпись под каждым именем в сетке или не произносите больше: его теги или одну из деталей списка, используя его настройку (ui.grid_caption_tags, ui.grid_caption_size…)

commands_grid_fill = Переключить заполненные миниатюры

commands_grid_fill_description = Обрезать миниатюры в сетке, чтобы заполнить их поле

commands_history_menu = Назад: история…

commands_history_menu_description = Перечислите историю позади или впереди вперед

commands_inspect = Предварительный просмотр действия

commands_inspect_description = Сделайте что-нибудь в структурированном предварительном просмотре (`action`: поиск, копирование, структура, источник, шестнадцатеричный код…)

commands_jump = Прыгай…

commands_jump_description = Введите в поле адреса, места, куда можно пойти, предлагаются в первую очередь

commands_key_about_close = Закрыть О нас

commands_key_actions_down = Перейти к действию ниже

commands_key_actions_first = Перейти к первому действию

commands_key_actions_last = Перейти к последнему действию

commands_key_actions_left = Идите к ключу слева

commands_key_actions_open = Измените ключ или добавьте его

commands_key_actions_page_down = Перейти на страницу вниз по действиям

commands_key_actions_page_up = Перейти на страницу вверх по действиям

commands_key_actions_remove = Удалить ключ

commands_key_actions_right = Идите к ключу справа

commands_key_actions_up = Перейти к действию выше

commands_key_adjust_least = Наименьший

commands_key_adjust_less = Меньше или предыдущий выбор

commands_key_adjust_more = Еще или следующий выбор

commands_key_adjust_most = Самый

commands_key_adjust_much_less = Гораздо меньше

commands_key_adjust_much_more = Гораздо больше

commands_key_bar_first = Первый бар

commands_key_bar_last = Последний бар

commands_key_bar_next = Следующий бар

commands_key_bar_next_too = Выберите и следующий бар

commands_key_bar_previous = Предыдущий бар

commands_key_bar_previous_too = Также выберите предыдущий бар

commands_key_bars_earlier = Более ранние бары

commands_key_bars_later = Более поздние бары

commands_key_bars_to_first = Выберите такты обратно к первому

commands_key_bars_to_last = Выбирайте планки до последнего

commands_key_case_next = Следующий случай

commands_key_case_previous = Предыдущий случай

commands_key_exclusions_down = Перейти в папку ниже

commands_key_exclusions_first = Перейти в первую категорию

commands_key_exclusions_last = Перейти к последней папке

commands_key_exclusions_left = Сверните категорию или перейдите к ней

commands_key_exclusions_menu = Открыть меню папки

commands_key_exclusions_open = Поверните переключатель или установите флажок

commands_key_exclusions_page_down = Перейти на страницу вниз по папкам

commands_key_exclusions_page_up = Перейти на страницу вверх по папкам

commands_key_exclusions_remove = Удалить папку, которую вы добавили

commands_key_exclusions_right = Раскройте категорию

commands_key_exclusions_up = Перейти в папку выше

commands_key_fullscreen_next = Полный экран: следующее изображение или страница

commands_key_fullscreen_previous = Полный экран: предыдущее изображение или страница

commands_key_in_menu = Ключ в меню

commands_key_in_settings = Ключ в настройках

commands_key_inspect_back = Закройте показанный файл

commands_key_inspect_end = Прокрутить до конца

commands_key_inspect_fold = Свернуть папку или перейти к ней

commands_key_inspect_larger = Предварительный просмотр: увеличенный текст

commands_key_inspect_links_close = Перестаньте помечать ссылки

commands_key_inspect_menus = Открыть меню того, что показано

commands_key_inspect_next = Следующий файл

commands_key_inspect_page_down = Прокрутить страницу вниз

commands_key_inspect_page_up = Прокрутить страницу вверх

commands_key_inspect_previous = Предыдущий файл

commands_key_inspect_reset = Предварительный просмотр: текст в его размере

commands_key_inspect_scroll_down = Прокрутите вниз

commands_key_inspect_scroll_up = Прокрутите вверх

commands_key_inspect_smaller = Предварительный просмотр: уменьшенный текст

commands_key_inspect_start = Прокрутите до начала

commands_key_inspect_unfold = Развернуть папку

commands_key_list_left = Предыдущий в строке

commands_key_list_next = Следующий в списке

commands_key_list_page_down = Страница вниз по списку

commands_key_list_page_up = Страница вверх по списку

commands_key_list_previous = Предыдущий в списке

commands_key_list_right = Следующий в ряду

commands_key_map_down = Карта: двигаться вниз

commands_key_map_left = Карта: двигаться влево

commands_key_map_next = Карта: следующее место

commands_key_map_previous = Карта: предыдущее место

commands_key_map_right = Карта: двигаться вправо

commands_key_map_up = Карта: двигаться вверх

commands_key_media_mute = Отключить или включить звук

commands_key_media_play = Воспроизвести или поставить на паузу

commands_key_media_volume_down = Уменьшить громкость

commands_key_media_volume_up = Увеличение громкости

commands_key_model_move_down = Модель: двигаться вниз

commands_key_model_move_left = Модель: двигаться влево

commands_key_model_move_right = Модель: двигаться вправо

commands_key_model_move_up = Модель: двигаться вверх

commands_key_model_turn_down = Модель: выключить

commands_key_model_turn_left = Модель: повернуть налево

commands_key_model_turn_right = Модель: поверните направо

commands_key_model_turn_up = Модель: поднимись

commands_key_offer_next = Далее из того, что предлагает поле

commands_key_offer_previous = Предыдущее из того, что предлагает поле

commands_key_open_named = Откройте файл с именем

commands_key_pick = Выбрать или снять

commands_key_pick_advance = Выберите или отмените выбор, затем перейдите к следующему

commands_key_player_back = Игрок: назад на пять секунд

commands_key_player_forward = Игрок: вперед на пять секунд

commands_key_player_fullscreen = Плеер: полноэкранный

commands_key_player_mute = Игрок: отключить или включить звук

commands_key_player_next = Плеер: следующий трек

commands_key_player_previous = Плеер: предыдущий трек

commands_key_player_volume_down = Плеер: уменьшить громкость

commands_key_player_volume_up = Плеер: увеличить громкость

commands_key_preview_down = Предварительный просмотр: прокрутите вниз

commands_key_preview_left = Предварительный просмотр: прокрутка влево или предыдущая страница или изображение

commands_key_preview_next_track = Предварительный просмотр: следующий трек

commands_key_preview_previous_track = Предварительный просмотр: предыдущий трек

commands_key_preview_right = Предварительный просмотр: прокрутка вправо или следующая страница или изображение

commands_key_preview_up = Предварительный просмотр: прокрутите вверх

commands_key_record_down = Переместить запись вниз

commands_key_record_up = Переместить запись вверх

commands_key_review_next = Следующий выбор

commands_key_review_previous = Предыдущий выбор

commands_key_search_contents = Искать содержимое…

commands_key_search_everywhere = Искать везде

commands_key_settings_page_next = Следующая страница

commands_key_settings_page_previous = Предыдущая страница

commands_key_sidebar_down = Перейти к месту ниже

commands_key_sidebar_first = Перейти на первое место

commands_key_sidebar_last = Перейти в последнее место

commands_key_sidebar_left = Перейдите в соответствующую группу или сверните группу

commands_key_sidebar_menu = Откройте его меню

commands_key_sidebar_move_down = Переместить его вниз

commands_key_sidebar_move_up = Переместите это вверх

commands_key_sidebar_open = Откройте место или сверните группу

commands_key_sidebar_remove = Удалить или скрыть его

commands_key_sidebar_rename = Переименуйте его

commands_key_sidebar_right = Развернуть группу, или зайти в нее

commands_key_sidebar_tab = Открыть место в новой вкладке

commands_key_sidebar_up = Перейти к месту выше

commands_key_submenu_back = Выход из подменю

commands_key_submenu_change_value = Измените значение в подменю

commands_key_submenu_first = Сначала в подменю

commands_key_submenu_last = Последний в подменю

commands_key_submenu_next = Далее в подменю

commands_key_submenu_next_value = Следующее значение в подменю

commands_key_submenu_open = Открыть подменю

commands_key_submenu_previous = Предыдущий в подменю

commands_key_submenu_previous_value = Предыдущее значение в подменю

commands_key_terminal_page_down = Терминал: страница вниз

commands_key_terminal_page_up = Терминал: страница вверх

commands_key_terminal_paste_primary = Терминал: вставьте текст, выбранный последним

commands_key_view_buttons = Выберите кнопки строки: «Вид», «Вверх»

commands_key_viewer_next = Просмотр: следующий файл

commands_key_viewer_previous = Просмотр: предыдущий файл

commands_key_volume_down = Громкость: вниз

commands_key_volume_highest = Громкость: максимальная

commands_key_volume_lowest = Громкость: самая низкая

commands_key_volume_up = Громкость: вверх

commands_languages = Языки и их грамматики

commands_languages_description = Языки, для которых была найдена или добавлена ​​грамматика, по состоянию на последний раз: файлы каждого из них и их цвета, автоматические или выбранные, с тем, что можно выбрать; грамматики, объединенные из двух источников, проверяются первыми

commands_layout = Расставить окно

commands_layout_description = Куда идут разделенные панели, превью и файл архива

commands_list_move = Следующий в списке

commands_list_move_description = Перемещение по списку, в котором вы вводите текст (палитра, выбор, переход, редактор тегов, предложения адреса) или отвечаете (имена, которые найдена копия): по строкам вокруг его концов, или по странице, или до конца

commands_map_open = Карта: открыть в Картах

commands_map_open_description = Откройте место, показанное на картах рабочего стола

commands_map_pan = Карта: панорама

commands_map_pan_description = Переместить карту

commands_map_point = Карта: следующее место

commands_map_point_description = Перейти к следующему месту на карте (или предыдущему), карта центрируется по нему

commands_map_view_fit = Карта: вписывается в свои файлы

commands_map_view_fit_description = Сопоставьте вид карты с его файлами

commands_map_view_search_area = Карта: поиск фотографий и видео этого места

commands_map_view_search_area_description = Найдите фотографии и видео, снятые в указанной области

commands_map_view_spread = Карта: распределите файлы в одном месте или сгруппируйте их

commands_map_view_spread_description = Распределите файлы в одном месте или сгруппируйте их

commands_maximize_window = Развернуть окно

commands_maximize_window_description = Разверните это окно до максимума или верните ему размер, который был при максимизации

commands_media_autoplay = Игрок: играть по выбору

commands_media_autoplay_description = Воспроизвести то, что выбрано сразу

commands_media_continue = Плеер: когда трек заканчивается

commands_media_continue_description = Что воспроизводится, когда трек заканчивается: ничего, следующий или другой в случайном порядке

commands_media_control = Игрок: контроль

commands_media_control_description = Воспроизведение, пауза, поиск или установка громкости того, что воспроизводится при предварительном просмотре

commands_media_escape = Игрок: уйти

commands_media_escape_files_description = Выйдите из полноэкранного режима, иначе вернитесь к файлам

commands_media_keep_playing = Игрок: продолжайте играть во время просмотра

commands_media_keep_playing_description = Продолжайте играть, когда выделение перемещается

commands_media_pin = Плеер: закрепить или отпустить этот трек

commands_media_pin_description = Продолжайте воспроизводить то, что воспроизводится, пока движется выделение, или отпустите его

commands_media_play = Игрок: воспроизвести выбор

commands_media_play_description = Воспроизводить выбранное, не открывая предварительный просмотр: музыку в плеере внизу панели, треки, выбранные в своем порядке (треки плейлиста на своем месте, трек отдельно с папкой вокруг него); фильм в быстром просмотре

commands_media_scrub = Игрок: скраб

commands_media_scrub_description = Перетащите игровую позицию

commands_media_step = Плеер: следующий трек

commands_media_step_description = Выбор следующего или предыдущего трека

commands_menu_activate = Запустить элемент

commands_menu_close = Закрыть меню

commands_menu_collapse = Выход из подменю или предыдущее значение

commands_menu_down = Следующий элемент

commands_menu_expand = Открыть подменю или следующее значение

commands_menu_first = Первый элемент

commands_menu_last = Последний элемент

commands_menu_up = Предыдущий элемент

commands_minimize_window = Свернуть окно

commands_minimize_window_description = Скрыть это окно, пока оно не будет выбрано снова

commands_mkdir_prompt = Новая папка…

commands_mkdir_prompt_description = Запросите имя и создайте папку в показанной папке

commands_model_pan = Модель: двигаться

commands_model_pan_description = Переместите вид показанной 3D-модели шагами вправо (dx) и вниз (dy)

commands_model_perspective = Модель: перспектива

commands_model_perspective_description = Рисуйте 3D-модели в перспективе, ближайшие части крупнее или нет

commands_model_smooth = Модель: плавная штриховка

commands_model_smooth_description = Плавно затеняйте лица 3D-моделей или сделайте каждое лицо плоским

commands_model_turn = Модель: поворот

commands_model_turn_description = Обойдите показанную 3D-модель шагами вправо (dx) и вниз (dy)

commands_models_list = Модели, не используемые

commands_models_list_description = Модели на этом компьютере, которые не использует ни один плагин, не используют, в разделе «Настройки» > AI перечисляют их: идентификатор каждой, имя, что она делает, ее размер в байтах и ​​в какой папке она находится (`place`: собственная, система или пакет). Модель, которую использует включенный плагин, находится в собственной строке этого плагина

commands_models_remove = Удалить модель

commands_models_remove_description = Удалите модель из папки данных Skwir по ее идентификатору `packs.list` или из собственного списка настроек плагина › AI перечисляет ее; плагин, использующий его, первым отпускает его. Никогда не указывается модель системы или установленного пакета, а также ни один из них не загружается

commands_move_other = Перейти на другую панель

commands_move_other_description = Переместите выделение туда, что отображается на другой панели

commands_new_file_prompt = Новый файл…

commands_new_file_prompt_description = Запросите имя и создайте пустой файл (папку для имени, заканчивающегося на /)

commands_note = Примечание

commands_note_description = Закройте затег к книге или перейдите туда, где она находится

commands_omnibox_complete = Полный

commands_omnibox_complete_description = Заполните то, что введено в поле адреса: частью, которой являются общие имена, в противном случае — выделенным предложением; завершенная папка затем отображается в списке

commands_omnibox_forget = Забудьте о предложении

commands_omnibox_forget_description = Забудьте о недавнем поиске, выделенном в предложениях поля адреса

commands_omnibox_scopes = Где искать

commands_omnibox_scopes_description = Перечислите области, в которых слова поля адреса могут выполнять поиск, или закройте список

commands_omnibox_submit = Идти

commands_omnibox_submit_description = Запустите предложение адреса, выполните поиск в домашней папке или откройте файл, который он называет

commands_open_url = Открыть адрес

commands_open_url_description = Откройте адрес (http, https, mailto) с помощью настольного приложения

commands_palette = Палитра команд

commands_palette_description = Найдите команду и запустите ее

commands_parents_menu = Папки выше…

commands_parents_menu_description = Перечислите папки над первой дорожкой, начиная с корня вниз

commands_peek = Пик

commands_peek_close = Закрыть обзор

commands_peek_close_description = Закрыть большой предварительный просмотр

commands_peek_description = Посмотрите на файл под курсором в большом предварительном просмотре, который закроется, когда он запустится снова или когда его удерживаемая клавиша будет отпущена

commands_peek_header = Заголовок в Peek и средстве просмотра файлов

commands_peek_header_description = Показать или скрыть заголовок просмотра и средства просмотра файлов с кнопками, которые он содержит

commands_plan_cancel = Хватит тренироваться

commands_plan_cancel_description = Отпустить разрабатываемый план относительно того, что было задано (Побег, пока он есть): его ответ забыт, и то, что ждало, продолжается

commands_player = Игрок

commands_player_description = спросить, что играет, закрепленный плеер или превью, что говорит `request`: `play`, `pause`, `play_pause`, `next`, `previous`, `stop`, `seek_by` несколько секунд…

commands_player_volume = Плеер: громкость

commands_player_volume_description = Изменение громкости закрепленного плеера

commands_preview_close = Предварительный просмотр: закрыть

commands_preview_close_description = Закройте просмотр или скройте предварительный просмотр на боковой панели

commands_preview_contents = Предварительный просмотр: содержание

commands_preview_contents_description = Показать или скрыть содержимое: заголовки документа, структурированного предварительного просмотра

commands_preview_copy = Предварительный просмотр: копировать

commands_preview_copy_description = Скопируйте выделенный текст, иначе то, что выделено (блок), иначе отображается весь предварительный просмотр

commands_preview_copy_path = Предварительный просмотр: копировать путь

commands_preview_copy_path_description = Скопируйте путь к показанному файлу

commands_preview_find = Предварительный просмотр: найти текст

commands_preview_find_close = Предварительный просмотр: закрыть поиск

commands_preview_find_close_description = Закрыть поле поиска предварительного просмотра

commands_preview_find_description = Найдите текст в том, что показывает предварительный просмотр

commands_preview_fullscreen = Предварительный просмотр: полноэкранный

commands_preview_fullscreen_description = Показать превью на весь экран (картинку, страницы, текст, фильм) или оставить его

commands_preview_goto = Предварительный просмотр: перейти на страницу или главу…

commands_preview_goto_description = Введите страницу для отображения или главу книги

commands_preview_header = Заголовок над предварительным просмотром

commands_preview_header_description = Показать или скрыть значок, имя, тип, размер, дату, рейтинг и теги файла над панелью предварительного просмотра

commands_preview_invoke = Предварительный просмотр: запускайте то, что показано

commands_preview_invoke_description = Запускаем `command` с файлом, который показывает превью, страницей, на которой он находится (`page`) и тем, что в ней выделено (`selection`), добавленным в его `args`: что там запускает пункты плагина меню превью и его клавиши

commands_preview_match = Предварительный просмотр: следующее совпадение поиска

commands_preview_match_description = Перейти к следующему или предыдущему совпадению того, что ищет находка

commands_preview_menu = Меню предварительного просмотра

commands_preview_menu_description = Открыть или закрыть одно из меню предварительного просмотра

commands_preview_open_external = Предварительный просмотр: открыть снаружи

commands_preview_open_external_description = Откройте файл, показанный в настольном приложении

commands_preview_page = Предварительный просмотр: следующая страница

commands_preview_page_description = Перейти на страницу, раздел или главу вперед или назад

commands_preview_scroll = Предварительный просмотр: прокрутите

commands_preview_scroll_description = Переместите то, что показано на предварительном просмотре, на шаг вверх, вниз или в сторону; где поместится, Влево и Вправо переход на страницу или раздел до или после, а на весь экран к картинке

commands_preview_seek = Предварительный просмотр: искать

commands_preview_seek_description = Перейти на несколько секунд вперед или назад к тому, что воспроизводится

commands_preview_select_all = Предварительный просмотр: выбрать все

commands_preview_select_all_description = Выделите весь текст, который показывает предварительный просмотр

commands_preview_zoom = Предварительный просмотр: увеличить

commands_preview_zoom_description = Увеличьте или уменьшите масштаб того, что отображается в предварительном просмотре (изображение, страница, карта, модель), или увеличьте или уменьшите текст того, что он читает (книга, документ)

commands_printed_pages = Напечатанные номера страниц

commands_printed_pages_description = Подсчитайте страницы книги как напечатанные, там, где они указаны

commands_properties = Характеристики

commands_properties_count = Свойства: подсчитать, какие папки содержат

commands_properties_count_description = Подсчитайте размер, занимаемое пространство, файлы и папки того, что показывает Свойства (выбор с несколькими выбранными), или прекратите подсчет с помощью `stop`

commands_properties_description = Показать или скрыть свойства выделенного фрагмента (или отображаемой папки) на боковой панели, поверх предварительного просмотра или отдельно; панель остается, пока отображается предварительный просмотр

commands_properties_fold = Свойства: свернуть группу

commands_properties_fold_description = С этого момента сверните одну из групп свойств по ее ключу (`Checksums`, `Volume`…) или разверните ее для каждого элемента

commands_quick_filters = Переключить быстрые фильтры

commands_quick_filters_description = Показывать быстрые фильтры над файлами активной панели, где бы они ни находились: их виды, годы и теги, количество файлов в каждом, возможность фильтровать панель до тех пор, пока она не будет снята

commands_quit = Покидать

commands_quit_description = Выйти, завершить работу, выполняемую без окна, или остановить ее

commands_reader_continuous = Документ: переключить непрерывную прокрутку

commands_reader_continuous_description = Прокручивать страницы документа по одной или по одной

commands_reader_drag = Документ: перетащите переключатель для перемещения страницы

commands_reader_drag_description = Перетащите текст страницы, чтобы переместить страницу или выделить текст

commands_reader_link = Документ: перейдите по ссылке

commands_reader_link_description = Перейдите по одной из ссылок на странице

commands_reader_page = Документ: перейти на страницу

commands_reader_page_cancel = Документ: оставьте поле страницы

commands_reader_page_cancel_description = Оставьте поле страницы как было

commands_reader_page_description = Показать страницу документа

commands_reader_page_submit = Документ: показать напечатанную страницу

commands_reader_page_submit_description = Показать набранную страницу

commands_reader_pointer = Документ: указатель

commands_reader_pointer_description = Нажмите, перетащите или отпустите на странице документа

commands_reader_search = Документ: поиск

commands_reader_search_description = Найдите в документе содержимое поля поиска

commands_rename_bulk_case = Изменить регистр

commands_rename_bulk_case_description = выбрать следующий случай. Переименование нескольких дает имена, возвращаясь к первому после последнего; с помощью `delta` переместите указанное количество случаев вперед, остановившись на первом или последнем

commands_rename_bulk_next = Следующее поле

commands_rename_bulk_next_description = Перейти к следующему полю Переименовать несколько

commands_rename_bulk_prev = Предыдущее поле

commands_rename_bulk_prev_description = Перейти к предыдущему полю Переименовать несколько

commands_rename_bulk_prompt = Переименуйте несколько…

commands_rename_bulk_prompt_description = Переименуйте выбранные элементы вместе

commands_rename_prompt = Переименовать…

commands_rename_prompt_description = Переименуйте выбранный элемент или место боковой панели так, как его переименовывает его местоположение

commands_restart = Перезапуск

commands_restart_description = Выйдите и запустите Skwir снова, его окна и вкладки как есть: после обновления, что его завершает. Не во время выполнения операций

commands_reveal = Показать в папке

commands_reveal_description = Показать файл в его папке, в строке его предварительного просмотра

commands_review_apply = Применить план

commands_review_apply_description = Применить рассматриваемый план

commands_review_cancel = Отменить план

commands_review_cancel_description = Отменить план, который находится на рассмотрении

commands_review_choose = Следующий выбор

commands_review_choose_description = В именах найдена копия, ход или ссылка: следующий выбор строки, на которой находится клавиатура, или предыдущий с отрицательной дельтой

commands_review_name = Назовите то, что хранится

commands_review_name_description = В именах найдена копия, перемещение или ссылка: введите имя, строка, в которой находится клавиатура, сохраняет то, что находится под ним, рядом с тем, что там есть

commands_review_toggle = Оставьте или пропустите этот шаг

commands_review_toggle_description = При просмотре плана, шаги которого отмечены пометками: сохранить или исключить шаг, на котором находится клавиатура; Применить применяет сохраненные шаги

commands_review_unsure_toggle = Оставьте или исключите неуверенное

commands_review_unsure_toggle_description = При проверке плана, шаги которого имеют отметки: исключите каждый шаг, в котором его создатель менее уверен, чем порог плана, или сохраните их все, если ни один из них не будет сохранен; на кнопке обзора написано, что она делает

commands_search = Поиск…

commands_search_chip = Поиск в меню таблетки

commands_search_chip_description = Открыть или закрыть меню поисковой таблетки

commands_search_description = найти указанную папку и ее подпапки из поля адреса, начиная с `text`, где он указан; что там набрано ищется под папкой

commands_select_group = Выберите группу

commands_select_group_description = выбрать записи группы, которую панель отображает под своим заголовком (ADR-130): группа `group`, отсчитывается от первого заголовка от 0, иначе курсора; с `add`, рядом с выбранным. Щелчок по заголовку и его меню. Выберите эти, запустите его

commands_settings = Настройки…

commands_settings_adjust = Изменить значение

commands_settings_close = Закрыть настройки

commands_settings_description = Откройте настройки, настройку или страницу

commands_settings_enter = На страницу

commands_settings_exclusion = Ключ страницы исключений

commands_settings_exclusion_description = Ключ в списке на странице «Исключения»: просмотрите категории и их папки, сверните одну из них, поверните переключатель или установите флажок, удалите добавленную папку, откройте меню папки

commands_settings_exclusion_item = Пункт меню страницы исключений

commands_settings_exclusion_item_description = Что делает меню строки страницы «Исключения»: дублировать, редактировать, перемещать, сбрасывать или удалять папку; переименуйте или удалите одну из ваших категорий или добавьте в нее папку

commands_settings_key = Клавиша страницы клавиатуры

commands_settings_key_description = Клавиша в списке действий на странице «Клавиатура»: просмотр действий и их клавиш, изменение, добавление или удаление одного из них

commands_settings_move = Переместить запись

commands_settings_next = Следующий контроль

commands_settings_page = Следующая страница

commands_settings_prev = Предыдущий контроль

commands_settings_search = Настройки поиска

commands_shortcuts = Ярлыки

commands_shortcuts_description = Перечислите клавиши того места, где находится клавиатура

commands_sidebar_key = Клавиша боковой панели

commands_sidebar_key_description = Клавиша на боковой панели: ходить, открывать, перемещать, переименовывать или удалять ее места

commands_sidebar_place = Организовать место на боковой панели

commands_sidebar_place_description = Переместить, переименовать, показать или скрыть место, предлагаемое на боковой панели

commands_sidebar_section = Организовать группу боковой панели

commands_sidebar_section_description = Переместить, показать, скрыть или сбросить группы боковой панели

commands_slideshow = Предварительный просмотр: слайд-шоу

commands_slideshow_description = Воспроизведение изображений панели одно за другим на весь экран, начиная с показанного, или приостановите воспроизведение

commands_slideshow_pace = Слайд-шоу: темп

commands_slideshow_pace_description = Как долго в слайд-шоу показывается каждое изображение, в секундах

commands_split = Разделить панель

commands_split_description = Разделите окно на две панели или объедините их

commands_subfolder_menu = Папки внутри…

commands_subfolder_menu_description = Перечислите папки или места внутри одного из маршрутов

commands_suggest = Адресные предложения

commands_suggest_description = Что предлагает поле адреса для `text`: его строки, каждая со своим разделом, заголовком, подробностями и вызовом Enter, а также интервалы, с помощью которых рисуется текст

commands_tag_editor_apply = Применить теги

commands_tag_editor_apply_description = Применить то, что изменил редактор тегов

commands_tags_prompt = Теги…

commands_tags_prompt_description = Отредактируйте теги выделенного фрагмента или файлов с именем

commands_terminal = Переключить терминал

commands_terminal_clear = Терминал: очистить историю

commands_terminal_clear_description = Забудьте о строках, прокручивающихся над экраном терминала

commands_terminal_copy = Терминал: копировать

commands_terminal_copy_description = Скопируйте выбор терминала

commands_terminal_description = Показать или скрыть терминал

commands_terminal_escape = Терминал: Побег

commands_terminal_escape_description = Прекратите маркировать ссылки терминала или отправьте Escape запущенной там программе

commands_terminal_links = Терминал: перейдите по ссылке…

commands_terminal_links_description = Пометьте ссылки терминала для клавиатуры

commands_terminal_menu = Терминал: меню

commands_terminal_menu_description = Откройте меню терминала: скопируйте, вставьте его ссылки

commands_terminal_page = Терминал: прокрутите

commands_terminal_page_description = Прокручивать терминал по страницам

commands_terminal_paste = Терминал: вставить

commands_terminal_paste_description = Вставляем в терминал

commands_terminal_paths = Терминал: введите пути выделения

commands_terminal_paths_description = Введите пути к выбранным файлам в командной строке терминала, указанные для его оболочки

commands_terminal_select_all = Терминал: выбрать все

commands_terminal_select_all_description = Выберите все, что терминал показывает и сохраняет

commands_text_continuous = Непрерывная прокрутка текста

commands_text_continuous_description = Читайте книгу, документ или сообщение как один прокручиваемый столбец или по экрану за раз

commands_text_size = Размер текста

commands_text_size_description = Напишите часть окна больше или меньше, шаг за шагом или обратно на 100%: вид файла по умолчанию, в противном случае интерфейс, чтение или код, как это делают его настройки

commands_timeline = Хронология

commands_timeline_bucket = Полосы временной шкалы

commands_timeline_bucket_description = Что считает каждая полоса временной шкалы: день, неделя, месяц или год, а на панели отображается то, что она показывает: по умолчанию лучшее, что показывает каждую дату

commands_timeline_cursor = Таймлайн: пойти в бар

commands_timeline_cursor_description = Переместите панель клавиатуры временной шкалы или расширьте выбранные панели

commands_timeline_date = Таймлайн: в какое время

commands_timeline_date_description = Подсчитайте файлы на временной шкале по времени их изменения, создания, последнего открытия или съемки (часы для изображения или видео)

commands_timeline_description = Показать или скрыть временную шкалу под файлами активной панели, где бы она ни находилась: при их изменении полоса для каждого периода, нажатая полоса показывает только свои файлы

commands_timeline_list = Временная шкала: список выбранных баров

commands_timeline_list_description = Показать файлы выбранных полос временной шкалы

commands_timeline_measure = Временная шкала: файлы или размер

commands_timeline_measure_description = Сделайте полосы временной шкалы такими же высокими, как количество файлов или их размер

commands_timeline_pan = Временная шкала: двигайтесь дальше

commands_timeline_pan_description = Показывать более ранние или поздние полосы временной шкалы, если их слишком много для отображения одновременно

commands_timeline_subtree = Хронология: папки внутри

commands_timeline_subtree_description = Посчитайте файлы папок внутри тоже

commands_toggle_folders = Переключить дерево папок

commands_toggle_folders_description = Показать или скрыть дерево папок на боковой панели или выбрать, где оно будет разворачиваться: под каждым местом или в отдельном разделе

commands_toggle_preview = Переключить предварительный просмотр

commands_toggle_preview_description = Показать или скрыть предварительный просмотр на боковой панели; панель остается, пока отображаются свойства

commands_toggle_sidebar = Переключить боковую панель

commands_toggle_sidebar_description = Показать или скрыть боковую панель

commands_toolbar_activate = Нажмите кнопку

commands_toolbar_activate_description = Нажмите кнопку с клавиатурой

commands_toolbar_close = Закрыть меню

commands_toolbar_close_description = Закрыть открытое меню панели инструментов

commands_toolbar_first = Первый ряд

commands_toolbar_first_description = Отведите клавиатуру в первый ряд открытого меню

commands_toolbar_last = Последняя строка

commands_toolbar_last_description = Подведите клавиатуру к последней строке открытого меню

commands_toolbar_menu = Меню панели инструментов

commands_toolbar_menu_description = Открытие или закрытие «Дополнительно», меню «Вид», кнопок выбора вида, фона представления «Карта» или «Еще» закрепленного игрока (вид: more, view_options, view_buttons, map_backgrounds, player)

commands_toolbar_next = Следующая кнопка

commands_toolbar_next_description = Отдать клавиатуру следующей кнопке

commands_toolbar_prev = Предыдущая кнопка

commands_toolbar_prev_description = Отдать клавиатуру предыдущей кнопке

commands_toolbar_submenu = Меню предварительного просмотра: подменю

commands_toolbar_submenu_description = открыть подменю «Дополнительно» предварительного просмотра или меню «Вид» рядом с его строкой (`open` или `here`: то, в строке которого есть клавиатура), вернитесь к его строке (`back`), переместите клавиатуру по ее строкам (`step`, `end`) или выберите значение до (`value` -1), после (1) или следующего раунда (0) строка настройки

commands_type_end = Перестаньте печатать, чтобы найти

commands_type_end_description = Отпустите то, что было введено в списке файлов, чтобы найти файл по его имени: его метка уходит, а следующий символ начинает новое имя

commands_undo_history = Отменить историю

commands_undo_history_description = Откройте или закройте историю того, что можно вернуть при отмене, над надписью «Отменить» в нижнем колонтитуле. Каждое действие там имеет свою собственную Отмену, а отмененное - свое Повторное действие, которое возвращает его назад только тогда, когда ничего не было сделано после того, как оно коснулось того, что оно сделало; иначе история называет совершившееся действие и предлагает отменить его с последующими (ADR-079, 13)

commands_up_button = Показать кнопку «Вверх»

commands_up_button_description = Показывать «Вверх» после «Назад» и «Вперед» в каждой строке панели или оставьте его в виде следа и нажмите Alt+Вверх

commands_usage_mode = Карта использования показывает

commands_usage_mode_description = Размер блоков карты использования зависит от комнаты или файлов, которые они содержат, или раскрашивается в зависимости от времени их изменения или типа их файлов

commands_usage_refresh = Измерьте еще раз

commands_usage_refresh_description = Еще раз измерьте то, что показывает представление «Использование»

commands_view = Показать вид

commands_view_button = Показать или скрыть кнопку представления

commands_view_button_description = Добавьте для просмотра кнопку рядом с адресом или уберите ее; показанный вид сохраняет свою кнопку, пока отображается

commands_view_buttons_reset = Кнопки просмотра по умолчанию

commands_view_buttons_reset_description = Дайте кнопку представлениям, которые отображают файлы в виде списка (список, сетка, столбцы) и ничего другого

commands_view_buttons_shown = Показать кнопки просмотра

commands_view_buttons_shown_description = Показывать кнопки представлений рядом с адресом или одну кнопку для них, показанное представление, которая открывает меню «Вид»

commands_view_description = Показать файлы панели в представлении

commands_viewer_reveal = Шоу в Skwir

commands_viewer_reveal_description = Откройте папку с файлом, который отображается в окне просмотра в Skwir, выбранный файл

commands_viewer_step = Просмотр: следующий файл

commands_viewer_step_description = В окне средства просмотра покажите следующий или предыдущий файл в папке или в файлах, которые ему были предоставлены

commands_volume_step = Объем: шаг

commands_volume_step_description = Увеличить громкость проигрывателя, всплывающее окно громкости которого открыто

commands_wrap_lines = Перенос линий

commands_wrap_lines_description = Перенесите длинные строки текста на панель или позвольте им идти вбок

commands_zoom = Увеличить

commands_zoom_description = Размер изображения (плитки, строки, масштаб карты): внутрь, наружу или назад

count_files = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }

count_folders = {
    $count ->
    [one] Папка { $count }
    [few] { $count } папки
    [many] { $count } папок
   *[other] Папки { $count }
    }

count_items = {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

deleting_already_gone = Уже ушел

deleting_at_least_empty_folders = По меньшей мере {
    $folders ->
    [one] { $folders } пустая папка
    [few] { $folders } пустые папки
    [many] { $folders } пустых папок
   *[other] { $folders } пустые папки
    }

deleting_at_least_files = По крайней мере { $size } в {
    $files ->
    [one] Файл { $files }
    [few] { $files } файла
    [many] { $files } файлов
   *[other] { $files } файлы
    }

deleting_at_least_files_folders = По крайней мере { $size } в {
    $files ->
    [one] Файл { $files }
    [few] { $files } файла
    [many] { $files } файлов
   *[other] { $files } файлы
    } и {
    $folders ->
    [one] Папка { $folders }
    [few] { $folders } папки
    [many] { $folders } папок
   *[other] Папки { $folders }
    }

deleting_counting = Подсчет…

deleting_counting_so_far = Считаю… { $size } пока

deleting_deleted_with = {
    $count ->
    [one] Удалено вместе с ним:
    [few] Удалено вместе с ним:
    [many] Удалено вместе с ним:
   *[other] Удалено вместе с ним:
    }
        { $paths }

deleting_empty_folders = {
    $folders ->
    [one] { $folders } пустая папка
    [few] { $folders } пустые папки
    [many] { $folders } пустых папок
   *[other] { $folders } пустые папки
    }

deleting_files = { $size } в {
    $files ->
    [one] Файл { $files }
    [few] { $files } файла
    [many] { $files } файлов
   *[other] { $files } файлы
    }

deleting_files_folders = { $size } в {
    $files ->
    [one] Файл { $files }
    [few] { $files } файла
    [many] { $files } файлов
   *[other] { $files } файлы
    } и {
    $folders ->
    [one] Папка { $folders }
    [few] { $folders } папки
    [many] { $folders } папок
   *[other] Папки { $folders }
    }

deleting_folder = папка

deleting_folder_at_least = хотя бы { $size } · {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }

deleting_folder_counting = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }…

deleting_folder_empty = пустой

deleting_folder_holds = { $size } · {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }

deleting_from_trash = {
    $count ->
    [one] Удалить элемент { $count } из корзины навсегда? Это невозможно отменить.
    [few] Удалить { $count } объекта из корзины навсегда? Это невозможно отменить.
    [many] Удалить { $count } объектов из корзины навсегда? Это невозможно отменить.
   *[other] Удалить элементы { $count } из корзины навсегда? Это невозможно отменить.
    }

deleting_in_folder = В { $folder }

deleting_in_trash = В корзине

deleting_in_trash_from = В хлам, от { $folder }

deleting_items = {
    $count ->
    [one] Удалить элемент { $count } навсегда? Это невозможно отменить.
    [few] Удалить { $count } объекта навсегда? Это невозможно отменить.
    [many] Удалить { $count } объектов навсегда? Это невозможно отменить.
   *[other] Удалить элементы { $count } навсегда? Это невозможно отменить.
    }

deleting_kept = {
    $count ->
    [one] Удалить элемент { $count }? Это идет к { $trash }; Skwir не может вернуть его обратно.
    [few] Удалить { $count } объекта? Они идут на { $trash }; Skwir не может вернуть их обратно.
    [many] Удалить { $count } элементов? Они идут на { $trash }; Skwir не может вернуть их обратно.
   *[other] Удалить элементы { $count }? Они идут на { $trash }; Skwir не может вернуть их обратно.
    }

deleting_kept_one = Удалить { $name }? Это идет к { $trash }; Skwir не может вернуть его обратно.

deleting_link = связь

deleting_list = Что удалено

deleting_not_there = не там

deleting_noted = { $asked } { $then }.

deleting_one = Удалить { $name } навсегда? Это невозможно отменить.

deleting_said_and = { $said }, { $fact }

deleting_said_with = {
    $count ->
    [one] удалил вместе с ним: { $names }
    [few] удалил вместе с ним: { $names }
    [many] удалил вместе с ним: { $names }
   *[other] удалил вместе с ним: { $names }
    }

deleting_size = { $size }

deleting_summary = { $place } · { $held }

deleting_with_metadata = + метаданные

dnd_cancel = Отмена

dnd_cannot_drop_here = Сюда нельзя сбрасывать файлы

dnd_copy_dragged = {
    $count ->
    [1] Копировать { $name }
   *[other] Копирование элементов { $count }
    }

dnd_copy_here = Скопируйте сюда

dnd_dropped_gone = Выпавшие элементы больше не существуют

dnd_link_dragged = {
    $count ->
    [1] Ссылка { $name }
   *[other] Связать элементы { $count }
    }

dnd_link_here = Ссылка здесь

dnd_move_dragged = {
    $count ->
    [1] Переместить { $name }
   *[other] Переместить элементы { $count }
    }

dnd_move_here = Переместить сюда

dnd_no_other_pane = Другой панели нет: сначала разделите окно

dnd_not_copied_to_trash = Файлы нельзя скопировать в корзину: вместо этого переместите их туда

dnd_promise_not_written = То, что выпало, не было записано в { $folder }: { $error }

dock_fullscreen = Полноэкранный

dock_more = Более

dock_mute = Немой

dock_next = Следующий трек

dock_play_pause = Воспроизведение / пауза

dock_play_pause_space = Воспроизведение/пауза · Пробел

dock_player_said = Закрепленный игрок: { $track }

dock_position = { $position } / { $duration }

dock_previous = Предыдущий трек

dock_reveal = Показать этот трек

dock_stop = Остановись и отпусти

dock_unmute = Включить звук

drafts_notice = Этот перевод является черновым, еще не полностью проверенным.

drafts_use_english = Используйте английский

exclusions_add = Добавлять…

exclusions_add_answer = Добавлять

exclusions_add_title = Добавить исключение

exclusions_added = Добавлен { $folder } в { $category }

exclusions_already = Уже в списке, в { $category }: Покажи именно его, а не второй.

exclusions_asking_title = Разрешить агентам читать эти файлы и папки?

exclusions_asking_why = Агент, управляющий Skwir, внешним плагином Skwir и моделью, может затем перечислить их и прочитать, что они содержат.

exclusions_badge_absent = Не на этом компьютере

exclusions_badge_changed = Измененный

exclusions_badge_moved = Переехал сюда

exclusions_badge_yours = Добавлено вами

exclusions_beside_placeholder = Груз.toml, *.csproj

exclusions_cancel = Отмена

exclusions_category_about = Его исключения действительны для каждой роли, для которой вы их отметьте; его переключатели выключают их все одновременно.

exclusions_category_deleted = Удалена категория { $category }: ее исключения вернулись

exclusions_category_made = Сделал категорию { $category }

exclusions_category_name = Имя

exclusions_category_placeholder = Работа, Виртуальные машины

exclusions_category_renamed = Категория { $old } переименована в { $new }

exclusions_category_taken = Категория { $category } уже есть

exclusions_category_unnamed = Категории нужно имя

exclusions_changed_only = Измененный

exclusions_choose = Выбирать

exclusions_choose_folder = Выбрать папку…

exclusions_copied = Скопировано { $folder }

exclusions_copied_builtin = Скопировано { $folder }: копия доступна для редактирования, копия Skwir не отмечена

exclusions_create = Создавать

exclusions_draft_beside = Скажите, какой файл или папка находится рядом: Cargo.toml, *.csproj

exclusions_draft_beside_path = Рядом с файлом укажите имя (цель), а не путь

exclusions_draft_holding = Скажите, какой файл находится в папке:.nosearch, CACHEDIR.TAG

exclusions_draft_pattern = Скажите, что он называет: имя, путь от ~ или /, glob или регулярное выражение:…

exclusions_edit_title = Изменить исключение

exclusions_edited = Изменен { $folder }

exclusions_empty_category = Здесь пока ничего нет: «Добавить…» добавляет сюда исключение или «Перейти к» из меню строки

exclusions_empty_found = Ни одно из исключений не показано

exclusions_empty_here = На этом компьютере нет ничего, что он называет

exclusions_excluded_from = Исключено из

exclusions_exposure_more = Агенты смогут больше читать { $first }, { $second } и { $more }.

exclusions_exposure_one = Агенты смогут читать { $folder }.

exclusions_exposure_two = Агенты смогут читать { $first } и { $second }.

exclusions_field_beside = Только рядом

exclusions_field_category = Категория

exclusions_field_holding = Холдинг

exclusions_field_name = Имя

exclusions_field_pattern = Имя или путь

exclusions_field_what = Что это такое

exclusions_filter_label = Фильтровать исключения

exclusions_filter_placeholder = Фильтровать по имени, пути или тому, что это такое

exclusions_fold = Складывать

exclusions_found = {
    $count ->
    [1] Одно исключение соответствует { $query }.
   *[other] Исключения { $count } соответствуют { $query }
    }

exclusions_heading_count = {
    $kept ->
    [one] { $kept } из { $total } исключен
    [few] { $kept } из { $total } исключены
    [many] { $kept } из { $total } исключены
   *[other] { $kept } из { $total } исключен
    }

exclusions_heading_count_found = {
    $shown ->
    [one] { $shown } найден
    [few] { $shown } найдено
    [many] { $shown } найдено
   *[other] { $shown } найден
    } из { $total } · {
    $kept ->
    [one] { $kept } исключен
    [few] { $kept } исключено
    [many] { $kept } исключено
   *[other] { $kept } исключен
    }

exclusions_heading_count_here = { $shown } здесь из { $total } · {
    $kept ->
    [one] { $kept } исключен
    [few] { $kept } исключено
    [many] { $kept } исключено
   *[other] { $kept } исключен
    }

exclusions_heading_said = { $name }, {
    $kept ->
    [one] { $kept } из { $total } {
                  $role ->
                  [searches] исключено из поиска и тегов
                  [agents] исключен из числа агентов
                 *[index] исключен из индекса
                  }
    [few] { $kept } из { $total } {
                  $role ->
                  [searches] исключено из поиска и тегов
                  [agents] исключен из числа агентов
                 *[index] исключен из индекса
                  }
    [many] { $kept } из { $total } {
                   $role ->
                   [searches] исключено из поиска и тегов
                   [agents] исключен из числа агентов
                  *[index] исключен из индекса
                   }
   *[other] { $kept } из { $total } {
                    $role ->
                    [searches] исключено из поиска и тегов
                    [agents] исключен из числа агентов
                   *[index] исключен из индекса
                    }
    }{
    $narrowed ->
    [here], { $shown } здесь
    [found], {
                    $shown ->
                    [one] { $shown } найден
                    [few] { $shown } найдено
                    [many] { $shown } найдено
                   *[other] { $shown } найден
                    }
   *[all] {""}
    }{
    $folded ->
    [yes], сложенный
   *[no] {""}
    }

exclusions_hint_add = Enter добавляет его, {
    $role ->
    [searches] исключено из поиска и тегов
    [agents] исключен из числа агентов
   *[index] исключен из индекса
    }

exclusions_hint_save = Enter сохраняет его

exclusions_hint_show = Enter показывает его в списке

exclusions_holding = держу { $file }

exclusions_holding_placeholder = .nosearch, CACHEDIR.TAG

exclusions_index = Что не учитывается при поиске и что на них отвечает: {
    $count ->
    [one] Исключение { $count }
    [few] { $count } исключения
    [many] { $count } исключений
   *[other] Исключения { $count }
    }. Ваши секреты не попадают в индексы, которые может сообщить Skwir.

exclusions_index_open = Исключения…

exclusions_keep_private = Сохранить конфиденциальность

exclusions_kind_beside = Имя рядом с файлом

exclusions_kind_holding = Папки, содержащие файл

exclusions_kind_pattern = Имя или путь

exclusions_kinds_named = Что он называет

exclusions_let_agents_read = Пусть агенты читают

exclusions_line_off = {
    $role ->
    [searches] Не исключен из поиска и тегов: категория отключена
    [agents] Не исключен из агентов: категория отключена
   *[index] Не исключен из индекса: категория отключена
    }

exclusions_line_off_under = { $off } · { $under }

exclusions_line_under = { $what } · { $meaning }

exclusions_list_named = {
    $role ->
    [searches] Исключения, исключенные из результатов поиска и тегов
    [agents] Исключения, исключенные из агентов
   *[index] Исключения, исключенные из индекса
    }

exclusions_looking = Ищем эти файлы и папки на этом компьютере…

exclusions_means = Означает { $means }.

exclusions_means_here = Имеется в виду { $means } на этом компьютере.

exclusions_means_not_here = Значит { $means }, не на этом компе.

exclusions_menu_add_here = Добавьте сюда исключение…

exclusions_menu_delete = Удалить

exclusions_menu_duplicate = Дублировать

exclusions_menu_edit = Редактировать…

exclusions_menu_remove = Удалять

exclusions_menu_rename = Переименовать…

exclusions_menu_reset = Перезагрузить

exclusions_more = Более

exclusions_more_tooltip = Дополнительно (клавиша меню)

exclusions_mounted_kernel = файловые системы ядра

exclusions_move_to = Перейти к

exclusions_moved = { $folder } перемещён в { $category }

exclusions_names_both = Файлы и папки

exclusions_names_files = Файлы

exclusions_names_folders = Папки

exclusions_names_named = Исключает

exclusions_never_removed = Собственные исключения Skwir не отмечены и никогда не удаляются

exclusions_new_category = Новая категория…

exclusions_new_category_title = Новая категория

exclusions_none_changed = Вы не изменили ни одно из исключений Skwir и пока не добавили ни одного.

exclusions_none_here = Никаких исключений здесь нет.

exclusions_none_match = Ни одно исключение не соответствует { $filter }.

exclusions_only_here = Только на этом компьютере

exclusions_page = Исключения

exclusions_path_and_all = { $path } и все, что в нем есть

exclusions_pattern_placeholder = ~/VM, node_modules, cmake-build-*, регулярное выражение:…

exclusions_privacy = Чего никогда не видят агенты, плагины со стороны Skwir и модели: {
    $count ->
    [one] Исключение { $count }
    [few] { $count } исключения
    [many] { $count } исключений
   *[other] Исключения { $count }
    }, Секреты Skwir и ваши.

exclusions_privacy_open = Исключения…

exclusions_removed = Удален { $folder }

exclusions_rename = Переименовать

exclusions_rename_category_title = Переименовать категорию

exclusions_reset = { $folder } вернулся в том виде, в котором его поставляет Skwir

exclusions_reset_tooltip = Сброс: обратно в том виде, в каком Skwir его отправил

exclusions_role_agents = Агенты

exclusions_role_index = Индекс

exclusions_role_searches = Поиски и теги

exclusions_save = Сохранять

exclusions_show_it = Покажи это

exclusions_show_them = Покажи им

exclusions_switch_named = { $category } {
    $role ->
    [searches] исключено из поиска и тегов
    [agents] исключен из числа агентов
   *[index] исключен из индекса
    }

exclusions_switched_off = { $category }: больше нет {
    $role ->
    [searches] исключено из поиска и тегов
    [agents] исключен из числа агентов
   *[index] исключен из индекса
    }

exclusions_switched_on = { $category }: {
    $role ->
    [searches] исключено из поиска и тегов
    [agents] исключен из числа агентов
   *[index] исключен из индекса
    }

exclusions_ticked = { $folder } — это {
    $role ->
    [searches] исключено из поиска и тегов
    [agents] исключен из числа агентов
   *[index] исключен из индекса
    }

exclusions_ticked_off = Отмечен { $folder }; его категория отключена для {
    $role ->
    [searches] поиск и теги
    [agents] агенты
   *[index] индекс
    }

exclusions_unfold = Развернуть

exclusions_unreadable = {
    $count ->
    [one] Не применяется, так как не читается: { $problems }
    [few] Не применяются, так как их невозможно прочитать: { $problems }.
    [many] Не применяются, так как их невозможно прочитать: { $problems }.
   *[other] Не применяются, так как их невозможно прочитать: { $problems }.
    }

exclusions_unreadable_others = {
    $count ->
    [one] { $count } подробнее
    [few] еще { $count }
    [many] еще { $count }
   *[other] { $count } подробнее
    }

exclusions_unticked = { $folder } больше нет {
    $role ->
    [searches] исключено из поиска и тегов
    [agents] исключен из числа агентов
   *[index] исключен из индекса
    }

exclusions_unticked_off = Галочка снята с { $folder }; его категория отключена для {
    $role ->
    [searches] поиск и теги
    [agents] агенты
   *[index] индекс
    }

exclusions_what_placeholder = Виртуальные машины

finishing_about = Отделка

finishing_about_asks = Откройте Skwir, чтобы ответить

finishing_about_paused = { $what }: пауза

finishing_about_stopped = { $title }: остановлено

finishing_about_waiting = Ожидание своей очереди

finishing_about_waits_for_server = Жду свой сервер

finishing_actions = {
    $count ->
    [one] { $count } операция
    [few] { $count } операции
    [many] { $count } операций
   *[other] { $count } операции
    }

finishing_title = Отделка

finishing_title_asks = Операция требует ответа

finishing_title_count = Отделка {
    $count ->
    [one] { $count } операция
    [few] { $count } операции
    [many] { $count } операций
   *[other] { $count } операции
    }

finishing_title_stopped = Операция остановлена

finishing_title_waits_for_server = Ожидание сервера

fonts_system = системный шрифт

form_back = Назад

form_cancel = Отмена

form_choices = Выбор

form_choose = Выбирать…

form_fewer_options = Меньше вариантов

form_folders = Папки

form_icon_archive = Архив

form_icon_bookmark = Закладка

form_icon_calendar = Календарь

form_icon_code = Код

form_icon_comment = Комментарий

form_icon_copy = Копировать

form_icon_crop = Обрезать

form_icon_cube = 3D модель

form_icon_cut = Резать

form_icon_document = Документ

form_icon_external = Открыто в другом месте

form_icon_eye = Вид

form_icon_file_plus = Новый файл

form_icon_filter = Фильтр

form_icon_folder = Папка

form_icon_folder_plus = Новая папка

form_icon_globe = Интернет

form_icon_grid = Сетка

form_icon_history = История

form_icon_home = Дом

form_icon_image = Картина

form_icon_info = Информация

form_icon_keyboard = Клавиатура

form_icon_layers = Слои

form_icon_link = Связь

form_icon_lock = Замок

form_icon_mail = Почта

form_icon_map = Карта

form_icon_move = Двигаться

form_icon_music = Музыка

form_icon_network = Сеть

form_icon_none = Нет значка

form_icon_open = Открыть

form_icon_paste = Вставить

form_icon_pin = Приколоть

form_icon_play = Играть

form_icon_plugin = Плагин

form_icon_power = Власть

form_icon_printer = Принтер

form_icon_reading = Чтение

form_icon_refresh = Обновить

form_icon_rename = Переименовать

form_icon_search = Поиск

form_icon_settings = Настройки

form_icon_shelf = Полка

form_icon_shuffle = Перетасовать

form_icon_sliders = Регулировать

form_icon_sort = Сортировать

form_icon_star = Звезда

form_icon_tag = Ярлык

form_icon_terminal = Терминал

form_icon_trash = Корзина

form_icon_usage = Использование диска

form_icon_video = Видео

form_icon_volume = Звук

form_icon_warning = Предупреждение

form_icons = Иконки

form_icons_filter = Значки фильтров

form_icons_filter_label = Фильтровать значки

form_icons_own = Skwir

form_icons_theme = Рабочий стол

form_keys = Enter для подтверждения, Escape для отмены

form_more_options = Дополнительные параметры ({ $count })

form_nothing_matches = Ничего не соответствует

form_pair_add = Добавлять

form_pair_name = Имя

form_pair_name_of = { $field }: имя

form_pair_remove = Удалять

form_pair_value = Ценить

form_pair_value_of = { $field }: значение

form_required = { $field } *

form_rows_shown = { $first }–{ $last } из { $count }: стрелки движутся дальше

form_save_in_folder = Сохранено в папке { $folder } под названием { $name }

form_save_named = Назван { $name }

form_save_no_folder = Нет папки { $path }

form_save_refused = { $name } невозможно сохранить: { $why }

form_save_there_already = { $name } уже есть: при сохранении спрашивает, заменить ли его

form_save_whole_path = Введите полный путь к папке сверху или из ~

form_secret_forget = Забывать

form_secret_kept = Сохранено: введите другой, чтобы заменить его

form_secret_not_set = Не установлено

form_suggestions = Предложения

form_type_to_filter = Введите фильтр

form_unfold_folders = Папки

form_waiting_keys = Побег, чтобы отменить

format_dimensions = { $width } × { $height }

format_facts = { $first } · { $then }

format_left_few_seconds = осталось несколько секунд

format_left_hours = о { $hours } h осталось

format_left_hours_minutes = о { $hours } h { $minutes } min осталось

format_left_minutes = около { $minutes } мин осталось

format_left_more_than_a_day = осталось больше суток

format_left_seconds = о { $seconds } s осталось

format_number = { $count }

format_speed = { $size }/с

format_today = Сегодня { $time }

format_took_hours = { $hours } h

format_took_hours_minutes = { $hours } h { $minutes } min

format_took_minutes = { $minutes } min

format_took_minutes_seconds = { $minutes } min { $seconds } s

format_took_seconds = { $seconds } s

format_weekday_time = { $weekday } { $time }

format_yesterday = Вчера { $time }

fullscreen_controls = Элементы управления

fullscreen_kept_on = Показ фильма или слайд-шоу

fullscreen_slideshow_ended = Слайд-шоу закончилось на последней картинке

fullscreen_slideshow_pictures = Слайд-шоу показывает фотографии

glyphs_missing = Ни один из установленных шрифтов не содержит здесь букв какого-либо текста, поэтому они отображаются в виде прямоугольников. Установите { $font }, чтобы прочитать их: руководство Skwir называет свой пакет в каждой системе.

glyphs_missing_letter = Ни один из установленных шрифтов не содержит здесь букв какого-либо текста (первая — { $letter }), поэтому они отображаются в виде прямоугольников. Установите шрифт, в котором они есть: руководство Skwir называет пакеты Noto в каждой системе.

grid_caption_accessed_description = Под каждым именем в сетке, когда оно было прочитано в последний раз, так как оно сохраняется в системе.

grid_caption_accessed_title = Последний доступ под именами

grid_caption_created_description = Под каждым именем в сетке, когда оно было сделано, где его хранит система.

grid_caption_created_title = Создание под именами

grid_caption_deleted_description = Под каждым именем в сетке, когда его положили в корзину, там указаны файлы корзины.

grid_caption_deleted_title = Удаление по именам

grid_caption_dimensions_description = Под каждым именем в сетке указан размер картинки в пикселях, где ее считывает плагин.

grid_caption_dimensions_title = Размеры под названиями

grid_caption_duration_description = Под каждым именем в сетке указано, как долго длится звук или фильм, где плагин его считывает.

grid_caption_duration_title = Продолжительность под именами

grid_caption_folder_description = Под каждым именем в сетке указана папка, в которой он находится, где указаны файлы из множества папок: поиск, тег, полка, Последние.

grid_caption_folder_title = Папка под именами

grid_caption_kind_description = Под каждым именем в сетке указано, какой это файл, например «Изображение» или «Документ».

grid_caption_kind_title = Вид под именами

grid_caption_modified_description = Под каждым именем в сетке указывается дата его последнего изменения.

grid_caption_modified_title = Модификация под названиями

grid_caption_owner_description = Под каждым именем в сетке указано, кому оно принадлежит.

grid_caption_owner_title = Владелец под именами

grid_caption_rating_description = Под каждым именем в сетке указаны звезды, где хранятся его записи.

grid_caption_rating_title = Рейтинг под именами

grid_caption_size_description = Под каждым именем в сетке указывается размер файла или количество файлов, вмещаемых в данном месте.

grid_caption_size_title = Размер под названиями

grid_caption_tags_description = Под каждым именем в сетке строка его тегов, сколько поместится, затем точки.

grid_caption_tags_more = Картина тогда предоставлена ​​сама себе.

grid_caption_tags_title = Теги под именами

grid_caption_taken_description = Под каждым именем в сетке, когда была сделана фотография или фильм, по часам его камеры, где плагин это считывает.

grid_caption_taken_title = Когда взяты под имена

grid_caption_type_description = Под каждым именем в сетке указан тип каждого файла, например PDF-документ.

grid_caption_type_title = Введите под именами

grid_caption_vcs_description = Под каждым именем в таблице указано, что Git говорит о нем в репозитории: изменено, поставлено на хранение, новое, конфликтует или игнорируется.

grid_caption_vcs_title = Состояние Git под именами

history_being_put_back = Ставят обратно…

history_being_undone = Быть отмененным…

history_empty = Пока ничего нельзя отменить

history_go_to = Перейти на { $title }

history_held_done = Сначала отмените { $title }: это коснулось того, что это сделало

history_held_for_good = { $title } воспользовался тем, что это сделало, навсегда

history_held_running = { $title } работает и касается того, что это сделало

history_held_undone = Сначала переделайте { $title }: это коснулось того, что это сделало

history_held_waiting = { $title } ждет своей очереди и прикасается к тому, что это сделало

history_name = Отменить историю

history_never = Невозможно отменить

history_no_longer = Больше нет в истории

history_nothing_to_undo = Ничего нельзя отменить

history_once_ended = Заберут обратно, как только оно закончится

history_redo = Повторить

history_row_heard_state = { $title }, { $state }

history_row_heard_state_why = { $title }, { $state }, { $why }

history_row_heard_why = { $title }, { $why }

history_state_running = бег

history_state_undone = отменено

history_state_waiting = ожидающий

history_undo = Отменить

history_undo_footer = Отменить

history_undo_tip = Отменить { $title }

history_undo_tip_once = Отменить { $title } (как только оно закончится)

history_undo_with = {
    $count ->
    [1] Отменить оба
   *[other] Отмените действие с помощью { $count } после него.
    }

history_undone_already = Уже отменено

history_view_copy_hash = Копировать хеш

history_view_copy_short_hash = Скопировать короткий хэш

history_view_copy_summary = Копировать сводку

history_view_ref_current = { $name } (проверено)

history_view_ref_remote = { $name } (удаленный)

history_view_ref_tag = тег { $name }

history_view_refs = { $names }

history_view_the_hash = хеш коммита

history_view_the_short_hash = короткий хеш коммита

history_view_the_summary = резюме коммита

history_with_keys = { $tip } ({ $keys })

icons_badge_pause = Пауза

icons_badge_paused_tip = Приостановлено · нажмите, чтобы воспроизвести

icons_badge_play = Играть

icons_badge_playing_tip = Играем · нажмите, чтобы поставить на паузу

icons_plays_paused = остановился

icons_plays_playing = играя

icons_too_large = Значок превышает лимит предварительного просмотра { $size }

inspector_cell_said = { $column }: { $cell }

inspector_chapter_refused = Введите номер главы от 1 до { $last }

inspector_choose_commit = Выберите коммит, чтобы открыть его меню

inspector_collapse_all = Свернуть все

inspector_expand_all = Развернуть все

inspector_find = Находить…

inspector_find_hex = Текст или шестнадцатеричный код: 00 ff 7a

inspector_find_hint = Войдите в следующий матч

inspector_full_width = Полная ширина

inspector_go_to_chapter = Перейти к главе

inspector_hex_row = { $cells }

inspector_history_heading = { $names } · { $day }

inspector_history_names = { $names }

inspector_jump = Перейти к смещению байта

inspector_lines = {
    $count ->
    [one] Линия { $count }
    [few] { $count } строки
    [many] { $count } строк
   *[other] Строки { $count }
    }

inspector_lines_so_far = {
    $count ->
    [one] Линия { $count }
    [few] { $count } строки
    [many] { $count } строк
   *[other] Строки { $count }
    }…

inspector_next_page = Следующая страница · ]

inspector_next_page_name = Следующая страница

inspector_next_section = Следующий раздел · ]

inspector_next_section_name = Следующий раздел

inspector_no_earlier_match = Ранее совпадений в этой главе нет

inspector_no_label = Ни одна ссылка не имеет такого ярлыка

inspector_no_link = Нет ссылки

inspector_no_match = В этом разделе нет совпадений

inspector_no_menu = Ничто в поле зрения не имеет меню

inspector_no_menu_label = Ничто не имеет такого ярлыка

inspector_page_printed_refused = Введите номер страницы, напечатанной в книге, от { $first } до { $last }

inspector_picture_copy = Копировать изображение

inspector_picture_copy_source = Копировать источник

inspector_picture_open = Открыть в одиночку

inspector_picture_save_png = Сохранить как PNG

inspector_picture_save_svg = Сохранить как SVG

inspector_picture_show_diagram = Показать диаграмму

inspector_picture_show_source = Показать источник

inspector_previous_page = Предыдущая страница · [

inspector_previous_page_name = Предыдущая страница

inspector_previous_section = Предыдущий раздел · [

inspector_previous_section_name = Предыдущий раздел

inspector_text_size = Размер текста

inspector_text_size_default = Как в настройках

inspector_the_source = источник диаграммы

inspector_too_deep = Откройте сам файл, чтобы посмотреть глубже

inspector_unit_chapters = Главы

inspector_unpacked = { $size } распакован

inspector_wrap_lines = Перенос линий

keep_tabs_asked_setting = Спрашивал ли Skwir при первом выходе с несколькими открытыми вкладками, открыть их снова в следующий раз

keep_tabs_close = Закрывать

keep_tabs_close_keys = Введите, чтобы сохранить и закрыть

keep_tabs_detail = Skwir будет открывать окна и вкладки, которые вы оставляете открытыми, при каждом запуске. Вы можете изменить это в «Настройки» > «Основные» > «Автозагрузка».

keep_tabs_keep_and_close = Сохранить и закрыть

keep_tabs_keep_and_quit = Сохранить и выйти

keep_tabs_question = {
    $count ->
    [one] Придержите вкладку до следующего раза?
    [few] Сохраните две вкладки до следующего раза?
    [many] Сохраните { $count } вкладок на следующий раз?
   *[other] Сохраните вкладки { $count } до следующего раза?
    }

keep_tabs_quit = Покидать

keep_tabs_quit_keys = Войти, чтобы сохранить и выйти

keymap_anywhere = Где угодно

keymap_choose = { $title }…

keymap_conditions = { $conditions }

keymap_flag_choosing = пока окно отвечает на диалог другой программы

keymap_flag_completes = пока то, что набрано, можно завершить

keymap_flag_creates = где можно создать новые места

keymap_flag_dir = в папке

keymap_flag_drops = куда можно скинуть файлы

keymap_flag_empty = ничего не выбрано

keymap_flag_file = в файле

keymap_flag_filtered = отфильтровано по имени

keymap_flag_folder = в папке

keymap_flag_folders = в дереве папок

keymap_flag_labelling = пока ссылки помечены

keymap_flag_lists = пока его список показывает

keymap_flag_offers = пока поле предлагает ряд, который можно взять

keymap_flag_package = на упаковке

keymap_flag_place = на бирке или в другом месте

keymap_flag_planning = пока план разрабатывается

keymap_flag_reference = в поле, которое говорит, что нужно

keymap_flag_refs = где удаление оставляет файлы там, где они есть

keymap_flag_restores = в корзине

keymap_flag_search = в поиске

keymap_flag_selection = с выбором

keymap_flag_single = выбран один элемент

keymap_flag_split = разделенный вид

keymap_flag_sweep = выбор при движении курсора

keymap_flag_typing = пока набирается имя, чтобы найти файл

keymap_go_home = Зайдите в свою домашнюю папку

keymap_go_to = Перейти на { $folder }

keymap_key_alt = Альтернативный вариант

keymap_key_backspace = Backspace

keymap_key_ctrl = Ctrl

keymap_key_delete = Удалить

keymap_key_end = Конец

keymap_key_enter = Входить

keymap_key_escape = Esc

keymap_key_fn = Фн

keymap_key_function = F{ $number }

keymap_key_home = Дом

keymap_key_insert = Вставлять

keymap_key_menu = Меню

keymap_key_page_down = Страница вниз

keymap_key_page_up = Страница вверх

keymap_key_shift = Сдвиг

keymap_key_space = Космос

keymap_key_super = Супер

keymap_key_tab = Вкладка

keymap_not = не { $condition }

keymap_place_about = О Skwir

keymap_place_activity = Активность

keymap_place_address = Адресная строка

keymap_place_bulk = Массовое переименование

keymap_place_bulk_case = Массовое переименование

keymap_place_choose = Выбор из списка

keymap_place_chooser = Диалог другой программы

keymap_place_confirm = Диалоги подтверждения

keymap_place_form = Формы

keymap_place_fullscreen = Предварительный просмотр на весь экран

keymap_place_image = Предварительный просмотр изображения

keymap_place_inspector = Структурированные превью

keymap_place_map = Предварительный просмотр карты

keymap_place_media = Медиаплеер

keymap_place_member = Файл, показанный из архива или сообщения

keymap_place_members = Файлы архива или сообщения

keymap_place_menu = Контекстное меню

keymap_place_modal = Диалоги

keymap_place_model = Предварительный просмотр 3D-модели

keymap_place_palette = Палитра команд

keymap_place_pane = Список файлов

keymap_place_peek = Пик

keymap_place_player = Закрепленный игрок

keymap_place_preview = Документы и структурированные предварительные просмотры

keymap_place_preview_find = Предварительный поиск

keymap_place_reader = Считыватель документов

keymap_place_review = Обзор плана

keymap_place_settings = Настройки

keymap_place_shortcuts = Обзор ярлыков

keymap_place_sidebar = Боковая панель

keymap_place_slideshow = Изображение на весь экран

keymap_place_tag_editor = Редактор тегов

keymap_place_terminal = Терминал

keymap_place_text = Текст в превью

keymap_place_timeline = Хронология

keymap_place_toolbars = Панели инструментов

keymap_place_view_buttons = Кнопки просмотра

keymap_place_viewer = Просмотрщик файлов

keymap_place_volume = Объем

keymap_place_with_conditions = { $place } ({ $conditions })

keymap_places = { $places }

keymap_view = { $view } вид

keymap_views = Просмотры

keys_add_anywhere = В любом месте окна

keys_add_tip = Добавить ключи

keys_anywhere = Где угодно

keys_arg_is_a_number = { $argument } — число

keys_arg_needed = { $argument } необходим

keys_arg_unreadable = { $argument }: { $error }

keys_back_to_list = Вернуться к списку

keys_cancel = Отмена

keys_chip_conditions = { $conditions }. { $tip }

keys_chip_default = Нажмите, чтобы изменить или удалить.

keys_chip_hidden = Больше не запускает: ваш ярлык занял эти клавиши. Нажмите, чтобы восстановить.

keys_chip_yours = Ваш. Нажмите, чтобы изменить или удалить.

keys_choose_first = Выберите, какие клавиши будут запускаться первыми

keys_edit_as_records = Редактировать как записи

keys_esc_is_a_key = Esc здесь также является клавишей: «Отмена» осуществляется одним щелчком мыши.

keys_filter = Фильтровать по действию или ключам

keys_find = Найти по ключам

keys_find_clear = Прозрачный

keys_found_place = Клавиатура: { $place }

keys_free = Освободите эти ключи

keys_heading_add = Новые ключи для { $action } · { $place }

keys_heading_change = { $keys } для { $action } · { $place }

keys_heading_find = найти действие ключа

keys_heading_reset = Вернуться к ключам Skwir для { $action } · { $place }

keys_heading_restore = { $keys } больше не работает { $action } · { $place }

keys_inside = Клавиши внутри диалогов и меню ({ $count })

keys_needs_a_key = { $action } нужен ключ: сначала дайте ему другой

keys_needs_a_key_in = { $action } нужен ключ в { $place }: сначала дайте ему другой

keys_new_another = Другая команда

keys_new_arguments = Его аргументы

keys_new_cancel = Отмена

keys_new_keys = Ключи

keys_new_optional = необязательный

keys_new_press = Нажимайте клавиши…

keys_new_runs = Что управляют ключами

keys_new_save = Сохранять

keys_new_shortcut = Новый ярлык…

keys_new_where = Где они работают

keys_no_action_matches = Ни одно действие не соответствует { $filter }.

keys_no_changed_matches = Ни один из измененных вами ключей не соответствует { $filter }.

keys_no_shortcut_matches = Ни один ярлык не соответствует { $filter }.

keys_none_changed = Вы еще не меняли ни одного ключа.

keys_none_has_keys = Ни одно действие не имеет этих клавиш.

keys_not_kept = Эти ключи нельзя хранить

keys_note_besides = { $keys } по-прежнему использует { $action } в { $place }.

keys_note_deeper = В { $place } { $keys } по-прежнему работает { $action }: на первом месте стоят собственные ключи места.

keys_note_deeper_many = {
    $count ->
   *[other] { $keys } по-прежнему выполняет то же самое, что и в местах { $count }, которые сами его связывают ({ $some }): на первом месте стоят собственные ключи места.
    }

keys_note_deeper_more = {
    $count ->
    [one] { $count } подробнее
    [few] еще { $count }
    [many] еще { $count }
   *[other] { $count } подробнее
    }

keys_note_elsewhere = В другом месте { $keys } по-прежнему использует { $action }.

keys_note_fields = В текстовом поле { $keys } по-прежнему печатает: поле сохраняет свои символы.

keys_note_has = Здесь уже есть { $keys }.

keys_note_lost = { $keys } также прекращает работу { $action } ({ $place }).

keys_note_replaces = { $keys } теперь запускает { $action } ({ $place }): ваш там его заменяет.

keys_note_typing = Буква, привязанная к списку файлов, перестает вводить там имя, чтобы перейти к ней; / затем находит имя.

keys_note_waiting = Ваш { $action } ожидает от { $keys } своего плагина: как только он вернется, запустится более поздний из двух.

keys_note_waiting_goes = Ваш { $action }, ожидающий от { $keys } своего плагина, идет: ваш берет эти ключи туда.

keys_press_again = Нажмите еще раз

keys_press_first = Сначала нажмите клавиши

keys_press_next = затем следующий ключ…

keys_press_prompt = Нажимайте клавиши…

keys_press_to_find = Нажимайте клавиши, чтобы найти…

keys_remove = Удалить эти ключи

keys_reset_detail = Его ключи возвращаются к Skwir, а ваши ярлыки, которые их использовали, исчезают.

keys_reset_save = Вернемся к ключам Skwir

keys_reset_tip = Вернемся к ключам Skwir

keys_restore = Восстановить

keys_restore_freed = Вы освободили эти ключи. Восстановление возвращает их.

keys_restore_hider = Ваш ярлык для { $action } взял эти ключи. Восстановление удаляет его.

keys_save = Сохранять

keys_search_commands = Команды поиска

keys_show_all = Все действия

keys_show_changed = Изменено тобой

keys_show_changed_count = Изменено вами ({ $count })

keys_show_keyed = С ключами

keys_then_another = Затем еще один ключ

keys_type_placeholder = ctrl-shift-n или g h для одной клавиши за другой

keys_type_them = Введите их

keys_waiting = {
    $count ->
    [1] Один из ваших ярлыков ждет отключенного плагина: он возвращается с ним.
   *[other] { $count } ваших ярлыков ждут отключенных плагинов: они возвращаются с ними.
    }

keys_without_keys = Без ключей

layout_close_left = Закрыть левую панель

layout_close_lower = Закройте нижнюю панель

layout_close_right = Закройте правую панель

layout_close_upper = Закройте верхнюю панель

layout_not_member = { $value } не место для предварительного просмотра файла в архиве

layout_not_panes = { $value } — это не способ упорядочить панели

layout_not_preview = { $value } не место для превью

layout_split_rows = Разделение панелей одна над другой

layout_split_side = Разделить панели рядом

links_inside_folder = { $path } — это папка { $container }

links_inside_missing = { $container } не содержит { $path }

links_inside_out = Эта ссылка ведет из { $container }

links_inside_unlisted = Эта ссылка называет файл внутри { $container }, файлы которого здесь не указаны, чтобы следовать за ним

links_no_anchor = У { $file } нет { $anchor }

links_no_file = Эта ссылка не называет файл

links_not_there = { $name } там нет

links_nowhere = Эта ссылка никуда не ведет, мы можем открыть

links_only_addresses = Отсюда открываются только веб-ссылки и почтовые ссылки

links_open_failed = Не удалось открыть ссылку: { $error }

links_to_page = Страница { $page }

list_column_accessed_description = Покажите, когда каждый элемент был прочитан в последний раз, поскольку система сохраняет его.

list_column_created_description = Покажите, когда был изготовлен каждый элемент, где система его хранит.

list_column_deleted_description = Показывать, когда каждый файл был помещен в корзину, где перечислены файлы корзины.

list_column_dimensions_description = Показывать размер изображений в пикселях, где плагин их считывает.

list_column_duration_description = Покажите, как долго сохраняются звуки и фильмы, где плагин их считывает.

list_column_folder_description = Показать папку, в которой находится каждый файл, где перечислены файлы из множества папок: поиск, тег, полка, Последние.

list_column_folder_more = Это последняя колонна, которая уступает дорогу.

list_column_kind_description = Покажите, какой тип файла представляет собой каждый из них, например изображение или документ.

list_column_modified_description = Показывать, когда последний раз менялся каждый элемент.

list_column_owner_description = Покажите, кому принадлежит каждый элемент.

list_column_rating_description = Покажите звездочками каждый файл, в котором хранятся его записи.

list_column_rating_more = Это первая колонна, уступившая место в узком окне.

list_column_size_description = Показать размер файлов.

list_column_taken_description = Показывать, когда были сняты фотографии и фильмы, по часам их камеры, где плагин считывает их.

list_column_type_description = Покажите тип каждого файла, например PDF-документ.

list_column_vcs_description = Покажите, что Git говорит о каждом файле в репозитории: измененном, проиндексированном, новом, конфликтующем или игнорируемом, а также о папке, что он содержит.

list_header_ascending = { $label } ▲

list_header_descending = { $label } ▼

list_type_place = Место

loading_cancel = Отмена

loading_cancel_back = Перестань открывать и вернись назад

loading_cancel_home = Прекратите открывать его и перейдите в домашнюю папку

loading_disconnect = Отключить

loading_disconnect_tip = Отпустите сервер, как это делает Eject на боковой панели

loading_go_back = Возвращаться

loading_go_back_tip = Назад

loading_go_home = Иди домой

loading_go_home_tip = Перейти в домашнюю папку

loading_location = Загрузка местоположения…

loading_location_read = Загрузка местоположения… {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

loading_not_answering = { $name } не отвечает…

loading_opening = Открытие { $place }…

loading_partly_failed = Некоторые места в этом месте не удалось прочитать: { $error }

loading_searching = Идет поиск…

map_background = Фон карты

map_file_tiles_failed = Не удалось прочитать фрагменты карты этого файла: { $error }

map_holds = { $holds }

map_holds_areas = {
    $count ->
    [one] { $count } область
    [few] { $count } зоны
    [many] { $count } областей
   *[other] { $count } области
    }

map_holds_lines = {
    $count ->
    [one] Линия { $count }
    [few] { $count } строки
    [many] { $count } строк
   *[other] Строки { $count }
    }

map_holds_nothing = Ничего с позицией

map_holds_places = {
    $count ->
    [one] { $count } место
    [few] { $count } места
    [many] { $count } мест
   *[other] { $count } мест
    }

map_manage_backgrounds = Управление фоном…

map_manage_backgrounds_tip = Управление фоном

map_no_streets = На этом фоне карты не рисуются улицы; другой может показать их

map_open_external = Открыть в Картах

map_open_failed = Ни одно приложение не открывает местоположения на карте: { $error }

map_point_end = Конец

map_point_of = { $name }, { $index } из { $count }

map_point_picture = Картина

map_point_place = Место

map_point_said = { $point }, { $at }

map_point_start = Начинать

map_point_stop = Останавливаться

map_point_track = Отслеживать

map_said = Карта: { $name }

map_said_holds = { $holds }. PageDown и PageUp перемещаются с места на место, стрелки перемещают карту, клавиши масштабирования масштабируют ее, Ctrl+0 снова приближает ее

map_tiles_failed = Не удалось загрузить фрагменты карты: { $error }

map_tiles_not_a_picture = плитка - это не картина

map_view_area = Эта область

map_view_area_tip = Найдите изображения и видео в этой папке и ее подпапках, сделанные в показанной области

map_view_figure = Карта

map_view_figure_said = { $said }. PageDown и PageUp перемещаются с места на место

map_view_fit = Подгоните карту к файлам · Главная

map_view_gather = Сгруппируйте файлы в одном месте снова в подсчет

map_view_nothing = Ничто здесь не говорит о том, где это находится

map_view_nothing_detail = Ни одно изображение или трек этого места не имеет местоположения. Снимки сохраняют одну, когда камера знала, где она находится.

map_view_placed = {
    $placed ->
    [one] Файл { $placed } размещен
    [few] { $placed } файла размещены
    [many] { $placed } файлов размещено
   *[other] Файлы { $placed } размещены
    }

map_view_placed_without = {
    $placed ->
    [one] Файл { $placed } размещен
    [few] { $placed } файла размещены
    [many] { $placed } файлов размещено
   *[other] Файлы { $placed } размещены
    } · { $without } без позиции

map_view_placing = Размещение… {
    $placed ->
    [one] Файл { $placed } размещен
    [few] { $placed } файла размещены
    [many] { $placed } файлов размещено
   *[other] Файлы { $placed } размещены
    } · {
    $looked ->
    [one] { $looked } из { $candidates } посмотрел
    [few] { $looked } из { $candidates } посмотрел
    [many] { $looked } из { $candidates } посмотрел
   *[other] { $looked } из { $candidates } посмотрел
    }

map_view_search_subfolders = Поиск в подпапках

map_view_spread = Разложите файлы в одном месте вокруг него, в том порядке, в котором они были взяты

map_view_subfolders = Подпапки

map_view_subfolders_tip = Также показывать картинки и треки подпапок

media_audio_tracks = Аудио

media_autoplay = Играть на выбор

media_continue_tip = Когда трек заканчивается: { $mode }

media_continue_title = Когда трек заканчивается

media_keep_playing = Продолжайте играть во время просмотра

media_mute = Немой

media_muted = Без звука

media_next_track = Следующий трек

media_play_pause = Воспроизведение / пауза

media_position = Позиция

media_position_of = { $position } из { $duration }

media_previous_track = Предыдущий трек

media_speed = Скорость воспроизведения

media_speed_value = { $speed }×

media_subtitles = Субтитры

media_subtitles_off = Выключенный

media_unmute = Включить звук

media_volume = Объем

media_volume_level = Объем · { $percent }%

media_volume_muted = Громкость · отключен звук

media_volume_percent = { $percent }%

menu_close_tab = Закрыть вкладку

menu_copied_link = адрес ссылки

menu_copied_path = путь

menu_copy_link = Скопировать адрес ссылки

menu_copy_path = Копировать путь

menu_field_copy = Копировать

menu_field_cut = Резать

menu_field_delete = Удалить

menu_field_paste = Вставить

menu_field_redo = Повторить

menu_field_select_all = Выбрать все

menu_field_undo = Отменить

menu_follow_link = Перейти по ссылке

menu_follow_link_tab = Перейти по ссылке в новой вкладке

menu_follow_link_to = Перейдите по ссылке на { $target }

menu_group_fold = Складывать

menu_group_fold_others = Сложите остальные

menu_group_only = Показать только эти

menu_group_select = Выберите эти

menu_group_unfold = Развернуть

menu_group_unfold_all = Развернуть все

menu_hide_properties = Скрыть свойства

menu_name = Контекстное меню

menu_new_tab = Новая вкладка

menu_place_down = Вниз

menu_place_eject = Извлечь

menu_place_hide = Скрыть с боковой панели

menu_place_open = Открыть

menu_place_open_tab = Открыть в новой вкладке

menu_place_open_window = Открыть в новом окне

menu_place_remove = Удалить с боковой панели

menu_place_rename = Переименовать…

menu_place_up = Двигаться вверх

menu_preview_copy = Копировать

menu_preview_find = Находить…

menu_preview_select_all = Выбрать все

menu_properties = Характеристики

menu_reopen_tab = Открыть закрытую вкладку снова

menu_reset_widths = Сбросить ширину

menu_restore = Восстановить

menu_tab_to_window = Перейти в новое окно

menu_terminal_clear = Очистить историю

menu_terminal_copy = Копировать

menu_terminal_paste = Вставить

menu_terminal_select_all = Выбрать все

model_loading = Загрузка…

model_perspective = Перспектива

model_said = 3D модель: { $name }

model_said_holds = {
    $count ->
    [one] Треугольник { $count }
    [few] { $count } треугольника
    [many] { $count } треугольников
   *[other] Треугольники { $count }
    }. Стрелки поворачивают его, Shift и стрелки перемещают его, клавиши масштабирования увеличивают масштаб, Ctrl+0 показывает его в открытом виде

model_smooth = Плавное затенение

model_too_large = Слишком большой для рисования этим графическим процессором

model_unreadable = Модель не читается

nav_menu_more = {
    $count ->
    [one] { $count } ещё: открой
    [few] еще { $count }: открой
    [many] еще { $count }: открой
   *[other] { $count } ещё: открой
    }

nav_menu_nothing_inside = Ничего внутри

nav_menu_unreadable = Не удалось прочитать { $name }: { $error }

note_popover_go = Перейти к заметке

omnibox_as_you_type = Когда вы вводите

omnibox_as_you_type_of = При вводе: { $shown } из {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

omnibox_depth_below = Эта папка и ее подпапки

omnibox_depth_below_label = И подпапки

omnibox_depth_chosen = { $depth }, выбрано

omnibox_depth_here = Только эта папка

omnibox_depth_here_label = Эта папка

omnibox_enter_searches = Введите поиск

omnibox_footer_nothing = Путь (/ или ~), место или слова для фильтрации; > для команды.

omnibox_footer_nothing_keys = Путь (/ или ~), место или слова для фильтрации; { $keys } выполняет поиск ниже; > для команды.

omnibox_footer_scope = Введите туда поисковые запросы.

omnibox_footer_scoped_below = Поиск слов там и ниже; Backspace убирает область действия, @ перечисляет остальные; > для команды.

omnibox_footer_scoped_depths = Слова фильтруют то, что показано; Backspace убирает область действия, @ перечисляет остальные; > для команды.

omnibox_footer_scoped_here = Слова фильтруют эту папку; Backspace убирает область действия, @ перечисляет остальные; > для команды.

omnibox_footer_scopes = Введите туда поисковые запросы; Побег сохраняет прицел.

omnibox_footer_waits = { $waits } { $hints }

omnibox_found = {
    $count ->
    [one] { $count } найден
    [few] { $count } найдено
    [many] { $count } найдено
   *[other] { $count } найден
    }

omnibox_go_to = Перейти на { $text }

omnibox_help_command = Команда по своему названию в палитре

omnibox_help_path = Путь; Tab завершает свои имена

omnibox_help_place = Место по его адресу

omnibox_help_scope = Где искать слова: папка выше, домашняя страница, тег…

omnibox_help_words = Ищите там, где указано в прицеле; они сразу фильтруют папку

omnibox_help_words_label = слова

omnibox_hint_completes = { $keys } завершает

omnibox_hint_escape = Побег возвращается назад

omnibox_hint_files = Enter переходит к файлам

omnibox_hint_home = { $keys } выполняет поиск в домашней папке

omnibox_hint_opens = { $keys } открывает файл

omnibox_hint_searches = Введите поиск

omnibox_hint_searches_folder = { $keys } по папке ищет в ней

omnibox_hint_writes = Enter пишет это

omnibox_hint_writes_or = Введите или { $keys } напишет это

omnibox_hints = { $hints }.

omnibox_keys_completes = Введите · { $keys }

omnibox_keys_enter = Входить

omnibox_keys_forgets = Введите · { $keys } забывает об этом

omnibox_keys_opens = Введите · { $keys } откроется

omnibox_keys_searches = Введите · { $keys } ищет в нем

omnibox_keys_waits = Введите ожидание

omnibox_keys_writes = Введите · { $keys } записывает это

omnibox_no_folder = { $path } запускается из указанной папки, но папка не отображается

omnibox_no_home = Домашняя папка неизвестна

omnibox_not_there = { $name } там нет

omnibox_placeholder_filter = Отфильтруйте { $scope } или введите путь

omnibox_placeholder_filter_any = Путь, место или слова для фильтрации

omnibox_placeholder_search = Найдите { $scope } и ниже или введите путь

omnibox_placeholder_search_any = Путь, место или слова для поиска

omnibox_reading = Читаю { $folder }…

omnibox_row_named = { $title }, { $detail }

omnibox_scope_above = Папка выше

omnibox_scope_disk = Каждая папка по индексу системы, где она есть

omnibox_scope_shown = Показанная папка

omnibox_suggestions = Предложения

omnibox_token_filtering = Фильтрация { $scope }

omnibox_token_searching = Поиск { $scope } и ниже

omnibox_waits = Только поиск может определить { $what }.

omnibox_waits_keys = Только поиск { $what } может сказать: { $keys }.

omnibox_whole_disk = Весь диск

outline_close = Закрыть содержимое

outline_empty = Нет содержимого

outline_pin = Держите содержимое открытым

palette_about = О Skwir

palette_asks = { $command } · { $argument }

palette_columns_reset = Сбросить ширину столбцов

palette_command_palette = Палитра команд

palette_commands = Команды

palette_contents_pin = Предварительный просмотр: держать содержимое открытым

palette_filter = Фильтр…

palette_find = Найдите имя…

palette_find_backward = Найти имя перед курсором…

palette_find_next = Найдите следующее имя

palette_find_previous = Найдите предыдущее имя

palette_focus_address = Адресная строка фокуса

palette_focus_next_part = Фокус на следующей части окна

palette_focus_other_pane = Фокус на другой панели

palette_focus_pane = Список файлов фокуса

palette_focus_player = Фокус игрока

palette_focus_preview = Предварительный просмотр фокуса

palette_focus_sidebar = Боковая панель фокуса

palette_focus_timeline = Временная шкала фокуса

palette_full_width = Переключить чтение в полную ширину

palette_grid_fill = Переключить заполненные миниатюры

palette_history_menu = Назад: история…

palette_history_menu_forward = Вперед: история…

palette_in_submenu = { $submenu } › { $item }

palette_inspect_auto = Предварительный просмотр: презентация по умолчанию

palette_inspect_hex = Предварительный просмотр: шестнадцатеричный

palette_inspect_links = Предварительный просмотр: перейдите по ссылке…

palette_inspect_menus = Предварительный просмотр: открыть меню…

palette_inspect_source = Предварительный просмотр: исходный код/рендеринг

palette_inspect_turn = Предварительный просмотр: 3D/изображение

palette_inspect_whole = Предварительный просмотр: полный предварительный просмотр

palette_jump = Прыгай…

palette_label = Команда

palette_layout_member_auto = Файл в архиве: разместить автоматически

palette_layout_member_bottom = Файл в архиве: внизу

palette_layout_member_right = Файл в архиве: справа

palette_layout_panes_auto = Панели: расположить автоматически

palette_layout_panes_column = Стекла: одно над другим

palette_layout_panes_row = Панели: рядом

palette_layout_preview_auto = Предварительный просмотр: разместить автоматически

palette_layout_preview_bottom = Предварительный просмотр: внизу

palette_layout_preview_right = Предварительный просмотр: справа

palette_map_open = Карта: открыть в Картах

palette_map_view_fit = Карта: вписывается в свои файлы

palette_map_view_search_area = Карта: поиск фотографий и видео этого места

palette_map_view_spread = Карта: распределите файлы в одном месте или сгруппируйте их

palette_media_autoplay = Игрок: играть по выбору

palette_media_continue_next = Плеер: воспроизвести следующий трек, когда он закончится

palette_media_continue_off = Плеер: остановиться, когда трек закончится

palette_media_continue_shuffle = Игрок: перетасовать

palette_media_keep_playing = Игрок: продолжайте играть во время просмотра

palette_media_next = Плеер: следующий трек

palette_media_pin = Плеер: закрепить или отпустить этот трек

palette_media_play = Игрок: воспроизвести выбор

palette_media_previous = Плеер: предыдущий трек

palette_mkdir_prompt = Новая папка…

palette_model_perspective = Модель: перспектива

palette_model_smooth = Модель: плавная штриховка

palette_name = Палитра команд

palette_new_file_prompt = Новый файл…

palette_none = Нет соответствующей команды

palette_peek = Пик

palette_placeholder = Введите команду

palette_player_play_pause = Плеер: воспроизведение или пауза

palette_player_stop = Игрок: остановись и отпусти

palette_preview_close = Предварительный просмотр: закрыть

palette_preview_contents = Предварительный просмотр: содержание

palette_preview_copy = Предварительный просмотр: копировать

palette_preview_copy_path = Предварительный просмотр: копировать путь

palette_preview_find = Предварительный просмотр: найти текст

palette_preview_fullscreen = Предварительный просмотр: полноэкранный

palette_preview_goto = Предварительный просмотр: перейти на страницу или главу…

palette_preview_match_next = Предварительный просмотр: следующее совпадение поиска

palette_preview_match_previous = Предварительный просмотр: предыдущее совпадение поиска

palette_preview_open_external = Предварительный просмотр: открыть снаружи

palette_preview_page_next = Предварительный просмотр: следующая страница

palette_preview_page_previous = Предварительный просмотр: предыдущая страница

palette_preview_seek_back = Предварительный просмотр: назад на пять секунд

palette_preview_seek_forward = Предварительный просмотр: вперед на пять секунд

palette_preview_select_all = Предварительный просмотр: выбрать все

palette_preview_zoom_actual = Предварительный просмотр: реальный размер (100%)

palette_preview_zoom_in = Предварительный просмотр: увеличить

palette_preview_zoom_out = Предварительный просмотр: уменьшить масштаб

palette_preview_zoom_reset = Предварительный просмотр: подходит

palette_preview_zoom_width = Предварительный просмотр: по ширине

palette_properties = Переключить свойства

palette_quick_filters = Переключить быстрые фильтры

palette_quit = Покидать

palette_reader_continuous = Документ: переключить непрерывную прокрутку

palette_reader_drag = Документ: перетащите переключатель для перемещения страницы

palette_rename_bulk_prompt = Переименуйте несколько…

palette_rename_prompt = Переименовать…

palette_restart = Перезапустить Skwir

palette_search = Поиск…

palette_setting = Настройки: { $page } › { $setting }

palette_setting_in_section = Настройки: { $page } › { $section } › { $setting }

palette_settings = Настройки…

palette_settings_keyboard = Настройки: сочетания клавиш

palette_settings_plugins = Настройки: Плагины

palette_sidebar_section_reset = Боковая панель: отображайте каждую группу на своем месте

palette_slideshow = Предварительный просмотр: слайд-шоу

palette_split = Разделить панель

palette_split_other = Разделить панель в другую сторону

palette_tags_prompt = Теги…

palette_terminal = Переключить терминал

palette_terminal_clear = Терминал: очистить историю

palette_terminal_copy = Терминал: копировать

palette_terminal_links = Терминал: перейдите по ссылке…

palette_terminal_paste = Терминал: вставить

palette_terminal_paths = Терминал: введите пути выделения

palette_terminal_select_all = Терминал: выбрать все

palette_text_continuous = Предварительный просмотр: переключение непрерывной прокрутки текста

palette_text_size_files_in = Текст файлов: крупнее

palette_text_size_files_out = Текст файлов: меньше

palette_text_size_files_reset = Текст файлов: 100%

palette_timeline = Хронология

palette_toggle_folders = Переключить дерево папок

palette_toggle_preview = Переключить предварительный просмотр

palette_toggle_sidebar = Переключить боковую панель

palette_up_button = Переключить кнопку «Вверх»

palette_usage_mode_age = Использование: цвет по возрасту

palette_usage_mode_files = Использование: блоки по файлам

palette_usage_mode_size = Использование: блоки по размеру

palette_usage_mode_types = Использование: цвет по виду

palette_view_buttons_shown = Переключить кнопки просмотра

palette_wrap_lines = Предварительный просмотр: перенос строк

palette_zoom_in = Увеличить масштаб

palette_zoom_out = Уменьшить масштаб

palette_zoom_reset = Сброс масштаба

palettes_black = Черный

palettes_paper = Бумага

palettes_skwir = Skwir

palettes_slate = Шифер

pane_cursor_cannot_go = ui.cursor не может перейти к { $to }

pane_no_match = Нет совпадений

pane_typed_no_match = { $sought }: Нет совпадения

placeholder_companions = Здесь только сопутствующие файлы

placeholder_companions_detail = Они хранят заметки других файлов: папка.ts TagSpaces, файлы._ Mac, дополнительные файлы XMP. Их отображение включает параметр «Показывать сопутствующие файлы» в настройках («Теги и заметки») для каждой папки.

placeholder_denied = У вас нет разрешения на открытие этой папки

placeholder_drop = Скидывайте файлы сюда.

placeholder_drop_or_make = Перетащите сюда файлы или нажмите { $keys }, чтобы создать новую папку.

placeholder_empty = Эта папка пуста

placeholder_failed = Эту локацию не удалось открыть

placeholder_filter_empty = Здесь нет ничего { $filter }. Нажмите Enter в поле адреса, чтобы выполнить поиск и по папкам внутри.

placeholder_filtered = Скрыто фильтрами

placeholder_go_home = Иди домой

placeholder_gone = Эта папка больше не существует

placeholder_hidden = Здесь только скрытые файлы

placeholder_hidden_show = Покажите скрытые файлы, чтобы увидеть их.

placeholder_hidden_show_keys = Покажите скрытые файлы, чтобы увидеть их ({ $keys }).

placeholder_left = Эта папка больше не доступна

placeholder_lens_empty = Здесь нет ничего { $filter }. Фильтры остаются при переходе в другие папки и поиске, пока вы не удалите их по адресу.

placeholder_looking = Заглядывая в папки здесь…

placeholder_looking_detail = Папки, ведущие к { $filter }, отображаются по мере их обнаружения.

placeholder_name_empty = Ни одно имя здесь не содержит { $filter }. Нажмите Enter в поле адреса, чтобы выполнить поиск и по папкам внутри.

placeholder_nothing = Здесь ничего

placeholder_program_filtered = Здесь нет файлов для { $filter }

placeholder_program_filtered_all_detail = Программа запрашивает { $filter }. Выберите { $all } на панели, чтобы увидеть каждый файл.

placeholder_program_filtered_detail = Программа запрашивает { $filter }. Выберите «Все файлы» на панели, чтобы увидеть каждый файл.

placeholder_reading = Чтение сведений о файлах…

placeholder_reading_detail = Файлы { $filter } продолжают отображаться по мере их чтения.

placeholder_reading_files = Читая подробности о {
    $count ->
    [one] один файл
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }…

placeholder_reopen_detail = Эта папка находится на нем и снова появится здесь, как только вернется.

placeholder_retry = Попробуйте еще раз

placeholder_show_all_files = Показать все файлы

placeholder_show_companions = Показать скрытые и сопутствующие файлы

placeholder_show_everything = Показать все

placeholder_show_hidden = Показать скрытые файлы

placeholder_up = Перейти в родительскую папку

planning_cancel = Отмена

planning_working_out = { $command }: прорабатываем изменения…

player_cannot_play = Этот трек нельзя воспроизвести здесь

player_continue_next = Играть дальше

player_continue_shuffle = Перетасовать

player_continue_stop = Останавливаться

player_no_file = { $path } — это не файл для воспроизведения

player_nothing_selected = Ничего выбранного не воспроизводится

player_playlists_empty = В этих плейлистах нет треков для воспроизведения

player_stop = Остановись и отпусти

player_title_artist = { $title } · { $artist }

preview_back_five = Назад на пять секунд

preview_broken_link = Ничего не соответствует цели ссылки

preview_close = Закрыть предварительный просмотр

preview_close_find = Закрыть поиск

preview_close_member = Закрывать

preview_contents = Содержание

preview_continuous = Непрерывная прокрутка

preview_converted_gone = Конвертированный файл исчез

preview_copied_diagram = Скопировал схему как картинку

preview_copied_path = Скопирован путь

preview_copy_path = Копировать путь

preview_count_by = Считайте по

preview_diagram_name = Диаграмма { $number }

preview_diagram_said = Диаграмма

preview_drag_moves = Перетащите, чтобы переместить страницу

preview_each_picture_for = Каждая картинка для

preview_facts = { $type_name } · { $size } · { $date }

preview_facts_size_date = { $size } · { $date }

preview_facts_type_date = { $type_name } · { $date }

preview_facts_type_size = { $type_name } · { $size }

preview_find = Находить

preview_fit = Соответствовать

preview_fit_width = Подходит по ширине

preview_forward_five = Вперед на пять секунд

preview_fullscreen = Полноэкранный

preview_go_to_page = Перейти на страницу

preview_hex = Просмотреть в шестнадцатеричном виде

preview_hide_header = Скрыть заголовок

preview_invalid_image = Недопустимое изображение для предварительного просмотра

preview_invalid_picture = недействительное изображение

preview_large_file = Большой файл

preview_larger_text = Текст большего размера

preview_loading = Загрузка…

preview_loading_content = Загрузка…

preview_member_missing = Извлеченный член отсутствует

preview_member_outside = Член был записан за пределами своего каталога

preview_more = Более

preview_next_match = Следующий матч

preview_next_picture = Следующее изображение

preview_none = Нет предварительного просмотра

preview_nothing_shown = Ничего не показано

preview_nothing_shows = Ничего не показывает этот файл

preview_nothing_to_peek = не на что подглядывать

preview_number = { $number }

preview_of_total = / { $total }

preview_open_external = Открыть снаружи

preview_page_field = Страница

preview_panel = Предварительный просмотр

preview_panel_said = { $name }, { $facts }

preview_peek_fullscreen_keys = Пробел или Escape, чтобы закрыть · стрелки для перемещения · F в полноэкранном режиме

preview_peek_keys = Пробел или Escape, чтобы закрыть · стрелки для перемещения

preview_peek_player_keys = Воспроизведение/пауза по пробелу · стрелки поиска · M без звука · F полноэкранный режим · Выход

preview_peek_said = { $facts }. { $hint }

preview_picture_reader_failed = программа чтения фотографий не удалась

preview_pixels_said = { $width } × { $height } пикселей

preview_player_said = Игрок: { $name }

preview_previous_match = Предыдущий матч

preview_previous_picture = Предыдущее изображение

preview_printed_pages = Печатные страницы

preview_properties = Характеристики

preview_results = {
    $count ->
    [one] { $count } результат
    [few] { $count } результата
    [many] { $count } результатов
   *[other] { $count } результаты
    }

preview_save_diagram = Сохраните диаграмму

preview_shown_as_written = Показано так, как написано: { $error }

preview_slideshow = Слайд-шоу

preview_slideshow_pace = { $seconds } s

preview_slideshow_pause = Приостановить слайд-шоу

preview_slideshow_play = Воспроизвести слайд-шоу

preview_smaller_text = Меньший текст

preview_source = Источник

preview_source_tip = Собственный текст файла, как он написан

preview_stand_in_every = { $name } найдет каждый файл: укажите его имя

preview_stand_in_gone = Файл, который обозначает папку, исчез

preview_stand_in_path = { $name } — путь: укажите имя файла

preview_stand_in_twice = { $name } указан дважды

preview_stand_ins = Файлы показаны для папок…

preview_too_many_pixels = Слишком большой размер для предварительного просмотра ({ $width } × { $height } пикселей, более {
    $megapixels ->
    [one] { $megapixels } мегапиксель
    [few] { $megapixels } мегапикселя
    [many] { $megapixels } мегапикселей
   *[other] { $megapixels } мегапикселей
    })

preview_turn = 3D

preview_turn_tip = Модель, выполненная в 3D, или ее изображение

preview_unavailable = Предварительный просмотр недоступен

preview_video_at = { $seconds } s

preview_video_at_of = { $seconds } s / { $total } s

preview_video_still = Кадр из видео · { $width } × { $height }

preview_viewer_reveal = Шоу в Skwir

preview_volume_device = Устройство

preview_volume_filesystem = Файловая система

preview_volume_free = Бесплатно

preview_volume_free_gist = { $free } бесплатно

preview_volume_free_of = { $free } из { $total }

preview_volume_mounted_at = Установлен на

preview_volume_name = Объем

preview_volume_read_only = Только чтение

preview_volume_read_only_value = Ничто в нем не может измениться

preview_whole = Полный предварительный просмотр

preview_whole_tip = Весь этот файл, за исключением размера, который сохраняется при предварительном просмотре

preview_zoom = Увеличить и подогнать

preview_zoom_fit = Соответствовать

preview_zoom_in = Увеличить масштаб

preview_zoom_out = Уменьшить масштаб

preview_zoom_percent = { $percent }%

preview_zoom_width = Ширина

profile_distance_kilometres = { $kilometres } km

profile_distance_metres = { $metres } m

profile_length_planned = { $length } запланировано

profile_metres = { $metres } m

profile_readout = { $along } · { $altitude }

profile_readout_ground = { $along } · { $altitude } над землей

profile_readout_takeoff = { $along } · { $altitude } выше взлета

prompt_ask_needs = ui.ask нужна команда и поле

prompt_cancel = Отмена

prompt_confirm_keys = Enter для подтверждения, Escape для отмены

prompt_delete = Удалить

prompt_describe_acts = Описание ui.ask выполняется по мере ввода текста, прежде чем на него будет получен ответ: { $command } делает больше, чем просто отвечает

prompt_describe_no_command = ui.ask описывает имена без команды

prompt_describe_unknown = Имена описаний ui.ask не известны: { $command }

prompt_find = Находить

prompt_find_placeholder = Часть имени (заглавные: точный регистр)

prompt_finish_in_background = Завершить в фоновом режиме

prompt_go = Идти

prompt_keep_window = Держите окно

prompt_offset_placeholder = Смещение (десятичное или шестнадцатеричное 0x)

prompt_ok = ХОРОШО

prompt_password_placeholder = Пароль

prompt_quit_keys = Введите, чтобы закончить в фоновом режиме

prompt_remember = Помните в брелоке

prompt_replace = Заменять

prompt_stop_and_quit = Остановись и уйди

prompt_working_out = Разбираемся, что это дает…

properties_access = Доступ

properties_access_change = Изменять

properties_access_of = Доступ { $what }

properties_access_placeholder = Как это принимает chmod: 644, u+x, go-w, a=rX

properties_accessed = Доступ

properties_accessed_folder_tip = Когда он последний раз был указан в списке, насколько это отмечает система: большинство отмечают это редко или никогда, чтобы сберечь диск.

properties_accessed_tip = Когда он был прочитан в последний раз, насколько это отмечает система: большинство отмечает это редко или никогда, чтобы сберечь диск.

properties_add = Добавлять…

properties_agree = Заставьте их согласиться

properties_album = Альбом

properties_allow_running = Разрешить запуск

properties_also_inside = Также все внутри

properties_append_only = Добавить только

properties_append_only_value = Оно может только расти

properties_artist = Художник

properties_at_least = По крайней мере { $size }

properties_at_least_stopped = По крайней мере { $size }, остановлено

properties_audio_tracks = Аудиодорожки

properties_beside = Рядом

properties_beside_it = Рядом с этим

properties_by_the_drive = По дороге

properties_can_run = Может бежать

properties_change = Изменять…

properties_changed = Измененный

properties_changed_tip = Когда что-либо в нем менялось в последний раз: его содержимое или то, что о нем сказано (его имя, разрешения, владелец, теги).

properties_changes = Изменения

properties_comment = Комментарий

properties_comment_placeholder = Комментарий к этому элементу (пустое поле удаляет его)

properties_comment_save = Сохранять

properties_companion_of = { $name }

properties_companion_of_gone = { $name }, которого больше нет

properties_compressed = Сжатый

properties_contains = Содержит

properties_contains_nothing = Ничего

properties_copied = Скопировано { $what }

properties_copy_link = Копировать

properties_count = Считать

properties_count_again = Посчитай еще раз

properties_count_stop = Останавливаться

properties_created = Созданный

properties_created_tip = Когда это было сделано на этом диске: копия — это момент копирования, который может быть позже, чем «Изменено».

properties_deleted = Удалено

properties_deleted_from = Удалено из

properties_deleted_tip = Когда его выкинули в корзину, то корзина это отметил.

properties_detail_gist = { $label }: { $value }

properties_differs_in = Отличается

properties_dimensions = Размеры

properties_dimensions_value = { $width } × { $height } px

properties_downloaded_from = Скачано с

properties_downloaded_from_what = скачано с

properties_drive_read_only = Диск доступен только для чтения

properties_drives_inside = {
    $count ->
    [one] Привод { $count } установлен внутри
    [few] { $count } привода установлены внутри
    [many] { $count } приводов установлены внутри
   *[other] Диски { $count }, установленные внутри
    }

properties_drives_read_only = Диск, на котором они находятся, доступен только для чтения

properties_duration = Продолжительность

properties_edit = Редактировать…

properties_encrypted = Зашифрованный

properties_exact_size = { $size } ({
    $bytes ->
   *[other] { $bytes } байт
    })

properties_files_and_folders = {
    $files ->
    [one] Файл { $files }
    [few] { $files } файла
    [many] { $files } файлов
   *[other] { $files } файлы
    }, {
    $folders ->
    [one] Папка { $folders }
    [few] { $folders } папки
    [many] { $folders } папок
   *[other] Папки { $folders }
    }

properties_folder = Папка

properties_folders_and_files = {
    $folders ->
    [one] Папка { $folders }
    [few] { $folders } папки
    [many] { $folders } папок
   *[other] Папки { $folders }
    }, {
    $files ->
    [one] Файл { $files }
    [few] { $files } файла
    [many] { $files } файлов
   *[other] { $files } файлы
    }

properties_found_on = Найдено на

properties_found_on_what = найдено на

properties_from_plugin = от { $plugin }

properties_give_to_group = Отдайте { $what } группе

properties_group = Группа

properties_group_can = Группа может

properties_group_may = Что его группа может сделать с { $what }

properties_hard_links = Жесткие ссылки

properties_immutable = Неизменяемый

properties_immutable_value = Никто не может изменить, переименовать или удалить его

properties_in_all = Всего

properties_kept_in = Хранится в

properties_lead_comment = Комментарий: { $gist }

properties_lead_deleted_from = Удален из { $gist }

properties_lead_downloaded_from = Скачано с { $gist }

properties_lead_field = { $field }: { $gist }

properties_lead_found_on = Найдено на { $gist }

properties_lead_lasts = Длится { $gist }

properties_lead_modified = Модифицированный { $gist }

properties_lead_on = На { $gist }

properties_lead_owned_by = Владелец { $gist }

properties_level_create = Создание и удаление элементов

properties_level_list = Список только элементов

properties_level_none = Никто

properties_level_open = Открытые позиции

properties_level_read = Читать

properties_level_read_write = Читай и пиши

properties_level_write_only = Только писать

properties_links_to = Ссылки на

properties_mixed = Смешанный

properties_modified = Модифицированный

properties_modified_folder_tip = Когда имя в нем было добавлено, удалено или переименовано в последний раз; не тогда, когда файл в нем изменился.

properties_modified_tip = Когда его содержимое в последний раз менялось. Копия или распакованный файл могут сохранить оригинал.

properties_name = Имя

properties_named_id = { $name } ({ $id })

properties_no = Нет

properties_not_counted = Не засчитано

properties_now = Сейчас

properties_of_which = Из которых

properties_on_disk = На диске

properties_open_link = Открыть

properties_others_can = Другие могут

properties_others_may = Что другие могут делать с { $what }

properties_owner = Владелец

properties_owner_can = Владелец может

properties_owner_changes = Только его владелец может изменить, кто может его использовать

properties_owner_changes_them = Только их владелец может изменить круг лиц, которые могут их использовать

properties_owner_may = Что его владелец может делать с { $what }

properties_pages = Страницы

properties_pages_gist = {
    $count ->
    [one] Страница { $count }
    [few] { $count } страницы
    [many] { $count } страниц
   *[other] Страницы { $count }
    }

properties_path = Путь

properties_path_not_text = Путь не является текстом, который может храниться в буфере обмена

properties_rating = Рейтинг

properties_read_only = Только чтение

properties_read_only_value = Это не может быть изменено

properties_restore_to_change = Восстановите его, чтобы изменить тех, кто может его использовать

properties_runs_everyone = Каждый

properties_runs_group = Его группа

properties_runs_group_others = Его группа и другие

properties_runs_no_one = Никто

properties_runs_others = Другие

properties_runs_owner = Его владелец

properties_runs_owner_group = Его владелец и группа

properties_runs_owner_others = Его владелец и другие

properties_selected = Выбрано

properties_set_by_you = установленный вами

properties_setgid = Работает как его группа

properties_setgid_folder = Новые элементы занимают группу папки

properties_setuid = Запускается от имени владельца, кто бы его ни запустил

properties_setuid_folder = Установить идентификатор пользователя

properties_show_folder = Показывать

properties_size = Размер

properties_so_far = { $size } пока…

properties_special = Особенный

properties_sticky = Только владелец элемента может переименовать или удалить его

properties_stop_running = Хватит бежать

properties_subtitles = Субтитры

properties_suggested_by = предложено { $model } · { $confidence }%

properties_tags = Теги

properties_target_items = {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

properties_target_named = { $name }

properties_total_size = Общий размер

properties_track_title = Заголовок

properties_type = Тип

properties_unknown = Неизвестный

properties_unlisted = {
    $count ->
    [one] Папка { $count } не может быть указана
    [few] { $count } папки не могут быть перечислены
    [many] { $count } папок не удалось найти в списке
   *[other] Папки { $count } не удалось отобразить
    }

properties_unread = {
    $count ->
    [one] Элемент { $count } не может быть прочитан.
    [few] { $count } объекта не удалось прочитать
    [many] { $count } пунктов не удалось прочитать
   *[other] Элементы { $count } не могут быть прочитаны.
    }

properties_unreadable = Нечитаемый

properties_value_list = { $items }

properties_yes = Да

quick_filters_alike = {
    $count ->
   *[other] все файлы { $count } одинаковы
    }

quick_filters_alike_kind = {
    $count ->
   *[other] все файлы { $count } — это { $kind }
    }

quick_filters_alike_kind_year = {
    $count ->
   *[other] все файлы { $count } — это { $kind } из { $year }
    }

quick_filters_alike_one = один файл

quick_filters_alike_one_kind = один файл ({ $kind })

quick_filters_alike_one_kind_year = один файл ({ $kind }, { $year })

quick_filters_alike_one_year = один файл ({ $year })

quick_filters_alike_year = {
    $count ->
   *[other] все файлы { $count } взяты из { $year }
    }

quick_filters_all_archive = архивы

quick_filters_all_audio = музыка и аудио

quick_filters_all_document = документы

quick_filters_all_folder = папки

quick_filters_all_font = шрифты

quick_filters_all_hidden = Здесь каждый файл скрыт фильтрами

quick_filters_all_image = изображения

quick_filters_all_presentation = презентации

quick_filters_all_program = программы

quick_filters_all_spreadsheet = электронные таблицы

quick_filters_all_text = текст и код

quick_filters_all_video = видео

quick_filters_counting = Считаем файлы…

quick_filters_in_tag = В { $tag }

quick_filters_kind = Добрый

quick_filters_modified = Модифицированный

quick_filters_modified_in = Изменено в { $year }

quick_filters_no_files = Здесь нет файлов

quick_filters_nothing = Нечего фильтровать

quick_filters_nothing_alike = Фильтровать нечего: { $alike }

quick_filters_one_archive = архив

quick_filters_one_audio = аудио

quick_filters_one_document = документ

quick_filters_one_folder = папка

quick_filters_one_font = шрифт

quick_filters_one_image = изображение

quick_filters_one_presentation = презентация

quick_filters_one_program = программа

quick_filters_one_spreadsheet = электронная таблица

quick_filters_one_text = текст

quick_filters_one_video = видео

quick_filters_only_folders = Здесь нет файлов, только папки

quick_filters_reading = Читая подробности о {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }…

quick_filters_tag_tip = { $tag } · Alt+щелчок: ни одна пометка не отмечена

quick_filters_with = С

reader_find_field = Найдите в документе…

reader_invalid_bitmap = недопустимое растровое изображение документа

reader_match_of = { $at } / { $count }

reader_match_of_most = { $at } / { $count }+

reader_next_page = Следующая страница

reader_no_match = Нет совпадений

reader_page_printed_refused = Введите номер страницы, напечатанный в документе, от { $first } до { $last }

reader_page_refused = Введите номер страницы от 1 до { $last }

reader_page_waits = Страница { $number }…

reader_previous_page = Предыдущая страница

reader_said_page = Страница { $page } из { $pages }

reader_searching = Идет поиск…

reader_unit_pages = Страницы

records_add_accept = Добавлять

records_choice_rows = ({ $first }, { $second }, …)

records_choice_rows_one = ({ $first }, …)

records_count = { $count }

records_edit = Редактировать

records_edit_title = Редактировать { $record }

records_filter = Фильтр

records_filter_label = Фильтровать список

records_found_of = { $found } из { $count }

records_group_count = { $count }

records_keyring_failed = Брелок не удержал: { $error }

records_keyring_kept = Брелок хранил в тайне удаленную запись: { $error }

records_keyring_label = skwir: { $record } ({ $setting })

records_keyring_not_forgotten = Брелок не забыл секрет: { $error }

records_keyring_not_given_back = Брелок хранил в секрете несохраненную запись: { $error }

records_none_found = Ничего не найдено

records_none_match = Ничего не соответствует { $filter }

records_none_yet = Пока нет

records_not_saved_closed = { $record } не был сохранен в { $setting }: { $error }

records_remove = Удалять

records_remove_confirm = Нажмите еще раз, чтобы удалить

records_save = Сохранять

records_show_all = Показать все

records_show_fewer = Показать меньше

reference_item = { $written }, { $says }

reference_item_gives = { $written }, { $says }, { $gives }

reference_tip = Что нужно

reference_tip_keys = Что для этого нужно · { $keys }

renamebulk_cancel = Отмена

renamebulk_case = Случай

renamebulk_case_lower = строчные буквы

renamebulk_case_sentence = Случай предложения

renamebulk_case_title = Название регистра

renamebulk_case_unchanged = Без изменений

renamebulk_case_upper = ПРОПИСНЫЕ РЕГИСТРЫ

renamebulk_dialog = Массовое переименование

renamebulk_keys = Поля переключения вкладок · Ввод переименований (отменяемый) · Escape отмена

renamebulk_keys_case = Поля переключения вкладок · { $case } меняет регистр · Ввод переименовывает (отменяемо) · Escape отменяет

renamebulk_keys_case_reference = Поля переключения вкладок · { $case } меняет регистр · { $reference } говорит, что нужно делать · Ввод переименовывает (отменяемо) · Escape отменяет

renamebulk_keys_reference = Поля переключения вкладок · { $reference } говорит, что нужно · Ввод переименовывает (отменяемо) · Escape отменяет

renamebulk_more = {
    $count ->
    [one] … { $count } ещё
    [few] … еще { $count }
    [many] … еще { $count }
   *[other] … { $count } ещё
    }

renamebulk_no_changes = Никаких изменений имени

renamebulk_regex = регулярное выражение

renamebulk_regex_placeholder = Необязательно: узор поверх всего имени

renamebulk_rename = Переименовать

renamebulk_replacement = Замена

renamebulk_replacement_placeholder = Необязательно: чем становится каждое совпадение, 1 доллар за первую группу

renamebulk_selection_changed = Выбор изменился с момента открытия: откройте его снова

renamebulk_start = Начинать

renamebulk_template = Шаблон

renamebulk_title = {
    $count ->
    [one] Переименовать 1 элемент
    [few] Переименовать { $count } объекта
    [many] Переименовать { $count } элементов
   *[other] Переименование элементов { $count }
    }

restart_dialog = Skwir не может перезапуститься, пока другая программа ожидает диалогового окна «Открыть» или «Сохранить»: сначала ответьте на него

restart_no_program = Skwir не может определить, где находится его программа: выйдите и запустите ее самостоятельно

restart_not_kept = Skwir не может сохранить окна для перезагрузки: { $error }

restart_under_way = Skwir не может перезапуститься во время выполнения операций: перезапустите после их завершения

restart_viewer = Skwir не может перезапуститься, пока открыто окно средства просмотра: сначала закройте его

review_agent_asks = Он действует без плана проверки: разрешите это один раз или откажитесь, и об этом сообщат агенту.

review_agent_hint = Enter разрешает один раз, Escape отказывается

review_agent_stopped_waiting = Агент перестал ждать: ничего не запускалось

review_all_left_out = Каждый шаг опущен, поскольку то, на что он воздействует, изменилось с момента составления плана: отбросить план

review_all_left_out_hint = Каждый шаг опущен, так как изменилось то, на что он действует: Escape отбрасывает

review_allow = Позволять

review_apply = Применять

review_apply_hint = Enter применяется (отменяется), Escape отменяется

review_cancel = Отмена

review_cannot_apply = Невозможно применить: сначала устраните конфликты

review_checking = Проверка…

review_checking_steps = Проверяем каждый шаг…

review_clashes_cancelled_copy = Отменено: ничего не скопировано

review_clashes_cancelled_link = Отменено: ничего не было связано

review_clashes_cancelled_move = Отменено: ничего не было перенесено

review_clashes_stopped_waiting = Он перестал ждать: ничего не было сделано

review_connect = Соединять

review_connection_asks = На сервер ничего не отправляется, пока вы не ответите.

review_connection_cancelled = Отменено: ничего не было подключено

review_connection_hint = Enter подключается, Escape отменяет

review_connection_stopped_waiting = Он перестал ждать: ничего не было подключено

review_copy_anyway = Все равно скопировать

review_copy_stopped_waiting = Копия перестала ждать: ничего не скопировано

review_discard = Отказаться

review_discarded = Отброшенное предложение: { $title }

review_has_conflicts = Это предложение имеет противоречия; выбросьте это или исправьте их

review_keep_unsure = Сохраняйте неуверенность

review_kept = {
    $count ->
    [one] Шаг { $kept } из { $count } сохранен.
    [few] { $kept } из { $count } шагов сохранен
    [many] { $kept } из { $count } шагов сохранено
   *[other] { $kept } из шагов { $count } сохранен.
    }

review_kept_and_waiting = {
    $count ->
    [one] Шаг { $kept } из { $count } сохранен.
    [few] { $kept } из { $count } шагов сохранен
    [many] { $kept } из { $count } шагов сохранено
   *[other] { $kept } из шагов { $count } сохранен.
    } · { $waiting } еще ожидание

review_leave_out_unsure = Оставьте неуверенность

review_mark_percent = { $percent }%

review_marked_hint = Пробел сохраняет или пропускает шаг, Enter применяет то, что осталось (отменить), Escape отменяет

review_names_taken = {
    $count ->
    [one] Имя { $count } уже занято: вы выбираете, что с ним будет по мере его применения (здесь показано, что оба сохранены, папки объединены).
    [few] Два имени уже заняты: вы выбираете, что с ними будет по мере применения (здесь показано, что оба сохранены, папки объединены).
    [many] { $count } имен уже заняты: вы выбираете, что с ними будет по мере применения (здесь показано, что оба сохранены, папки объединены).
   *[other] Имена { $count } уже заняты: вы выбираете, что с ними будет по мере применения (здесь показано, что оба сохранены, папки объединены).
    }

review_none_unsure = Ни один шаг, который вы можете оставить или пропустить, не является неуверенным

review_note_then_names_taken = { $said } { $asked }

review_nothing_kept = Каждый шаг пропущен: отметьте один, чтобы применить, или отмените план

review_nothing_kept_hint = Ничего не остается применимым: Пространство делает шаг, Побег отбрасывает

review_nothing_kept_unsure_hint = Ничего не применимо: { $keys } сохраняет неуверенность, Пространство сохраняет шаг, Побег отбрасывает

review_proposed = Предлагается: { $title }

review_proposes = { $who } предлагает: { $title }

review_refuse = Корзина

review_refused = Отказался: сказали агенту

review_room_asks = Ничего не копируется, пока вы не ответите.

review_room_cancelled = Отменено: ничего не скопировано

review_room_hint = В любом случае введите копии, Escape отменяет

review_step_already_done = уже сделано

review_step_conflict = { $change } — { $reason }

review_step_conflicts = конфликт

review_step_left_out = оставленный без внимания

review_step_left_out_line = { $change } — { $reason }

review_step_mark_said = { $reason } ({ $percent }% уверен)

review_step_pending = в ожидании

review_step_pending_for_good = ожидается, не может быть отменено

review_step_said = { $step }, { $status }

review_steps = {
    $count ->
    [one] { $count } шаг
    [few] { $count } шага
    [many] { $count } шагов
   *[other] { $count } шаги
    }

review_steps_and_waiting = {
    $count ->
    [one] { $count } шаг
    [few] { $count } шага
    [many] { $count } шагов
   *[other] { $count } шаги
    } · { $waiting } еще ожидание

review_steps_group = {
    $count ->
    [one] Шаги, { $kept } из { $count } сохранены
    [few] Шаги, { $kept } из { $count } сохранено
    [many] Шаги, { $kept } из { $count } сохранено
   *[other] Шаги, { $kept } из { $count } сохранены
    }

review_waiting = { $waiting } еще жду

review_within = В { $folder }

search_bar_advanced_tip = Часть поиска чип не держит

search_bar_all_of = Все { $category }

search_bar_chip = { $facet }: { $value }

search_bar_depth_below = Поиск просматривает и подпапки · только эту папку

search_bar_depth_below_keys = Поиск ищет и в подпапках · только в этой папке ({ $keys })

search_bar_depth_folder = Слова фильтруют только эту папку · выполняется поиск и в ее подпапках

search_bar_depth_folder_keys = Слова фильтруют только эту папку · ищется и ее подпапки ({ $keys })

search_bar_depth_here = Поиск ищет только в этой папке · ее подпапки тоже

search_bar_depth_here_keys = Поиск ищет только в этой папке · и ее подпапки ({ $keys })

search_bar_depth_listed = { $pill } · поиск по списку

search_bar_edit = Редактировать…

search_bar_edit_address = Редактировать адрес в виде текста

search_bar_edit_search = Редактировать поиск как текст

search_bar_facets_folder = Отфильтруйте эту папку по имени, типу, дате, размеру или тегу

search_bar_facets_search = Ограничьте поиск по имени, виду, дате, размеру, тегу или содержимому

search_bar_filter = Фильтр

search_bar_folder_tip = { $pill } · только эта папка, а не поиск

search_bar_lens_tip = { $pill } · сохраняется при переходе в другие папки и поиске, пока не будет удалено

search_bar_not_tagged = Не отмечено

search_bar_remove = Удалять

search_bar_remove_pill = Удалить { $pill }

search_bar_tag = Ярлык

search_bar_typed = { $text }

sequence_nothing_follows = Здесь за этими ключами ничего не следует

sequence_then = затем

session_chooser_setting = Вид, предварительный просмотр и размер окон, отвечающих на диалоговые окна «Открыть» и «Сохранить» других программ, а также вид тех, кто запрашивает изображения или фильмы

session_place_names_setting = Названия предлагаемых мест на боковой панели, которые указаны в каждом окне

session_setting = Просмотр последнего окна, разделение, предварительный просмотр и временная шкала

settings_activity_opens = Открыть активность отдельно

settings_activity_opens_description = Действие открывается над нижним колонтитулом, над файлами, с указанием хода операции, ее скорости и кнопок после завершения операции, которую вы задали в окне.

settings_activity_opens_description_more = Шеврон складывает его в нижний колонтитул до тех пор, пока не закончится прогон; следующая длинная операция открывает его снова. Выключено, открывается только из полосы футера или Ctrl+Shift+J.

settings_activity_unfold = Открыть активность после

settings_activity_unfold_description = Как долго выполняется запрошенная вами операция, прежде чем откроется действие.

settings_activity_unfold_description_more = А до тех пор, а также для чего-то более быстрого, полоса нижнего колонтитула говорит, как все происходит.

settings_add_folder_choose = Добавлять

settings_after_restart = Применяется после перезапуска

settings_all_default = Каждая настройка уже имеет значение по умолчанию.

settings_automatic = Автоматический

settings_browse = Просматривать…

settings_browse_choose = Выбирать

settings_buttons_for_views = Показать кнопки просмотра

settings_buttons_for_views_data = Представления, которым предоставлена ​​кнопка рядом с адресом (true) или чья кнопка была удалена (false), по идентификатору; у любого другого есть кнопка, если она показывает файлы в том виде, в котором они перечислены (список, сетка, столбцы)

settings_buttons_for_views_description = Показывать кнопку для каждого представления рядом с адресом: список, сетка, столбцы и любое другое представление, для которого имеется кнопка в меню кнопок.

settings_buttons_for_views_description_more = Выключено, для них всех используется одна кнопка: она показывает показанный вид и открывает меню «Вид», как будто на слишком узкой для них панели; щелчок правой кнопкой мыши по нему все равно выбирает кнопки.

settings_cards = Карты

settings_cards_description = Нарисуйте панели, части предварительного просмотра и терминал в виде карточек на рамке окна, разделенных желобом, а не линиями.

settings_cards_description_more = Боковая панель, вкладки и кнопки окна располагаются на рамке. Когда окно разделено, верхняя строка активной панели подчеркнута, а другая панель немного темнее. Промежуток между двумя картами — это край, который нужно перетаскивать. Выключено, области окна разделяются линиями, как и в более ранних версиях.

settings_choice_now_said = { $choice }, теперь { $now }

settings_choices = Выбор

settings_choices_none = Ни один не хранит то, что напечатано

settings_chooser_folders_kept_state = Папки, в которых каждая программа в последний раз выбирала, через окно, отвечающее на диалоговое окно «Открыть» или «Сохранить», по идентификатору программы («» для той, у которой нет): десять последних, сначала самые новые (папки), а также время последнего выбора (используется, секунды с 1970 года)

settings_close = Закрывать

settings_code_appearance = Светлый или темный

settings_code_appearance_description = Рисуйте исходные файлы и код в документах светлыми или темными.

settings_code_appearance_description_more = Автоматически следует теме Skwir; «Светлый» или «Темный» сохраняет код в теме, выбранной ниже для этого вида, с ее желобом, выделением и фоном, как бы ни выглядел Skwir.

settings_code_dark_theme = Темная тема

settings_code_dark_theme_description = Цвета исходных файлов и кода в документах, когда код нарисован темным: пока Skwir выглядит темным, или всегда, когда для параметра «Светлый» или «темный» выше установлено значение «Темный».

settings_code_dark_theme_description_more = По умолчанию — это тема кода палитры «Цвета», выбранной из списка, где есть один для этого вида, в противном случае — собственный Skwir, на темном фоне; тема имеет собственный фон, выделенный жирным шрифтом и курсивом. Темы, которые вы добавили в bat, в папке тем следуют за собственными bat.

settings_code_engine = Автоматическое использование

settings_code_engine_description = Какая грамматика окрашивает язык, оставленная автоматически ниже, когда ее знают и летучая мышь, и грамматика сидящего на дереве.

settings_code_engine_description_more = Если сначала bat, грамматика bat раскрашивает ее или ту, которую вы добавили в bat или Sublime Text; с «Деревосидящим» первым, грамматикой «деревосидящего». Язык, который знает только один из них, окрашен этим языком. Tree-sitter раскрашивает то, что видно на предварительном просмотре; более длинный файл окрашен в цвет bat, в противном случае отображается как обычный.

settings_code_font = Шрифт кода

settings_code_font_description = Шрифт исходных и текстовых файлов, код в документах, байтовое представление и терминал, где каждая буква имеет одинаковую ширину.

settings_code_font_description_more = Автоматический — это моноширинный шрифт вашего рабочего стола, поскольку его читает Fonts from, в противном случае — собственный шрифт Skwir.

settings_code_light_theme = Светлая тема

settings_code_light_theme_description = Цвета исходных файлов и кода в документах, когда код нарисован светлым: пока Skwir выглядит светлым, или всегда, когда для параметра «Светлый» или «темный» выше установлено значение «Светлый».

settings_code_light_theme_description_more = По умолчанию — это тема кода палитры «Цвета», выбранной из списка, где есть один для этого вида, в противном случае — собственная тема Skwir, на светлом фоне; тема имеет собственный фон, выделенный жирным шрифтом и курсивом. Темы, которые вы добавили в bat, в папке тем следуют за собственными bat.

settings_code_text_size = Размер текста кода

settings_code_text_size_description = Размер исходных и текстовых файлов, байтовый вид и терминал; 100% — это размер моноширинного шрифта вашего рабочего стола, где он указан.

settings_code_text_size_now = Размер исходных и текстовых файлов, байтовый вид и терминал; 100 % — это моноширинный размер шрифта вашего рабочего стола, где он называется, теперь { $points } pt.

settings_code_theme_more = темы, которые вы добавили в bat

settings_colors_from = Цвета из

settings_colors_from_description = Где Skwir берет свои цвета: на рабочем столе или в одной из палитр Skwir.

settings_colors_from_description_more = Автоматически считывает цвета, которые ваш рабочий стол записывает для своих приложений (Mandara), в противном случае — собственные цвета вашего рабочего стола (цветовая схема Plasma, палитра LXQt, тема Omarchy, темы GTK, имена GNOME, MATE, Cinnamon или Xfce), другие цвета GTK (его тема с вашей собственной таблицей стилей GTK поверх нее, где оболочка рабочего стола, такая как Noctalia, Caelestia или Dux Shell, записывает свои цвета), иначе цвет схема qt6ct, qt5ct, qtengine или hyprqt6engine; GTK или Qt читает только этот инструментарий. Палитра сохраняет свой акцент и вносит свой код и конечные цвета, каждый в светлом и темном исполнении. Больше контрастности, когда ваш рабочий стол просит об этом, выполняется все, что выбрано.

settings_colors_from_macos = Откуда Skwir берет свои цвета: macOS или одна из палитр Skwir.

settings_colors_from_macos_more = Автоматически использует цвета, в которых macOS рисует собственные окна, с выбранным вами акцентом и увеличением контрастности. Палитра сохраняет свой акцент и вносит свой код и конечные цвета, каждый в светлом и темном исполнении. Увеличение контраста следует независимо от выбранного.

settings_colors_from_windows = Где Skwir берет свои цвета: акцент Windows или одна из палитр Skwir.

settings_colors_from_windows_more = Автоматически использует цвета Skwir с акцентом, который вы выбрали в настройках Windows, или цвета контрастной темы, когда она включена. Палитра сохраняет свой акцент и вносит свой код и конечные цвета, каждый в светлом и темном исполнении. Потребность контрастной темы в большем контрасте учитывается, что бы вы ни выбрали.

settings_contents_pinned = Держите содержимое открытым

settings_contents_pinned_description = Во время чтения держите содержимое документа или книги открытым рядом с ним, а текст или страницы сужайте, чтобы освободить место.

settings_contents_pinned_description_more = В выключенном состоянии они открываются поверх того, что вы читаете, и закрываются, как только вы выбираете часть. Булавка в верхней части содержимого тоже меняет его.

settings_dark = Темный

settings_dates = Даты

settings_dates_description = Дружественные даты читаются как «Сегодня 14:02», «Вторник 09:30» или «12 марта» с точным временем во всплывающей подсказке.

settings_dates_description_more = ISO везде показывает 2026-03-12 14:02.

settings_dates_friendly = Дружелюбно

settings_dates_iso = ИСО 8601

settings_diagram_colors = Цвета диаграммы

settings_diagram_colors_description = Нарисуйте диаграммы Русалки документа в цветах Русалки или Skwir.

settings_diagram_colors_description_more = У Русалки — светлая тема, как показывает GitHub, или темная, когда Skwir темный. Цвета, которые дает диаграмма, сохраняются в любом случае.

settings_diagram_colors_mermaid = Русалка

settings_diagram_colors_skwir = Skwir

settings_dialog = Настройки

settings_dialog_follows = Диалоги следуют за вашими окнами

settings_dialog_follows_description = Когда вы возвращаетесь к диалоговому окну «Открыть» или «Сохранить» из одного из окон Skwir, диалоговое окно переходит в папку этого окна, если только вы не перешли в другую папку, не выбрали файлы или не ввели в нее фильтр.

settings_dialog_follows_description_more = Назад переходит туда, где был диалог. Ctrl+G переходит туда независимо от того, включено оно или выключено.

settings_differ = {
    $count ->
    [one] Настройка { $count } отличается от настройки по умолчанию. Плагины остаются включенными или отключенными как есть.
    [few] { $count } настройки отличаются от значений по умолчанию. Плагины остаются включенными или отключенными как есть.
    [many] { $count } настроек отличаются от значений по умолчанию. Плагины остаются включенными или отключенными как есть.
   *[other] Настройки { $count } отличаются от значений по умолчанию. Плагины остаются включенными или отключенными как есть.
    }

settings_does_nothing = Здесь ничего не делает. { $why }.

settings_drafts_told_state = Языки, перевод которых был назван черновиком

settings_drag_image = Перетащенные файлы

settings_drag_image_description = Как выглядят несколько файлов при их перетаскивании.

settings_drag_image_description_more = Фэн держит тот, который вы взяли, перед двумя, высунувшимися за ним; Под него свая кладет еще две, каждую чуть ниже; В мозаике можно расположить до четырех рядом друг с другом, причем последний квадрат указывает, сколько еще; «Сингл» показывает тот, который вы сделали в одиночку. Значок их считает, но в мозаике. Один файл — это всегда своя картинка.

settings_drag_image_fan = Вентилятор

settings_drag_image_mosaic = Мозаика

settings_drag_image_pile = Куча

settings_drag_image_single = Одинокий

settings_edit_as_text = Редактировать как текст

settings_fewer_settings = Меньше настроек

settings_file = Файл настроек

settings_file_at = { $path }. В нем перечислено только то, что отличается от значений по умолчанию.

settings_file_chooser = Открытие и сохранение диалогов

settings_file_chooser_already = Диалоги открытия и сохранения других программ уже имеют формат { $chooser }

settings_file_chooser_already_desktop = Рабочий стол уже выбирает, что отвечает на диалоги открытия и сохранения других программ

settings_file_chooser_applies = Применяется при повторном запуске настольного портала при следующем входе в систему

settings_file_chooser_chosen = Диалоговые окна открытия и сохранения других программ: { $chooser }, при следующем запуске портала рабочего стола

settings_file_chooser_chosen_desktop = Рабочий стол выбирает, что отвечает на диалоговые окна «Открыть» и «Сохранить» других программ при следующем запуске портала рабочего стола

settings_file_chooser_description = Что отвечает на диалоговые окна открытия и сохранения других программ, те, которые запрашивают один из них на рабочем столе: окна Skwir или диалоговые окна другой программы.

settings_file_chooser_description_more = Портал настольных компьютеров считывает это при запуске: изменение вступает в силу при следующем входе в систему. Программы, рисующие свои собственные диалоги, сохраняют их.

settings_file_chooser_failed = Какие ответы Диалоговые окна открытия и сохранения не изменились: { $error }

settings_file_chooser_linked = Хранится другой программой: конфигурация вашего портала представляет собой ссылку на { $target }, которую Skwir оставляет как есть. Выбирайте там

settings_file_chooser_not_installed = Здесь нельзя выбрать Skwir: его файл портала не установлен

settings_file_chooser_pending = Изменено с момента запуска портала для настольных компьютеров: это применяется при его следующем запуске, следующем входе в систему

settings_file_chooser_put_back = То, что отвечало на диалоговые окна «Открыть» и «Сохранить» других программ, возвращается при следующем запуске портала рабочего стола

settings_file_chooser_put_back_gone = Этот выбор ответов в диалоговых окнах «Открыть» и «Сохранить» уже отменен

settings_file_chooser_reading = Чтение конфигурации портала настольных компьютеров…

settings_file_chooser_refused = Нет: на настольном портале диалоговое окно не отображается

settings_file_chooser_unnamed = По выбору рабочего стола

settings_files_opacity = Непрозрачность фона файлов

settings_files_opacity_description = Насколько файлы и терминал скрывают то, что находится за окном; на 100% они это скрывают.

settings_files_text_size = Размер текста файлов

settings_files_text_size_description = Насколько крупно написаны имена и детали в списке, сетке, столбцах и доске; 100% — это размер интерфейса.

settings_files_text_size_more = Строки и метки растут вместе с текстом, а значки и изображения сохраняют размер масштаба.

settings_files_text_size_now = Насколько крупно написаны имена и детали в списке, сетке, столбцах и доске; 100% — это размер интерфейса, теперь { $points } pt.

settings_folder_preview_add_name = Добавить имя

settings_folder_preview_file = Показать README или обложку

settings_folder_preview_file_description = В предварительном просмотре покажите папку файлом, в котором указано, что она содержит: README, обложка альбома или папки с фотографиями.

settings_folder_preview_file_description_more = Показанный файл является первым из имен ниже, которые содержит папка. Карта, счетчик и свойства остаются в папке; × покидает файл и показывает количество папок. Выключено, предварительный просмотр папки показывает, сколько элементов она содержит.

settings_folder_preview_name = Имя

settings_folder_preview_name_description = Имя файла или шаблон, где * обозначает любые символы

settings_folder_preview_names = Имена

settings_folder_preview_names_description = Искомые файлы, первые в первую очередь: имя или шаблон, где * обозначает любые символы (cover.* находит файлы Cover.jpg и Cover.png).

settings_folder_preview_names_description_more = Регистр букв игнорируется. Папка отображается как файл с первым именем, который она содержит, и который Skwir может просмотреть; файл, который он не может просмотреть, передается следующему найденному.

settings_folders = Дерево папок

settings_folders_description = Где на боковой панели разворачивается дерево папок.

settings_folders_description_more = Под каждым местом каждое место, являющееся папкой, разворачивается там, где оно стоит: Домой, Документы, диск, сервер. В отдельном разделе «Папки» содержатся «Дом», диски и серверы, каждый из которых разворачивается.

settings_folders_everywhere = Повторно открыть папки на других дисках и серверах

settings_folders_everywhere_description = При запуске также заново откройте папки, оставшиеся развернутыми на боковой панели на других дисках и на уже подключенных серверах.

settings_folders_everywhere_description_more = Их чтение может разбудить спящие диски. Выключенные, они возвращаются в сложенном виде и снова открываются в том виде, в котором они были оставлены после открытия их диска или сервера.

settings_folders_follow = Развернуть в указанную папку

settings_folders_follow_description = Расположите дерево под каждым местом, разверните место, в котором находится папка, показываемая файлами, до этой папки, даже если это место свернуто.

settings_folders_follow_description_more = Выключено, папки следуют за файлами только в том месте, где вы их развернули.

settings_folders_off = Выключенный

settings_folders_places = Под каждым местом

settings_folders_section = В своем разделе

settings_font = Шрифт

settings_font_description = Шрифт меню, списков, панелей и диалогов Skwir.

settings_font_description_more = Автоматически — это ваш рабочий стол, так как его читает Fonts from, в противном случае — собственный Skwir, Inter.

settings_font_more = шрифты установлены

settings_font_not_drawn = Этот шрифт нельзя нарисовать

settings_fonts_from = Шрифты от

settings_fonts_from_description = Где Skwir считывает шрифты, которые записывает настройка шрифта «Автоматически», и их размеры.

settings_fonts_from_now_read = Теперь { $font } по адресу { $points } pt, размеры считываются из { $from }.

settings_fonts_from_now_usual = Теперь { $font } имеет { $points } pt, обычный размер системы, поскольку ни один рабочий стол не называет его.

settings_fonts_from_system = Автоматический — это системный шрифт, размер которого пишут приложения; В собственном проекте Skwir используются шрифты, входящие в комплект Skwir, Inter и JetBrains Mono, одного и того же размера.

settings_fonts_from_system_now = Автоматический — это системный шрифт, размер которого пишут приложения; В собственном проекте Skwir используются шрифты, входящие в комплект Skwir, Inter и JetBrains Mono, одного и того же размера. { $now }

settings_fonts_from_toolkits = Автоматически считывает собственные настройки вашего рабочего стола, иначе GTK, иначе Qt. Собственный Skwir использует шрифты, входящие в комплект Skwir, Inter и JetBrains Mono, с размерами, читаемыми автоматически. GTK или Qt считывает настройки этого набора инструментов только в том случае, если они называют разные шрифты.

settings_fonts_from_toolkits_now = Автоматически считывает собственные настройки вашего рабочего стола, иначе GTK, иначе Qt. Собственный Skwir использует шрифты, входящие в комплект Skwir, Inter и JetBrains Mono, с размерами, читаемыми автоматически. GTK или Qt считывает настройки этого набора инструментов только в том случае, если они называют разные шрифты. { $now }

settings_fonts_from_windows = Автоматический — это шрифт интерфейса Windows, размер которого пишут новые приложения, умноженный на размер текста в настройках специальных возможностей; В собственном проекте Skwir используются шрифты, входящие в комплект Skwir, Inter и JetBrains Mono, одного и того же размера.

settings_fonts_from_windows_now = Автоматический — это шрифт интерфейса Windows, размер которого пишут новые приложения, умноженный на размер текста в настройках специальных возможностей; В собственном проекте Skwir используются шрифты, входящие в комплект Skwir, Inter и JetBrains Mono, одного и того же размера. { $now }

settings_found_on = { $page } › { $section }

settings_full_path = Показать полный путь

settings_full_path_description = Показывать весь путь папки над ее файлами, от корня, каждая папка под своим именем: / › дома › кто-то › Документы › 2026.

settings_full_path_description_more = Выкл. запускает его в самой глубокой папке боковой панели, в которой он находится, под именем боковой панели: Документы › 2026, имя папки на диске.

settings_grammar_added = { $program }: { $grammar }

settings_grammar_added_problem = { $detail } · { $program } { $grammar }: { $problem }

settings_grammar_automatic = Автоматический ({ $now })

settings_grammar_being_checked = { $grammar }, проверяется

settings_grammar_checking = Проверка…

settings_grammar_colors_folder = его цвета от { $folder }

settings_grammar_colors_queries = его цвета из {
    $source ->
    [skwir] Вопросы Skwir
    [tree-sitter] запросы CLI Tree-Sitter
    [zed] Вопросы Зеда
    [helix] Запросы Helix
    [neovim] Вопросы Неовима
    [emacs] Запросы Emacs
   *[system] запросы системы
    }

settings_grammar_combined = { $queries }, с {
    $library ->
    [skwir] библиотека в папке Skwir
    [tree-sitter] библиотека CLI Tree-Sitter
    [zed] библиотека Зеда
    [helix] Библиотека Хеликса
    [neovim] Библиотека Неовима
    [emacs] библиотека Emacs
   *[system] системная библиотека
    }

settings_grammar_folder_add = Добавить папку

settings_grammar_folder_held = Что он содержал

settings_grammar_folder_name = Папка

settings_grammar_folders = Где искали грамматики

settings_grammar_folders_description = В каждой папке Skwir читал грамматику древесных питомцев и языки, которые она содержала.

settings_grammar_folders_description_more = То, что почти было найдено, приходит первым, и каждый говорит, что делать: хранилище, слишком глубокая папка, библиотека, в которой нет запросов для раскрашивания, папка с именами конфигурации CLI Tree-sitter, которой там нет.

settings_grammar_folders_nearly = Где искали грамматики: {
    $count ->
    [one] { $count } почти найден
    [few] { $count } почти найдено
    [many] { $count } почти найдено
   *[other] { $count } почти найден
    }

settings_grammar_for_data = Какого цвета каждый язык, выбранный на странице «Чтение»: название языка, строчными буквами, буквами «бат», «просто» или место, где была найдена его грамматика «tree-sitter», «skwir», «tree-sitter», «zed», «helix», «neovim», system, emacs)

settings_grammar_gone_bat = { $detail } · выбранной грамматики летучей мыши здесь нет: Автоматически

settings_grammar_gone_plain = { $detail } · Здесь нет выбранного открытого текста: Автоматически

settings_grammar_gone_tree = { $detail } · Выбранной грамматики { $source } здесь нет: Автоматически

settings_grammar_held_languages = { $source }: { $languages }

settings_grammar_held_more = { $source }: {
    $count ->
    [one] { $count } язык
    [few] { $count } языка
    [many] { $count } языков
   *[other] { $count } языки
    }: { $languages }

settings_grammar_held_nothing = { $source }: ничего

settings_grammar_held_others = {
    $count ->
    [one] { $count } подробнее
    [few] еще { $count }
    [many] еще { $count }
   *[other] { $count } подробнее
    }

settings_grammar_nearly = { $source }: { $said }

settings_grammar_no_language = Ни один язык не назван

settings_grammar_none_there = ни одной из его папок там нет: { $folders }

settings_grammar_not_checked = Не проверено ({ $why }): проверено снова при открытии настроек

settings_grammar_not_saved = Выбранная грамматика не была сохранена: { $error }

settings_grammar_plain = Обычный текст

settings_grammar_tree = { $source } (сидящий на дереве)

settings_grammar_unknown = { $grammar } — это не грамматика, которую стоит выбирать

settings_grid_fill = Заполнить миниатюры

settings_grid_fill_description = Обрежьте каждую миниатюру в сетке до квадрата, чтобы папка с изображениями воспринималась как галерея.

settings_grid_fill_description_more = Выкл. показывает каждое изображение целиком.

settings_hidden_look = Как выглядят скрытые файлы

settings_hidden_look_description = Как отображаются скрытые файлы и папки при их отображении.

settings_hidden_look_description_more = Dimmed делает их значок или миниатюру бледнее, но не их имя, поэтому они выглядят иначе, чем вырезанный файл, который исчезает целиком; тот, кого скрывает система, его имя не начинается с точки, тоже имеет косой глаз. Вместо этого Маркед косит на всех глаз. Как и другие файлы ставит его только на те, имя которых не начинается с точки.

settings_hidden_look_dimmed = Затемнен

settings_hidden_look_marked = Отмечено

settings_hidden_look_plain = Как и другие файлы

settings_hints_state = Команды, подсказка для которых уже была показана

settings_icon_theme = Иконка темы

settings_icon_theme_description = Иконками Skwir рисует файлы, папки и места.

settings_icon_theme_description_more = Автоматически следует выбору вашего рабочего стола.

settings_icon_theme_more = установлены темы значков

settings_in_memory = Настройки сохраняются в памяти для этого сеанса.

settings_intro_ai = Модели, которые используют некоторые плагины: что каждый делает, что для этого нужно и где находится. Модель извлекается только по вашему запросу и запускается на этом компьютере: то, что она читает, остается здесь.

settings_intro_appearance = Как выглядит Skwir.

settings_intro_changed = Каждая настройка, отличающаяся от настроек по умолчанию, и каждый плагин, включенный или выключенный в зависимости от того, как поставляется Skwir, каждый имеет свой обратный путь.

settings_intro_custom_actions = Ваши собственные программы, запускаемые с использованием того, что выбрано в меню, палитре или клавише, а также действия, которые сохраняют за вас другие файловые менеджеры. Открыть с помощью > Добавить пользовательское действие… запускает одно из выбранных действий.

settings_intro_exclusions = Файлы и папки, которые Skwir не учитывает: поиск, количество тегов и временную шкалу под папкой, в которой они просматривают, а также то, что видят агенты, внешние плагины и модели. Собственные Skwir делятся на категории, каждая со своим переключателем; отметьте или снимите галочку с каждого или добавьте свой. Индексы, которые Skwir может сказать, защитят и ваши секреты (Индекс).

settings_intro_exclusions_no_index = Файлы и папки, которые Skwir не учитывает: поиск, количество тегов и временную шкалу под папкой, в которой они просматривают, а также то, что видят агенты, внешние плагины и модели. Собственные Skwir делятся на категории, каждая со своим переключателем; отметьте или снимите галочку с каждого или добавьте свой.

settings_intro_general = На языке, на котором говорит Skwir, что он делает при запуске и с папками, которые открываются другими программами, с вкладками, разделением и адресом, с тем, что вы перетаскиваете или удаляете, и во время выполнения операции. Изменения применяются по мере их внесения.

settings_intro_index_contents = Что делает поиск быстрым: индекс имен, который отвечает, какие файлы имеют имя, и индекс содержания, который отвечает, в каких файлах содержится слово, каждый из которых доказывает, что он является текущим. Там, где индекс не отвечает, поиск просматривает каждую папку.

settings_intro_keyboard = Каждое действие и его клавиши сгруппированы по месту действия. Нажмите клавишу, чтобы изменить ее, или +, чтобы добавить ее: ваша там заменяет Skwir на тех же ключах.

settings_intro_media = Как картинки следуют одна за другой, как воспроизводится звук и видео, как рисуются 3D-модели и на каких картах.

settings_intro_network = Серверы раздела Сеть боковой панели, добавляемые, редактируемые и удаляемые здесь как из их меню, так и на которых хранятся добавленные по их адресу; затем инструменты, открывающие адрес.

settings_intro_notes = Теги, оценки и комментарии: как предлагаются теги и места, в которых они хранятся, чтобы их также видели настольные компьютеры, Mac и другие приложения. Каждое место считывается, и то, что они содержат, объединяется. Каждый пишется по вашему выбору: никогда; где в файле уже есть заметки; там, а также там, где том файла не имеет атрибутов (затем запускается одно место, то, которое его папка уже использует первым); или для каждого редактируемого файла.

settings_intro_plugins = Все, что выходит за рамки ядра, является плагином. При отключении одного из них удаляются его команды, представления и настройки до тех пор, пока он не будет включен снова.

settings_intro_privacy = Что оставляет эта машина. Агент, управляющий Skwir, и плагин вне Skwir никогда не видят личную папку: ни ее имена, ни то, что содержится в ее файлах. То, что может делать каждый плагин, указано в его строке на странице «Плагины».

settings_intro_reading = Как документы, книги, комиксы, Markdown, текст и код читаются в предварительном просмотре и какой движок читает каждый из них.

settings_intro_terminal = Панель терминала и оболочка, которая запускает команду при выборе.

settings_intro_views = Как папка показывает свои файлы: их порядок, где находятся скрытые файлы и как они выглядят, как подсчитываются их размеры, сетка, столбцы списка, миниатюры, нарисованные для них, что показывает предварительный просмотр и что о них говорит Git.

settings_keep_awake = Не позволяйте компьютеру спать во время выполнения операции

settings_keep_awake_description = Пока копирование, перемещение или другая операция выполняется без приостановки, компьютер не переходит в спящий режим сам по себе.

settings_keep_awake_description_more = Закрытие крышки ноутбука все равно переводит его в спящий режим.

settings_language_add = Добавить язык

settings_language_files = Файлы

settings_language_name = Язык

settings_languages = Языки

settings_languages_description = Для каждого языка была найдена или добавлена ​​грамматика, а также файлы, в которых она написана, и грамматика, которая их раскрашивает.

settings_languages_description_at = Автоматически следует выбору, указанному выше. цвета летучей мыши со своей собственной грамматикой или с той, которую вы добавили в bat или Sublime Text. Каждая грамматика древовидной грамматики названа по месту ее обнаружения, а та, которая не может быть использована, отмечена серым цветом с указанием причины. Обычный текст показывает файлы без цветов. Грамматики Tree-sitter ищутся в папке грамматик Skwir ({ $folder }) и там, где их хранят CLI Tree-sitter, Zed, Helix, Neovim, Emacs и система. Репозиторий грамматик помещает в папку грамматик Skwir цвета своих собственных запросов, встроенных или нет: в незастроенном виде его запросы окрашивают грамматику того же языка, найденную где-либо еще (Emacs не хранит запросы со своими грамматиками). Там Languages.toml сообщает, какие файлы раскрашивает язык.

settings_languages_description_more = Автоматически следует выбору, указанному выше. цвета летучей мыши со своей собственной грамматикой или с той, которую вы добавили в bat или Sublime Text. Каждая грамматика древовидной грамматики названа по месту ее обнаружения, а та, которая не может быть использована, отмечена серым цветом с указанием причины. Обычный текст показывает файлы без цветов. Грамматики Tree-sitter ищутся в папке грамматик Skwir и там, где их хранят CLI Tree-sitter, Zed, Helix, Neovim, Emacs и система. Репозиторий грамматик помещает в папку грамматик Skwir цвета своих собственных запросов, встроенных или нет: в незастроенном виде его запросы окрашивают грамматику того же языка, найденную где-либо еще (Emacs не хранит запросы со своими грамматиками). Там Languages.toml сообщает, какие файлы раскрашивает язык.

settings_launch_opens = Открывать папки из других программ в

settings_launch_opens_description = Где открывается папка, когда другая программа открывает ее в работающем Skwir: «Показать в папке» браузера, средство запуска или `skwir` и папку, введенную в терминале.

settings_launch_opens_description_more = В новом окне папка открывается в отдельном окне; с вкладкой A он открывается на вкладке окна, которое использовалось последним, и Skwir запускается снова без папки, переводя это окно вперед.

settings_launch_opens_tab = Вкладка

settings_launch_opens_window = Новое окно

settings_less = Меньше

settings_light = Свет

settings_model_perspective = Перспектива

settings_model_perspective_description = Рисуйте 3D-модели в перспективе, ближние части крупнее, как их видит камера.

settings_model_perspective_description_more = Выключено, каждая деталь сохраняет свой размер на любой глубине, как на картинке модели, так и на чертеже.

settings_model_smooth = Плавное затенение

settings_model_smooth_description = Плавно растушевывайте лица 3D-моделей, так как отсканированная или скульптурная поверхность читается лучше всего.

settings_model_smooth_description_more = Выключено: каждая грань затенена ровно, поэтому видны грани и края напечатанной детали.

settings_models = Модели не используются

settings_models_description = Найден на этом компьютере, используется без включенного плагина.

settings_models_detail = Где это

settings_models_kept = Эта модель используется, и плагин ее не удаляет

settings_models_name = Модель

settings_models_remove_asks = Удаление { $model } освобождает { $size } в вашей папке данных: для использования его необходимо загрузить снова.

settings_models_shared = Эту модель используют более одного включенного плагина: выключите их все, кроме одного, чтобы удалить его

settings_models_unknown = На этом компьютере нет модели { $id }

settings_more = Более

settings_more_settings = Дополнительные настройки ({ $count })

settings_narrow_choices = Введите текст, чтобы сузить

settings_no_file = Файла настроек пока нет: каждая настройка имеет значение по умолчанию

settings_no_plugin = Ни один плагин не соответствует { $typed }.

settings_not_installed = { $name } (не установлен)

settings_nothing_changed = Каждая настройка имеет значение по умолчанию, и каждый плагин такой же, как и Skwir.

settings_nothing_found = Ничего не соответствует { $typed }.

settings_notify_desktop = Сообщите рабочему столу об окончании длительной операции

settings_notify_desktop_description = На рабочем столе отображается уведомление, когда операция, длившаяся 5 или более секунд, завершается или ожидает своего сервера, в то время как окно Skwir находится в фоновом режиме.

settings_notify_desktop_description_more = Когда окно закрыто, сообщается о каждой завершившейся операции. Щелчок по нему возвращает окно с открытой активностью. Уведомления будут возвращены, как только вы вернетесь в окно.

settings_opacity = Непрозрачность фона

settings_opacity_below = Под ним видно то, что находится за окном, размытым там, где это размывает рабочий стол; текст, значки, изображения, меню и диалоги остаются целыми. На оживленном или контрастном фоне текст может читаться менее четко. Хотя ваш рабочий стол требует большей контрастности, окно остается целым.

settings_opacity_description = Насколько панели, вкладки, боковая панель и панели предпросмотра скрывают то, что находится за окном; на 100% они это скрывают.

settings_open_file = Открыть

settings_page_empty = Сейчас здесь нечего настраивать.

settings_page_modified = { $count }

settings_page_named = Страница

settings_pages = Страницы

settings_path_not_set = Не установлено

settings_peek_header = Заголовок в Peek и средстве просмотра файлов

settings_peek_header_description = В режиме просмотра и в средстве просмотра файлов (skw) покажите один и тот же заголовок над файлом с кнопками, которые он содержит.

settings_peek_header_description_more = Выключено, они показывают только файл, и кнопки заголовка сопровождают его: свойства, кнопка закрытия просмотра и кнопки окна средства просмотра файлов, где заголовок является строкой заголовка. Escape тоже закрывается.

settings_plugin_absent = Этот плагин не является частью этой сборки.

settings_plugin_enabled = Включено

settings_plugin_from = От { $origin }

settings_plugin_may = Май: { $what }

settings_plugin_off = Включите плагин, чтобы изменить его настройки.

settings_plugin_pages = Настройки плагина

settings_plugin_requirement_found = { $program } найден

settings_plugin_requirement_missing = { $program } не найден — { $purpose }

settings_plugin_requirement_missing_nix = { $program } не найден — { $purpose }: включите { $flag } в пакете Nix Skwir

settings_plugin_requirement_missing_package = { $program } не найден — { $purpose }: { $package } устанавливает его

settings_plugin_settings = Настройки

settings_plugin_with_group = Выходит со своей группой

settings_plugins_caption = Плагины

settings_plugins_filter = Фильтровать по имени или по тому, что он делает

settings_plugins_filter_label = Плагины фильтров

settings_plugins_group_count = { $on } из { $of } на

settings_plugins_group_lacks = { $program } не найден — { $purposes }

settings_plugins_group_lacks_nix = { $program } не найден — { $purposes }: включите { $flag } в пакете Nix Skwir

settings_plugins_group_lacks_one_of = { $programs } не найден — { $purposes }: установите один из них

settings_plugins_group_lacks_one_of_nix = { $programs } не найден — { $purposes }: включите { $flags } в пакете Nix Skwir

settings_plugins_group_lacks_one_of_packages = { $programs } не найден — { $purposes }: установите { $packages }

settings_plugins_group_lacks_package = { $program } не найден — { $purposes }: { $package } устанавливает его

settings_plugins_new = Новый

settings_plugins_outside = Со стороны Skwir

settings_preview_header = Заголовок над предварительным просмотром

settings_preview_header_description = На панели предпросмотра покажите значок файла, имя, тип, размер, дату, рейтинг и теги над тем, что он показывает.

settings_preview_header_description_more = Выключено, предварительный просмотр начинается с самого файла, а в «Свойствах», пока он отображается, также указывается имя и тип. Щелчок правой кнопкой мыши по заголовку также скрывает его.

settings_preview_opacity = Предварительный просмотр непрозрачности фона

settings_preview_opacity_description = Насколько превью скрывает то, что находится за окном, что бы оно ни показывало.

settings_preview_opacity_description_more = Это текст, таблица, музыка, пространство вокруг изображения, страницы или фильма и Свойства рядом с ним; на 100% он это скрывает. Под ним видно то, что находится за окном, размытым там, где это размывает рабочий стол; текст, значки, изображения, меню и диалоги остаются целыми. На оживленном или контрастном фоне текст может читаться менее четко. Хотя ваш рабочий стол требует большей контрастности, окно остается целым.

settings_printed_pages = Напечатанные номера страниц

settings_printed_pages_description = Подсчитайте, где вы находитесь, по номерам страниц в списках печатных изданий книги или страницам PDF-файла.

settings_printed_pages_description_more = Это страница 47 из 312, а не глава 3 из 12; книга без них считает главы.

settings_read_ahead = Читайте дальше

settings_read_ahead_description = Просматривая изображения, на панели предпросмотра, в режиме просмотра или на всем экране, декодируйте следующее, прежде чем доберетесь до него, чтобы оно отображалось сразу.

settings_read_ahead_description_more = Предварительный просмотр считывается вперед на панели после того, как два шага прошли одинаково, и при этом сохраняет в памяти еще одно изображение. Выключено, каждое изображение декодируется при его достижении.

settings_read_only = Ваш файл настроек доступен только для чтения (например, Home Manager связывает его): изменения здесь не сохраняются. Измените их там, где они объявлены.

settings_reader_continuous = Непрерывная прокрутка

settings_reader_continuous_description = Прочтите документ, книгу, разложенную по страницам, или комикс как одну прокручиваемую колонку.

settings_reader_continuous_description_more = Выкл. показывает по одной странице за раз. Собственная кнопка читателя тоже меняет это.

settings_reader_drag = Перетащите, чтобы переместить страницу

settings_reader_drag_description = Перетаскивание текста страницы перемещает страницу, как это делает рука, вместо выделения текста.

settings_reader_drag_description_more = Если при перетаскивании нет текста для выбора (поля страницы и изображения, страница без текста, вокруг и между страницами, увеличенное изображение), оно перемещает отображаемое в любом направлении, как и перетаскивание с помощью средней кнопки. Собственная кнопка читателя тоже меняет это.

settings_reading_font = Чтение шрифта

settings_reading_font_description = Считываются книги шрифтов, файлы Markdown и HTML, документы и почта.

settings_reading_font_description_more = Автоматический — это шрифт документа вашего рабочего стола, поскольку его считывает Fonts from, в противном случае — интерфейс.

settings_reading_text_size = Чтение размера текста

settings_reading_text_size_description = Размер книг, файлов Markdown и HTML, документов и почты, которые открываются; 100% — это размер, в котором браузеры записывают текст страницы.

settings_reading_text_size_now = Размер книг, файлов Markdown и HTML, документов и почты, которые открываются; 100% — это размер, в котором браузеры записывают текст страницы, теперь { $points } pt.

settings_reading_width = Ширина чтения

settings_reading_width_comfortable = Комфортный

settings_reading_width_description = Как долго могут расти строки книги, файла Markdown или HTML, прежде чем текст перестанет расширяться и окажется в середине предварительного просмотра.

settings_reading_width_description_more = Узкий — около 65 символов, Удобный — 85, Широкий — 110; Полная ширина использует всю панель с небольшими полями.

settings_reading_width_full = Полная ширина

settings_reading_width_narrow = Узкий

settings_reading_width_wide = Широкий

settings_requirement_missing = { $name } не найден: { $purpose }

settings_restore_all = Восстановить все…

settings_restore_confirm = Нажмите еще раз, чтобы восстановить

settings_restore_default = Восстановить значение по умолчанию: { $default }

settings_restore_defaults = Восстановить настройки по умолчанию

settings_restore_unset = Восстановить настройки по умолчанию (не установлены)

settings_revert = Возвращаться

settings_saved = Сохранено

settings_saving = Сохранение…

settings_search = Настройки поиска

settings_search_results = Результаты поиска

settings_single_tab = Показать одинокую вкладку

settings_single_tab_description = Показывать вкладки, даже если в окне есть одна, названная в соответствии с местом, которое она показывает.

settings_single_tab_description_more = Off дает список строк полосы; Новая вкладка остается в меню «Дополнительно» и при нажатии Ctrl+T.

settings_size_step_points = { $step } ({ $points } pt)

settings_slideshow = Слайд-шоу

settings_slideshow_description = Как долго в слайд-шоу показывается каждое изображение.

settings_slideshow_description_more = Слайд-шоу воспроизводит картинки папки или поиска на весь экран, в порядке их перечисления, от показанного до последнего.

settings_slideshow_pace = {
    $count ->
    [one] { $count } секунда
    [few] { $count } секунды
    [many] { $count } секунд
   *[other] { $count } секунд
    }

settings_specimen = Сфинкс из черного кварца, рассуди мою клятву. 0123456789

settings_table_cell = { $section }: { $setting }

settings_tabs_at = Показать вкладки

settings_tabs_at_description = Где перечислены вкладки.

settings_tabs_at_description_more = Над файлами полоса над панелями удерживает их рядом. На боковой панели это первая группа, каждая по строке, и панели начинаются в верхней части окна; пока боковая панель скрыта или окно для нее слишком узкое, они возвращаются над файлами.

settings_tabs_at_sidebar = В боковой панели

settings_tabs_at_strip = Над файлами

settings_text_continuous = Непрерывная прокрутка текста

settings_text_continuous_description = Прочитайте книгу, документ, страницу в режиме чтения или сообщение как один прокручиваемый столбец.

settings_text_continuous_description_more = Выкл. показывает экран по одному, заканчиваясь целой строкой: колесо, стрелки и Page Down поворачивают его, и после последней страницы главы появляется следующая глава. Кнопка рядом с размером текста также меняет его.

settings_text_size = Размер текста

settings_text_size_description = Насколько крупно Skwir пишет свои меню, панели, боковую панель, диалоговые окна и представления файлов; 100% это {
    $desktop ->
    [system] размер текста вашей системы
    [desktop] размер шрифта вашего рабочего стола
   *[usual] обычный размер, так как нет названий рабочего стола
    }.

settings_text_size_more = Полосы, строки и меню растут вместе с текстом; значки сохраняют свой размер.

settings_text_size_now = Насколько крупно Skwir пишет свои меню, панели, боковую панель, диалоговые окна и представления файлов; 100% это {
    $desktop ->
    [system] размер текста вашей системы
    [desktop] размер шрифта вашего рабочего стола
   *[usual] обычный размер, так как нет названий рабочего стола
    }, теперь { $points } pt.

settings_text_size_preview_buttons = Кнопки собственного размера предварительного просмотра по-прежнему изменяют только отображаемый файл.

settings_theme = Тема

settings_theme_description = Следуйте предпочтениям светлого или темного рабочего стола или всегда используйте его.

settings_title_ai = ИИ

settings_title_appearance = Появление

settings_title_bar = Строка заголовка

settings_title_bar_description = Где находится заголовок окна и его кнопки.

settings_title_bar_description_here = Система: строка заголовка системы или что-то подобное Skwir, где система ничего не рисует (GNOME). Компактный: тонкая полоска с надписью Skwir на рамке, название посередине. В верхнем ряду: кнопки на концах верхнего ряда Skwir, пустые части которых перемещают окно, как это есть в приложениях GNOME. Автоматически — это строка заголовка системы, где она рисуется, и верхняя строка, где она не отображается. { $here }

settings_title_bar_description_more = Система: строка заголовка системы или что-то подобное Skwir, где система ничего не рисует (GNOME). Компактный: тонкая полоска с надписью Skwir на рамке, название посередине. В верхнем ряду: кнопки на концах верхнего ряда Skwir, пустые части которых перемещают окно, как это есть в приложениях GNOME. Автоматически — это строка заголовка системы, где она рисуется, и верхняя строка, где она не отображается.

settings_title_changed = Изменено тобой

settings_title_custom_actions = Пользовательские действия

settings_title_exclusions = Исключения

settings_title_general = Общий

settings_title_index = Индекс

settings_title_keyboard = Клавиатура

settings_title_media = Фотографии и медиа

settings_title_network = Сеть

settings_title_notes = Теги и заметки

settings_title_plugins = Плагины

settings_title_privacy = Конфиденциальность

settings_title_reading = Чтение

settings_title_terminal = Терминал

settings_title_views = Папки и представления

settings_unfolded_state = Страницы настроек развернуты, чтобы показать все их настройки

settings_up_button = Показать кнопку «Вверх»

settings_up_button_description = Показать после «Назад и вперед»: он переходит в папку, в которой находится показанный файл, или в место перед ним в его следе, как это делает Alt+Up.

settings_up_button_description_more = Off, туда идет предпоследний участок пути.

settings_wrap_lines = Перенос линий

settings_wrap_lines_description = Перенесите длинные строки текстового файла на панель, номер строки будет указан в ее первой строке.

settings_wrap_lines_description_more = Выключенные, они идут боком, и панель прокручивается вместе с ними.

shell_address = Адрес

shell_address_placeholder = Путь, запрос:… или местоположение

shell_cannot_rename = Это нельзя переименовать

shell_compared_differs = { $what } отличается от скопированного

shell_compared_differs_text = Текст отличается от скопированного

shell_compared_nothing = Никакой { $what } не копируется для сравнения

shell_compared_nothing_text = Никакой текст не копируется для сравнения с

shell_compared_same = { $what } — это тот, который скопирован

shell_compared_same_text = Текст тот, который скопирован

shell_copied_text = Скопированный текст

shell_copied_what = Скопировано { $what }

shell_find = Находить

shell_find_before = Найти раньше

shell_find_none = Ни одно имя не содержит { $pattern }

shell_find_nothing = Больше ничего не найдено: сначала нажмите /

shell_hidden_shown = Отображаются скрытые файлы, среди них { $name }

shell_new_file_accept = Создавать

shell_new_file_placeholder = Имя файла или имя папки, оканчивающееся на /

shell_new_file_title = Новый файл

shell_new_folder_accept = Создавать

shell_new_folder_placeholder = Имя папки

shell_new_folder_title = Новая папка

shell_no_other_pane = Другой панели нет: сначала разделите окно

shell_no_player = Ничего не воспроизводится и не готово к воспроизведению

shell_no_such_part = Ни одна часть окна не называется { $part }

shell_no_view = просмотр не зарегистрирован

shell_not_carried_out = ui.{ $command } здесь не выполняется

shell_nothing_new = Здесь нельзя сделать ничего нового

shell_nothing_selected = Сначала выберите файл или папку

shell_placeholder_said = { $title }. { $detail }

shell_preview_takes_no_keys = То, что показывает предварительный просмотр, не требует ключей

shell_quit_one_waits_for_server = Операция ожидает повторного ответа от сервера, чтобы продолжиться сама по себе. Skwir может дождаться его без окна, а затем выйти. Или остановись сейчас: оно не продолжается, и то, что закончилось, остается.

shell_quit_waits_for_server = { $action }: эта операция ожидает повторного ответа от сервера и продолжается сама по себе. Skwir может дождаться его без окна, а затем выйти. Или остановись сейчас: оно не продолжается, и то, что закончилось, остается.

shell_rename_accept = Переименовать

shell_rename_one = выберите ровно одну запись для переименования

shell_rename_placeholder = Новое имя

shell_rename_title = Переименовать

shell_renamed_both = { $unhid }. { $left }

shell_renamed_filtered = {
    $count ->
    [1] { $name } переименован, но фильтр его не учитывает.
   *[other] Переименованные элементы { $count } не учитываются фильтром.
    }

shell_renamed_not_shown = {
    $count ->
    [1] { $name } переименован, но здесь не показан.
   *[other] Переименованные элементы { $count } здесь не отображаются.
    }

shell_reveal_gone = { $name } там нет

shell_reveal_not_here = Skwir не следует по ссылке на другую машину или диск, который еще не подключен

shell_text_size = { $part }: { $size }

shell_unknown_view = неизвестный вид `{ $view }`

shortcuts_all = Все ярлыки…

shortcuts_close = Закрывать

shortcuts_continued = { $heading }, продолжение

shortcuts_elsewhere = В другом месте

shortcuts_filter = Фильтровать по действию или ключам

shortcuts_none = Ни один ярлык не соответствует { $query }.

shortcuts_tip = Совет: нажмите { $keys } для { $action }. F1 перечисляет клавиши того места, где вы находитесь.

shortcuts_title = Ярлыки здесь

sidebar_eject = Извлечь { $place }

sidebar_fold = Складывать

sidebar_folders_fold_all = Сложить все

sidebar_folders_follow = Развернуть в показанную папку

sidebar_folders_in_section = В своем разделе

sidebar_folders_not_shown = Выключенный

sidebar_folders_under_places = Под каждым местом

sidebar_folders_way = Дерево папок

sidebar_hid = Спрятал { $place } с боковой панели

sidebar_hid_undo = Отменить

sidebar_kept_by_owner = { $place } хранится на боковой панели его владельцем: его меню это упорядочивает

sidebar_move_down = Вниз

sidebar_move_up = Двигаться вверх

sidebar_name = Боковая панель

sidebar_place_gone = Этого места больше нет на боковой панели

sidebar_rename_accept = Переименовать

sidebar_rename_placeholder = Имя (пусто: { $own })

sidebar_rename_title = Переименуйте { $place } на боковой панели

sidebar_reset_section = Сброс { $section }

sidebar_reset_sections = Сбросить разделы

sidebar_root_home = Домашняя папка
    .accusative = Домашнюю папку
    .dative = Домашней папке
    .gender = feminine
    .genitive = Домашней папки
    .instrumental = Домашней папкой
    .locative = Домашней папке
    .nominative = Домашняя папка

sidebar_show_folders = Дерево папок

sidebar_space = { $free } без { $total }

sidebar_tag_tip = { $tag } · Shift+клик: только то, что есть · Alt+клик: в этой папке

sidebar_too_narrow = Окно слишком узкое для боковой панели

sidebar_unfold = Развернуть

sizes_code = Текст кода

sizes_files = Текст файлов

sizes_interface = Размер текста

sizes_reading = Чтение текста

sizes_step = { $step }%

status_and = { $said }, { $fact }

status_as_of = индекс по состоянию на { $when }

status_as_of_index = начиная с { $index }

status_as_of_index_tip = Нашел в { $index }, о последнем обновлении которого сказать невозможно: что было сделано, переименовано или удалено, т.к. в этом ответе нет.

status_as_of_tip = Найден в { $index }, последний раз обновлен { $when }: что было сделано, переименовано или удалено с тех пор, нет в этом ответе.

status_checked = индекс проверен { $when }

status_checked_tip = Нашел в { $index }, который сравнил то, что знал, с папками { $when }.

status_copied = {
    $count ->
    [one] Элемент { $count } скопирован
    [few] { $count } объекта скопированы
    [many] { $count } элементов скопировано
   *[other] Элементы { $count } скопированы
    }

status_cut = {
    $count ->
    [one] { $count } вырезанный элемент
    [few] { $count } элемента вырезаны
    [many] { $count } элементов вырезано
   *[other] { $count } элементы вырезаны
    }

status_excluded = {
    $count ->
    [one] { $count } исключен
    [few] { $count } исключено
    [many] { $count } исключено
   *[other] { $count } исключен
    }

status_excluded_tip = Файлы и папки, которые вы не включили в исключения (Настройки > Исключения), были пройдены мимо: исключено: да, их тоже ищет

status_folded = {
    $count ->
    [one] { $count } в сложенном виде
    [few] { $count } сложенных
    [many] { $count } сложенных
   *[other] { $count } в сложенном виде
    }

status_folded_tip = Файлы в свернутых группах: шеврон заголовка или справа от него снова открывает группу

status_items = {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

status_items_weigh = { $items } · { $size }

status_left_out_of_index = остался вне { $index }

status_left_out_of_index_tip = Найден в { $index }, в котором эта папка отсутствует: того, что он не прочитал, нет в этом ответе.

status_live = индекс актуальный

status_live_tip = Находится в { $index }, который следует за каждым изменением: этот ответ — файлы такими, какие они есть сейчас.

status_loading = Загрузка…

status_loading_items = Загрузка… {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

status_looking = { $items } · Заглядываем в папки…

status_more_may_match = больше может совпадать

status_more_may_match_gone_tip = {
    $count ->
    [one] До того, как { $index } перестал отвечать, был просмотрен только ближайший по смыслу файл { $count }, а файлы за ним также могут соответствовать остальной части поиска.
    [few] Прежде чем { $index } перестал отвечать, были просмотрены только { $count } ближайших по смыслу файла, а файлы после них также могут соответствовать остальной части поиска.
    [many] Прежде чем { $index } перестал отвечать, были просмотрены только { $count } ближайших по смыслу файлов, а файлы после них также могут соответствовать остальной части поиска.
   *[other] Прежде чем { $index } перестал отвечать, были просмотрены только ближайшие по смыслу файлы { $count }, а файлы после них также могут соответствовать остальной части поиска.
    }

status_more_may_match_tip = {
    $count ->
    [one] Был просмотрен только ближайший по смыслу файл { $count }, а файлы за ним также могут соответствовать остальной части поиска: найдите папку меньшего размера или опишите то, что вы ищете, другими словами, чтобы найти их.
    [few] Были просмотрены только { $count } ближайших по смыслу файла, а файлы за ними также могут соответствовать остальной части поиска: выполните поиск в папке меньшего размера или другими словами опишите то, что вы ищете, чтобы найти их.
    [many] Были просмотрены только { $count } ближайших по смыслу файлов, а файлы за ними также могут соответствовать остальной части поиска: выполните поиск в папке меньшего размера или опишите то, что вы ищете, другими словами, чтобы найти их.
   *[other] Были просмотрены только ближайшие по смыслу файлы { $count }, а файлы за ними также могут соответствовать остальной части поиска: выполните поиск в папке меньшего размера или опишите то, что вы ищете, другими словами, чтобы найти их.
    }

status_no_index = нет индекса

status_not_covered = частично прочитано { $index }

status_not_covered_tip = Нашел в { $index }, который не читал всю эту папку: того, что он не читал, нет в этом ответе.

status_not_read_yet = еще не прочитан { $index }

status_not_read_yet_tip = Нашел в { $index }, который еще не читал эту папку: того, что он не читал, нет в этом ответе.

status_nothing_to_paste = Нечего вставлять

status_open_setting = Открыть настройку

status_pending_keys_tip = Вставьте { $keys }. Нажмите, чтобы забыть.

status_pending_tip = Нажмите, чтобы забыть.

status_proposals = {
    $plans ->
    [one] { $plans } предложение на рассмотрение
    [few] { $plans } предложения на рассмотрение
    [many] { $plans } предложений на рассмотрение
   *[other] { $plans } предложения для рассмотрения
    }

status_proposals_questions = {
    $plans ->
    [one] { $plans } предложение
    [few] { $plans } предложения
    [many] { $plans } предложений
   *[other] { $plans } предложения
    } пересмотреть · {
    $questions ->
    [one] { $questions } вопрос
    [few] { $questions } вопроса
    [many] { $questions } вопросов
   *[other] { $questions } вопросы
    }

status_questions = {
    $questions ->
    [one] { $questions } вопрос
    [few] { $questions } вопроса
    [many] { $questions } вопросов
   *[other] { $questions } вопросы
    }

status_reading = { $items } · Читаю…

status_reading_files = { $items } · Чтение {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }…

status_reading_order = { $items } · Читаю… { $read } из { $asked }

status_results = {
    $count ->
    [one] { $count } результат
    [few] { $count } результата
    [many] { $count } результатов
   *[other] { $count } результаты
    }

status_searching = Идет поиск… {
    $count ->
    [one] { $count } результат
    [few] { $count } результата
    [many] { $count } результатов
   *[other] { $count } результаты
    }

status_selected = {
    $count ->
    [one] { $count } выбрано
    [few] { $count } выбрано
    [many] { $count } выбрано
   *[other] { $count } выбрано
    }

status_selected_weigh = {
    $count ->
    [one] { $count } выбрано
    [few] { $count } выбрано
    [many] { $count } выбрано
   *[other] { $count } выбрано
    } · { $size }

status_shown_of = {
    $count ->
    [one] { $count }
    [few] { $count }
    [many] { $count }
   *[other] { $count }
    } из {
    $total ->
    [one] { $total } элемент
    [few] { $total } элемента
    [many] { $total } элементов
   *[other] { $total } элементы
    }

status_sweep_deselecting = Отмена выбора при перемещении курсора

status_sweep_deselecting_keys = Отмена выбора при движении курсора · { $keys } для остановки

status_sweep_selecting = Выбор при движении курсора

status_sweep_selecting_keys = Выбор при движении курсора · { $keys } для остановки

status_tally = { $what }: { $count }

status_unread = {
    $count ->
    [one] Файл { $count } не читается
    [few] { $count } файла не читаются
    [many] { $count } файлов не прочитаны
   *[other] Файлы { $count } не читаются
    }

status_unread_tip = Файлы здесь, которые индекс содержимого не смог прочитать, больше, чем самый большой файл (Настройки > Индекс) или чтение не удалось: этот поиск не исследовал их. Когда индекс заполнен, файлы, для которых в нем нет места, также не читаются.

style_own = Собственный Skwir

suggestions_place_filtered = { $location } · { $filter }

suggestions_switch_tab = Переключиться на вкладку

tabs_close = Закрыть вкладку

tabs_new = Новая вкладка

tabs_split = { $first } и { $second }

tabs_split_many = { $places }

tabs_strip = Вкладки

tag_editor_add = Добавить { $tag }

tag_editor_add_named = Добавить { $tags }

tag_editor_add_several = Добавить { $tags }

tag_editor_added = добавлен

tag_editor_apply = Применять

tag_editor_apply_tip = Применить ({ $keys })

tag_editor_cancel = Отмена

tag_editor_color_automatic = Автоматический

tag_editor_enter_applies = Ввод в пустое поле применяется

tag_editor_list = Теги

tag_editor_more = +{ $count }

tag_editor_name = Редактор тегов

tag_editor_no_tags = нет тегов

tag_editor_none_yet = Тегов пока нет: введите один и нажмите Enter

tag_editor_on_some = {
    $count ->
    [one] на { $count } из { $items }
    [few] на { $count } из { $items }
    [many] { $count } числа { $items }
   *[other] на { $count } из { $items }
    }

tag_editor_placeholder = Отфильтруйте или введите новый тег

tag_editor_removed = удаленный

tag_editor_said_tagged = с тегом { $tags }

tag_editor_said_tagged_rated = с тегом { $tags }; { $stars }

tag_editor_stars = {
    $halves ->
    [1] ½ звезды
    [3] 1½ звезды
    [5] 2½ звезды
    [7] 3½ звезды
    [9] 4½ звезды
   *[other] {
                    $stars ->
                    [one] Звезда { $stars }
                    [few] { $stars } звезды
                    [many] { $stars } звезд
                   *[other] { $stars } звезды
                    }
    }

tag_editor_tags_off = теги отключены: включите плагин тегов в настройках

tag_editor_title = {
    $count ->
    [1] Теги { $name }
   *[other] Теги элементов { $count }
    }

tag_editor_unreadable = нечитаемые теги

tags_strip_more_named = { $tags }

terminal_did_not_start = Терминал не запустился: { $error }

terminal_name = Терминал

terminal_no_link = Нет ссылки на экране терминала

terminal_no_such_label = Ни одна ссылка не имеет такого ярлыка

terminal_nothing_selected = Ничего не выбрано

terminal_open_first = Сначала откройте терминал

terminal_open_first_keys = Сначала откройте терминал ({ $keys })

terminal_open_plugins = Открытые плагины

terminal_plugin_off = Терминал представляет собой плагин, и он выключен

text_copied_first = Скопировал первый { $size }

text_no_line = В файле нет строки { $line }

text_no_match = Нет совпадений в файле

text_no_match_yet = Пока нет совпадений в подсчете

timeline_bucket = {
    $bucket ->
    [day] день
    [week] неделя
    [month] месяц
   *[year] год
    }

timeline_bucket_tip = Бар для каждого {
    $bucket ->
    [day] день
    [week] неделя
    [month] месяц
   *[year] год
    }

timeline_bucket_tip_windowed = Бар для каждого {
    $bucket ->
    [day] день
    [week] неделя
    [month] месяц
   *[year] год
    }: слишком много для полосы, показано по частям, при этом колесо и стрелки движутся

timeline_by_files = файлы

timeline_by_files_tip = Бары высотой, соответствующей количеству файлов

timeline_by_size = размер

timeline_by_size_tip = Бары высотой, соответствующей размеру их файлов

timeline_counting = подсчет…

timeline_date_accessed = доступ

timeline_date_created = созданный

timeline_date_modified = модифицированный

timeline_date_taken = взятый

timeline_date_tip = В какое время отсчитываются бары

timeline_dated = {
    $count ->
    [one] { $count } от даты
    [few] { $count } от
    [many] { $count } датировано
   *[other] { $count } от даты
    }

timeline_days = { $first } → { $last }

timeline_earlier_files = {
    $count ->
    [one] { $count } файл ранее
    [few] { $count } файла ранее
    [many] { $count } файлов ранее
   *[other] { $count } файлы ранее
    }

timeline_far_outside = {
    $count ->
    [one] { $count } далеко снаружи
    [few] { $count } далеко снаружи
    [many] { $count } далеко снаружи
   *[other] { $count } далеко снаружи
    }

timeline_holds = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }, { $size }

timeline_holds_selected = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }, { $size }, {
    $selected ->
    [one] { $selected } выбрано
    [few] { $selected } выбрано
    [many] { $selected } выбрано
   *[other] { $selected } выбрано
    }

timeline_how = щелкните или перетащите по полосам, чтобы просмотреть их файлы

timeline_later_files = {
    $count ->
    [one] { $count } файл позже
    [few] { $count } файла спустя
    [many] { $count } файлов спустя
   *[other] { $count } файлы позже
    }

timeline_no_data = нет данных

timeline_pan_earlier = Ранее {
    $bucket ->
    [day] дни
    [week] недели
    [month] месяцы
   *[year] годы
    }

timeline_pan_later = Позже {
    $bucket ->
    [day] дни
    [week] недели
    [month] месяцы
   *[year] годы
    }

timeline_said = { $date } от {
    $bucket ->
    [day] день
    [week] неделя
    [month] месяц
   *[year] год
    }, { $info }. Влево и вправо переходят от такта к такту, Shift расширяет, Enter перечисляет файлы

timeline_selected = {
    $count ->
    [one] { $count } выбрано
    [few] { $count } выбрано
    [many] { $count } выбрано
   *[other] { $count } выбрано
    }

timeline_short_count = {
    $power ->
    [3] { $n }k
    [6] { $n }M
    [9] { $n }B
    [12] { $n }T
   *[other] { $n }×10^{ $power }
    }

timeline_subtree = поддерево

timeline_subtree_tip = Посчитайте файлы папок внутри тоже

timeline_title = Хронология

timeline_undated = {
    $count ->
    [one] { $count } без даты
    [few] { $count } без даты
    [many] { $count } без даты
   *[other] { $count } без даты
    }

timeline_week_of = Неделя { $date }

timeline_when_created = При создании

timeline_when_modified = При изменении

timeline_when_opened = Когда последний раз открывался

timeline_when_taken = Когда снято (фото и видео)

title_bar_automatic = Автоматический

title_bar_close = Закрыть окно

title_bar_compact = Компактный

title_bar_maximize = Развернуть окно

title_bar_minimize = Свернуть окно

title_bar_refused = Здесь рабочий стол сохраняет собственную рамку вокруг окон, что бы ни попросил Skwir: «Компактировать» и в верхнем ряду нарисуйте внутри него панель Skwir, ее углы, тень и края рабочего стола. Если на рабочем столе также отображается строка заголовка, выберите «Автоматически».

title_bar_restore = Окно восстановления

title_bar_system = Система

title_bar_top_row = В верхнем ряду

title_bar_unsupported = У оконного менеджера есть собственная строка заголовка: наборщик не запускается или он не может оставить кадр Skwir

title_bar_window_title = { $place } — skwir

toast_already_as_asked = { $name } уже был как просили

toast_already_done = { $title }: уже сделано

toast_already_gone = {
    $count ->
    [1] { $name } уже не было
   *[other] Предметы { $count } уже пропали
    }

toast_already_in = {
    $count ->
    [1] { $name } уже был в { $folder }
   *[other] Элементы { $count } уже были в { $folder }.
    }

toast_already_named = {
    $count ->
    [1] { $name } уже назывался { $to }.
   *[other] Предметы { $count } уже имели свои названия.
    }

toast_already_restored = {
    $count ->
    [1] { $name } уже восстановлен
   *[other] Предметы { $count } уже восстановлены.
    }

toast_already_swapped = { $first } и { $second } уже были заменены местами

toast_already_there = { $name } уже был там

toast_already_undone = Уже отменено: { $title }

toast_also_as_asked = { $name } уже был как просили

toast_also_done = {
    $count ->
    [one] { $count } уже готово
    [few] { $count } уже сделаны
    [many] { $count } уже сделано
   *[other] { $count } уже были готовы.
    }

toast_also_gone = {
    $count ->
    [1] { $name } уже не было
   *[other] { $count } уже не было
    }

toast_also_link_there = {
    $count ->
    [1] ссылка на { $name } уже была там
   *[other] { $count } уже были там
    }

toast_also_made_there = { $name } уже был там

toast_also_named = {
    $count ->
    [1] { $name } уже назывался { $to }.
   *[other] У { $count } уже были свои имена
    }

toast_also_restored = {
    $count ->
    [1] { $name } уже восстановлен
   *[other] { $count } уже восстановлены
    }

toast_also_swapped = { $first } и { $second } уже были заменены местами

toast_also_there = {
    $count ->
    [1] { $name } уже был там
   *[other] { $count } уже были там
    }

toast_also_undone = часть уже была отменена

toast_bar_bytes = { $done } из { $whole }

toast_bar_items = {
    $finished ->
    [one] { $finished } из {
                  $count ->
                  [one] { $count } элемент
                  [few] { $count } элемента
                  [many] { $count } элементов
                 *[other] { $count } элементы
                  }
    [few] { $finished } из {
                  $count ->
                  [one] { $count } элемент
                 *[other] { $count } элементы
                  }
    [many] { $finished } из {
                   $count ->
                   [one] { $count } элемент
                  *[other] { $count } элементы
                   }
   *[other] { $finished } из {
                    $count ->
                    [one] { $count } элемент
                    [few] { $count } элемента
                    [many] { $count } элементов
                   *[other] { $count } элементы
                    }
    }

toast_bar_items_bytes = {
    $finished ->
    [one] { $finished } из {
                  $count ->
                  [one] { $count } элемент
                  [few] { $count } элемента
                  [many] { $count } элементов
                 *[other] { $count } элементы
                  }
    [few] { $finished } из {
                  $count ->
                  [one] { $count } элемент
                 *[other] { $count } элементы
                  }
    [many] { $finished } из {
                   $count ->
                   [one] { $count } элемент
                  *[other] { $count } элементы
                   }
   *[other] { $finished } из {
                    $count ->
                    [one] { $count } элемент
                    [few] { $count } элемента
                    [many] { $count } элементов
                   *[other] { $count } элементы
                    }
    } · { $done } из { $whole }

toast_bar_items_moved = {
    $finished ->
    [one] { $finished } из {
                  $count ->
                  [one] { $count } элемент
                  [few] { $count } элемента
                  [many] { $count } элементов
                 *[other] { $count } элементы
                  }
    [few] { $finished } из {
                  $count ->
                  [one] { $count } элемент
                 *[other] { $count } элементы
                  }
    [many] { $finished } из {
                   $count ->
                   [one] { $count } элемент
                  *[other] { $count } элементы
                   }
   *[other] { $finished } из {
                    $count ->
                    [one] { $count } элемент
                    [few] { $count } элемента
                    [many] { $count } элементов
                   *[other] { $count } элементы
                    }
    } · { $done }

toast_cancelled_after = Отменено. { $done }

toast_cancelled_before = { $title }: отменено до того, как что-либо было сделано

toast_close = Закрывать

toast_copied = {
    $count ->
    [1] Скопировано { $name } в { $folder }.
   *[other] Элементы { $count } скопированы в { $folder }.
    }

toast_copy_failed = Не удалось скопировать { $name } в { $folder }: { $why }

toast_could_not = Не удалось { $what }: { $why }

toast_create_failed = Не удалось создать { $name }: { $why }

toast_create_folder_failed = Не удалось создать папку { $name }: { $why }

toast_created = Создано { $name }

toast_created_folder = Создал папку { $name }

toast_delete_failed = Не удалось удалить { $name }: { $why }

toast_deleted = {
    $count ->
    [1] Удален { $name } навсегда.
   *[other] Элементы { $count } удалены навсегда.
    }

toast_deleted_kept = {
    $count ->
    [1] Удален { $name } (в { $trash })
   *[other] Удалены элементы { $count } (в { $trash })
    }

toast_done_and_found = { $done }; { $found }

toast_done_items = { $title } ({
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    })

toast_done_then_said = { $done }. { $said }

toast_failed = { $title }: { $error }

toast_folder_already_there = Папка { $name } уже была там

toast_goes_on = { $said }. Это продолжается само по себе, как только сервер снова ответит

toast_joined = { $said }. { $then }

toast_link_already_in = {
    $count ->
    [1] Ссылка на { $name } уже была в { $folder }.
   *[other] Ссылки { $count } уже были в { $folder }.
    }

toast_link_failed = Не удалось сделать ссылку на { $name } в { $folder }: { $why }

toast_linked = {
    $count ->
    [1] Сделал ссылку на { $name } в { $folder }
   *[other] Сделаны ссылки { $count } в { $folder }.
    }

toast_move_failed = Не удалось переместить { $name } в { $folder }: { $why }

toast_move_not_ended = Не удалось завершить перемещение { $name }: { $why }

toast_moved = {
    $count ->
    [1] { $name } перемещён в { $folder }.
   *[other] Элементы { $count } перенесены в { $folder }.
    }

toast_moved_in = { $done } ({ $size } в { $took })

toast_moved_where_pasted = {
    $count ->
    [1] { $name } перемещён туда, куда он был вставлен.
   *[other] Элементы { $count } перемещены туда, куда они были вставлены.
    }

toast_nothing_to_do = { $title }: делать нечего

toast_pace = { $speed } · { $left }

toast_pace_then_sent = { $speed } · затем отправляется на сервер

toast_quit = { $what } { $how }

toast_quit_about_to_begin = Изменения вот-вот начнутся.

toast_quit_how = {
    $running ->
    [1] {
                $waiting ->
                [0] Skwir может завершить работу без окна, а затем выйти. Или остановись сейчас: то, что было закончено, остается, то, что было в середине, возвращается обратно.
                [one] Skwir может завершить его, а операция { $waiting }, ожидающая после него, без своего окна, затем выйти. Или остановись сейчас: то, что было закончено, остается, то, что было в середине, возвращается обратно.
                [few] Skwir может завершить его, и две операции, ожидающие после него, без окна, затем выйти. Или остановись сейчас: то, что было закончено, остается, то, что было в середине, возвращается обратно.
                [many] Skwir может завершить его, и { $waiting } операций, ожидающих после него, без окна, затем выйти. Или остановись сейчас: то, что было закончено, остается, то, что было в середине, возвращается обратно.
               *[other] Skwir может завершить его, а операции { $waiting }, ожидающие после него, без его окна, затем завершить работу. Или остановись сейчас: то, что было закончено, остается, то, что было в середине, возвращается обратно.
                }
   *[other] {
                    $waiting ->
                    [0] Skwir может завершить их без окна, а затем выйти. Или остановитесь сейчас: то, что они закончили, останется, то, что было в середине, заберётся обратно.
                    [one] Skwir может завершить их, а ожидающая после них операция { $waiting } без своего окна, а затем завершить работу. Или остановитесь сейчас: то, что они закончили, останется, то, что было в середине, заберётся обратно.
                    [few] Skwir может завершить их и две операции, ожидающие после них, без окна, а затем выйти. Или остановитесь сейчас: то, что они закончили, останется, то, что было в середине, заберётся обратно.
                    [many] Skwir может завершить их и { $waiting } операций, ожидающих после них, без своего окна, а затем выйти. Или остановитесь сейчас: то, что они закончили, останется, то, что было в середине, заберётся обратно.
                   *[other] Skwir может завершить их, а операции { $waiting }, ожидающие после них, без своего окна, а затем выйти. Или остановитесь сейчас: то, что они закончили, останется, то, что было в середине, заберётся обратно.
                    }
    }

toast_quit_paused = { $title } приостановлен.

toast_quit_paused_beside = { $title } приостановлен, и {
    $count ->
    [one] { $count } другая операция
    [few] еще { $count } операции
    [many] еще { $count } операций
   *[other] { $count } другие операции
    } рядом с ним.

toast_quit_running = { $title } все еще работает.

toast_quit_running_beside = { $title } все еще работает, и {
    $count ->
    [one] { $count } другая операция
    [few] еще { $count } операции
    [many] еще { $count } операций
   *[other] { $count } другие операции
    } рядом с ним.

toast_redo = Повторить

toast_rename_failed = Не удалось переименовать { $name } в { $to }: { $why }

toast_renamed = {
    $count ->
    [1] { $name } переименован в { $to }.
   *[other] Переименованы элементы { $count }.
    }

toast_restore_failed = Не удалось восстановить { $name }: { $why }

toast_restored = {
    $count ->
    [1] Восстановлен { $name }
   *[other] Восстановлены элементы { $count }.
    }

toast_retry = Повторить попытку

toast_said_then = { $said }. { $then }

toast_sending = {
    $count ->
    [0] отправка на сервер
    [one] отправка файла { $count } на сервер
    [few] отправка { $count } файлов на сервер
    [many] отправка { $count } файлов на сервер
   *[other] отправка файлов { $count } на сервер
    }

toast_sending_opening = {
    $count ->
    [0] Отправка на сервер
    [one] Отправка файла { $count } на сервер
    [few] Отправка { $count } файлов на сервер
    [many] Отправка { $count } файлов на сервер
   *[other] Отправка файлов { $count } на сервер
    }

toast_show = Показывать

toast_starts = Начинается

toast_starts_after = начинается

toast_then_sent = затем отправляется на сервер

toast_then_stopped = { $done }, затем остановился: { $error }

toast_trash_failed = Не удалось переместить { $name } в корзину: { $why }

toast_trashed = {
    $count ->
    [1] { $name } перемещён в корзину.
   *[other] Элементы { $count } перемещены в корзину.
    }

toast_undid = Отменено: { $title }

toast_undo = Отменить

toast_waits_for = Ждет { $action }

toast_waits_for_after = ждет { $action }

toast_waits_for_disk = Жду диск

toast_waits_for_disk_after = ждет диск

toast_waits_for_everything = Ожидает того, что было задано перед этим

toast_waits_for_everything_after = ждет того, что было задано перед этим

toast_waits_for_room = {
    $count ->
    [one] Ожидает завершения работы { $count }.
    [few] Ожидает завершения одного из двух запущенных
    [many] Ожидает завершения одного из { $count } запущенных
   *[other] Ожидает завершения одного из запущенных { $count }.
    }

toast_waits_for_room_after = {
    $count ->
    [one] ждет завершения работы { $count }
    [few] ждет завершения одного из двух запущенных
    [many] ждет, пока закончится один из { $count } запущенных
   *[other] ждет завершения одного из запущенных { $count }
    }

toast_waits_for_server = Ждет сервер

toast_waits_for_server_after = ждет сервер

toolbar_title_keys = { $title } · { $keys }

toolbar_title_value = { $title }: { $value }

typenames_block_device = Блокировать устройство

typenames_broken_link = Неработающая ссылка

typenames_char_device = Устройство персонажа

typenames_folder = Папка

typenames_kind_archive = Архив

typenames_kind_audio = Аудио

typenames_kind_document = Документ

typenames_kind_folder = Папка

typenames_kind_font = Шрифт

typenames_kind_image = Изображение

typenames_kind_other = Другой

typenames_kind_presentation = Презентация

typenames_kind_program = Программа

typenames_kind_spreadsheet = электронная таблица

typenames_kind_text = Текст

typenames_kind_video = Видео

typenames_pipe = Трубка

typenames_socket = Розетка

ui_menu_bar_edit = Редактировать

ui_menu_bar_file = Файл

ui_menu_bar_go = Идти

ui_menu_bar_help = Помощь

ui_menu_bar_services = Услуги

ui_menu_bar_view = Вид

ui_menu_bar_window = Окно

usage_age_day = в день

usage_age_longer = дольше

usage_age_month = в месяц

usage_age_week = неделя

usage_age_year = год

usage_at_least = ≥ { $said }

usage_calculating = Расчет размеров…

usage_changed = изменен { $when }

usage_changed_within = Изменено внутри

usage_counted_so_far = на данный момент посчитано: { $said }

usage_counting = подсчет…

usage_default_levels = Уровни по умолчанию

usage_default_levels_tip = Уровни по умолчанию

usage_delete_keys = { $keys } удаляет навсегда

usage_detail = { $said }

usage_detail_cache = { $said } · кэш

usage_detail_trash = { $said } · корзина

usage_fewer_levels = Меньше уровней

usage_fewer_levels_tip = Меньше уровней (или Ctrl и колесо)

usage_freed = { $size } освобождается в случае удаления

usage_go_there = дважды щелкните, чтобы перейти туда

usage_hidden_items = {
    $count ->
    [one] { $count } скрытый элемент
    [few] { $count } скрытых элемента
    [many] { $count } скрытых элементов
   *[other] { $count } скрытые элементы
    }

usage_how = Нажмите, чтобы выбрать · дважды щелкните, чтобы открыть · Ctrl и колесо для увеличения или уменьшения количества уровней

usage_in_cache = в кэше, который его программа создает снова при необходимости

usage_in_trash = в Корзине: очистка освобождает это

usage_incomplete = неполный

usage_is_cache = кеш, который его программа создает снова при необходимости

usage_kind_share = { $kind } { $share }

usage_legend_kind = { $kind } { $size }

usage_levels = {
    $count ->
    [one] Уровень { $count }
    [few] { $count } уровня
    [many] { $count } уровней
   *[other] Уровни { $count }
    }

usage_mode_age = Возраст

usage_mode_age_tip = Блоки окрашены в соответствии с датой их последнего изменения

usage_mode_files = Файлы

usage_mode_files_tip = Блоки размером с файлы, которые они содержат

usage_mode_size = Размер

usage_mode_size_tip = Блоки размером с комнату, которую они занимают

usage_mode_types = Типы

usage_mode_types_tip = Блоки окрашены в зависимости от типа файлов, которые их заполняют

usage_more_levels = Больше уровней

usage_more_levels_tip = Больше уровней (или Ctrl и колесо)

usage_one_of_names = {
    $count ->
   *[other] одно из имен { $count } своего файла
    }

usage_other_files = Другие файлы

usage_other_items = {
    $count ->
    [one] { $count } другой товар
    [few] еще { $count } элемента
    [many] { $count } других элементов
   *[other] { $count } другие элементы
    }

usage_recalculate = Пересчитать размеры

usage_reclaimable = { $size } этого в кэшах и Корзине

usage_scanning = Сканирование…

usage_scanning_read = Сканирование… {
    $count ->
    [one] Папка { $count }
    [few] { $count } папки
    [many] { $count } папок
   *[other] Папки { $count }
    } читать

usage_see_all = дважды щелкните, чтобы просмотреть все элементы в списке

usage_share = { $percent }%

usage_share_below = <{ $percent }%

usage_share_of = { $share } из { $folder }

usage_share_of_files = { $share } файлов в { $folder }

usage_show_hidden = дважды щелкните, чтобы показать скрытые файлы

usage_sizes = { $size } · { $alloc } на диске

usage_smaller_items = {
    $count ->
    [one] { $count } меньший элемент
    [few] { $count } меньших элемента
    [many] { $count } элементов поменьше
   *[other] { $count } мелкие элементы
    }

usage_striped = Полосатые блоки все еще подсчитываются · пропорции будут меняться по мере поступления размеров

usage_summary_counted = На данный момент насчитано: { $size }

usage_summary_reclaimable = { $size } в кэшах и Корзине

usage_trash_frees_nothing = Перемещение в корзину не освобождает места, пока она не будет очищена

usage_trash_keys_frees_nothing = { $keys } перемещается в корзину, которая не освобождает места, пока не будет очищена

usage_unavailable = Использование доступно для папок файловой системы

usage_updating = обновление…

usage_within = { $what } в { $trail }

viewer_reveal_failed = Skwir не запустился: { $error }

viewer_size_setting = Размер последнего окна просмотра файла (skwir view)

views_arriving_copying = копирование

views_arriving_from = От { $folder }

views_arriving_paused = остановился

views_arriving_said_at = прибытие, { $percent }

views_arriving_said_copying = прибытие, копирование

views_arriving_said_paused = прибыл, остановился на { $percent }

views_arriving_said_starting = прибытие, начало

views_arriving_said_waiting = прибытие, ожидание

views_arriving_starting = начиная

views_arriving_tip_copying = копирую с остальными

views_arriving_tip_landed = на месте

views_arriving_tip_paused = остановился

views_arriving_tip_starting = готовлюсь

views_arriving_tip_waits = ждет своей очереди

views_arriving_waiting = ожидающий

views_board = Доска

views_board_more_groups = {
    $count ->
    [one] { $count } подробнее группа
    [few] еще { $count } группы
    [many] еще { $count } групп
   *[other] { $count } еще группы
    }

views_columns = Столбцы

views_entry_cut = резать

views_entry_described = { $group }; { $said }

views_entry_hidden = скрытый

views_entry_marks = { $marks }

views_entry_only_leads = приводит к тому, что сохраняет фильтр

views_entry_untaken = здесь нельзя выбрать

views_entry_vcs_changed = измененный

views_entry_vcs_conflict = в конфликте

views_entry_vcs_holds_changes = сохраняет изменения

views_entry_vcs_holds_conflict = держит конфликт

views_entry_vcs_holds_new = содержит новые файлы

views_entry_vcs_holds_staged = содержит поэтапные изменения

views_entry_vcs_new = новый

views_entry_vcs_staged = поставленный

views_entry_writing = пишутся

views_grid = Сетка

views_group_arriving = прибытие

views_group_said = { $group }, {
    $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элементы
    }

views_group_said_arriving = { $group }, прибываю

views_group_unknown = Неизвестный

views_list = Список

views_tree = Дерево

views_writing = письмо

window_tag_chooser = Выбор файла

window_tag_main = Главное окно

window_tag_viewer = Просмотрщик файлов

work_told_asks = Skwir нужен ответ

work_told_asks_body = Операция ожидает вашего ответа: откройте Skwir, чтобы дать его.

work_told_finished = {
    $count ->
    [1] Законченный
   *[other] Операции { $count } завершены
    }

work_told_finished_stopped = {
    $finished ->
    [one] { $finished } операция
    [few] { $finished } операции
    [many] { $finished } операций
   *[other] { $finished } операции
    } законченный, {
    $stopped ->
    [one] { $stopped } остановлен
    [few] { $stopped } остановился
    [many] { $stopped } остановился
   *[other] { $stopped } остановлен
    }

work_told_stopped = {
    $count ->
    [1] Остановлено
   *[other] Операции { $count } остановлены
    }

work_told_waits_for_server = Ожидание сервера

work_why_actions = {
    $count ->
    [one] Операция { $count } идет полным ходом
    [few] { $count } операции в стадии реализации
    [many] { $count } операций в стадии реализации
   *[other] { $count } операции продолжаются
    }

work_why_under_way = Операции продолжаются
