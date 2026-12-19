tags_add = Добавить теги

tags_add_description = Добавить теги к заданным записям или выборке (плану)

tags_add_plan = добавлять {
    $count ->
    [1] ярлык
   *[other] теги
    } { $tags }

tags_add_remove_plan = добавлять {
    $added ->
    [1] ярлык
   *[other] теги
    } { $add } и удалите {
    $removed ->
    [1] ярлык
   *[other] теги
    } { $remove }

tags_add_tag_plan = добавить тег { $tag }

tags_all_tags = Все теги

tags_already_called = тег уже называется { $to }

tags_aside_no_name = у него нет имени, а файл рядом с ним назван в честь

tags_aside_other_layout = { $name } у него выложено иначе, чем Мак пишет один, а Skwir не переписывает никакой другой

tags_aside_too_large = { $name } у него больше, чем Skwir переписывает

tags_aside_unreadable = { $name } рядом не читается: { $error }

tags_aside_unwritable = его атрибуты Mac сохраняются в форме, которую Skwir не записывает

tags_aspect_close = Вернуться в папку

tags_aspect_open = Теги этой папки

tags_browse = Теги папки

tags_browse_description = Показывать каждую тег файлов в папке (`in`, абсолютный путь) как места для просмотра, каждую папку со своими файлами: папку, которую панель показывает, если она опущена, или ту, в которой находится местоположение тега или поиск; с `toggle` и без папки местоположение тега вместо этого возвращается в свою папку

tags_browse_here = Просматривайте теги здесь

tags_browse_toggle = Теги этой папки или вернуться к ней

tags_category_no_comma = в названии категории нет запятой

tags_change_plan = изменить теги

tags_color = Цвет тега

tags_color_blue = Синий

tags_color_choice = Цвет

tags_color_description = Выберите цвет, который метка носит повсюду, или верните ей тот цвет, который дает ей название

tags_color_from_name = От его названия

tags_color_green = Зеленый

tags_color_not_saved = Цвет тега не был сохранен: { $error }

tags_color_one_of = цвет тега — один из { $colors }

tags_color_orange = Апельсин

tags_color_pink = Розовый

tags_color_purple = Фиолетовый

tags_color_red = Красный

tags_color_teal = Бирюзовый

tags_color_yellow = Желтый

tags_colors_data = Цвета, выбранные пользователем для тегов, по тегам в нижнем регистре: {"{"} tag = color {"}"}

tags_comment_accept = Сохранять

tags_comment_item = Комментарий…

tags_comment_menu = Меню комментариев

tags_comment_menu_description = Комментарий… контекстного меню, содержащий комментарий выбранной записи

tags_comment_placeholder = Комментарий к выбору (пустое значение удаляет его)

tags_comment_title = Комментарий

tags_counted = Теги засчитаны

tags_counted_description = `{"{"} root, counting, counted, partial {"}"}`: учитываются ли теги файлов в папке `root` (домашняя папка, если она опущена) для своих местоположений тегов, на момент, когда счетчик их покрывает (`counted`, в секундах с начала эпохи), и остаются ли некоторые из них из-за нехватки места (`partial`). Ответы по памяти

tags_delete = Удалить тег везде

tags_delete_description = Возьмите тег (или `tags`) из каждого файла в домашней папке (или `root`), в которой он есть: файлы ищутся на рабочем месте и план предлагается для просмотра

tags_depth_below = С вложенными тегами

tags_depth_here = Этот тег

tags_depth_top_below = Каждый отмеченный файл

tags_depth_top_here = Эти теги

tags_drop = Поместите тег

tags_drop_description = Присвойте файлам, переброшенным или вставленным в местоположение тега (`location`), его тег: выбор панели (`pane`) или `entries`; с `move`, вне местоположения тега, из которого они взяты (панели или `from`). Теги сброшены, заходим в него, план на обзор

tags_drop_on_one = файлам присваивается один тег: поместите их на него

tags_edit = Редактировать теги

tags_edit_description = Добавьте некоторые теги к заданным записям или выделенным и удалите другие, как один план: каждая запись сохраняет свои другие теги

tags_edit_item = Редактировать теги…

tags_empty_tag = Ни один файл здесь не имеет этого тега

tags_empty_tag_detail = Перетащите сюда файлы, чтобы присвоить им тег.

tags_empty_top = Ни один файл здесь не имеет тега

tags_empty_top_detail = Присвойте файлам теги с помощью Теги… в их меню или поместите их на тег на боковой панели.

tags_exclusive = Один тег категории за раз

tags_exclusive_data = Категории, теги которых в файле имеются одновременно: поля, значениями которых являются теги внутри них

tags_exclusive_description = Сделайте так, чтобы категория (`tag`) содержала по одному тегу для каждого файла за раз, поле, значения которого являются его тегами (`on`), или снова несколько

tags_exclusive_not_changed = { $tag } не был изменен: { $error }

tags_exclusive_off = Файл снова может иметь несколько тегов { $tag }

tags_exclusive_on = Теперь файл имеет один тег { $tag } за раз

tags_export = Копирование тега в папку

tags_export_description = Создайте в `dest` папку с файлами, перечисленными в расположении тега (`location`), названную в качестве его тега, с папкой внутри для каждого тега внутри нее: план, предлагаемый для рассмотрения. Что делает тег, добавленный или вставленный в папку

tags_export_one = копируется тег, а не все

tags_export_plan = скопируйте файлы с тегом { $tag } в { $folder }

tags_files_menu = Теги меню выбора

tags_files_menu_description = Подменю «Теги» контекстного меню: теги, которые есть у выбранных файлов, затем закрепленные, каждый проверяется, когда он есть у всех, частично, когда он есть у некоторых, нажатие на него переключает его на всех

tags_files_not_found = Файлы с тегом { $tag } не найдены: { $error }

tags_filter_not_kept = { $done }; его фильтр { $filter } при себе не хранится

tags_finder_limits = рейтинг или цвет тега, отличный от семи в Finder

tags_follow_both_already = { $to } уже был закреплен и раскрашен как {
    $count ->
    [1] { $from } был
   *[other] { $from } были
    }

tags_follow_both_did = оставил { $to } закрепленным и раскрашенным как {
    $count ->
    [1] { $from } был
   *[other] { $from } были
    }

tags_follow_both_will = держите { $to } закрепленным и раскрашенным, как {
    $count ->
    [1] { $from } был
   *[other] { $from } были
    }

tags_follow_color_already = { $to } уже имел цвет {
    $count ->
    [1] У { $from } был
   *[other] У { $from } был
    }

tags_follow_color_did = дал { $to } цвет {
    $count ->
    [1] У { $from } был
   *[other] У { $from } был
    }

tags_follow_color_will = дайте { $to } цвет {
    $count ->
    [1] У { $from } был
   *[other] У { $from } был
    }

tags_follow_pin_already = { $to } уже был закреплен там, где {
    $count ->
    [1] { $from } был
   *[other] { $from } были
    }

tags_follow_pin_did = закреплен { $to }, где {
    $count ->
    [1] { $from } был
   *[other] { $from } были
    }

tags_follow_pin_will = контакт { $to }, где {
    $count ->
    [1] { $from } был
   *[other] { $from } были
    }

tags_follow_unpin_already = {
    $count ->
    [1] { $from } уже был откреплен
   *[other] { $from } уже были откреплены
    }

tags_follow_unpin_did = откреплен {
    $count ->
    [1] { $from }
   *[other] { $from }
    }

tags_follow_unpin_will = открепить {
    $count ->
    [1] { $from }
   *[other] { $from }
    }

tags_give_file_already = У { $name } уже был тег { $tag }

tags_give_file_did = дал { $name } тег { $tag }

tags_give_file_will = дайте { $name } тег { $tag }

tags_in_category_already = эти теги уже есть в { $category }

tags_in_no_category = эти теги не входят ни в одну категорию

tags_include_sub_tags = Включить вложенные теги

tags_index_full = Некоторые файлы с тегами не включены в теги: место, которое им предоставляет Skwir, заполнено

tags_inside_itself = { $tag } не может войти внутрь себя

tags_keep = Закрепите показанный тег

tags_keep_description = Закрепите тег. Местоположение тега на панели показывает: один тег домашней папки, не суженный

tags_keep_forget = Открепить этот тег от боковой панели

tags_keep_one = в сайдбаре сохраняется тег домашней папки, не суженный: закреплено

tags_keep_save = Закрепите этот тег на боковой панели

tags_kind_field = Поле

tags_kind_tag = Ярлык

tags_known = Теги известны

tags_known_description = `{"{"} generation, tags? {"}"}`: каждый тег, который есть у пользователя, каждый раз, из памяти: закрепленные в своем порядке; затем самое последнее данное; затем те, что видны в файлах; затем учитываются те, которые находятся в домашней папке, в первую очередь по большинству файлов. `generation` нумерует их: при запросе с удерживаемым, `tags` не учитывается, пока он актуален

tags_limit_description = Сколько памяти Skwir может выделить для файлов с тегами, около шестнадцати тысяч файлов на мегабайт, для тегов, просматриваемых в виде папок, предложений боковой панели и более быстрого поиска тегов.

tags_limit_description_more = После этого новые файлы с тегами остаются вне папок с тегами, и Skwir говорит об этом.

tags_limit_title = Место для файлов с тегами

tags_list = Список тегов

tags_list_description = Теги, используемые в списке панели, со счетчиками (теги, которые различаются только регистром, считаются за один); с помощью `read` прочитать из файлов, теги которых листинг еще не прочитал

tags_looking_home = Ищем файлы с тегом { $tags } в домашней папке…

tags_looking_in = Ищем файлы с тегом { $tags } в { $root }…

tags_merge_accept = Объединить

tags_merge_ask = Объедините эти теги в один для каждого файла

tags_merge_item = Слиться в одно…

tags_merge_placeholder = Тег, которым они становятся

tags_merge_plan = объединить теги { $tags } в { $to }

tags_merged_into = {
    $merged ->
    [one] В файле { $merged } уже есть { $to } или переименовано несколько тегов: он сохраняет { $to } один раз.
    [few] В двух файлах уже есть { $to } или несколько переименованных тегов: каждый сохраняет { $to } один раз.
    [many] В { $merged } файлах уже был { $to } или несколько переименованных тегов: каждый сохраняет { $to } один раз.
   *[other] В файлах { $merged } уже есть { $to } или несколько переименованных тегов: каждый сохраняет { $to } один раз.
    }

tags_merged_names = {
    $merged ->
    [one] В файле { $merged } было два тега, которые теперь имеют одно и то же имя: этот тег сохраняется один раз.
    [few] В двух файлах было два тега, которые теперь имеют одно и то же имя: каждый сохраняет этот тег один раз.
    [many] У { $merged } файлов было два тега, которые теперь имеют одно и то же имя: каждый сохраняет этот тег один раз.
   *[other] В файлах { $merged } было два тега, которые теперь имеют одно и то же имя: каждый сохраняет этот тег один раз.
    }

tags_move = Переместить тег в категорию

tags_move_accept = Двигаться

tags_move_ask = Перейти в категорию, сохранив названия

tags_move_description = Ставим тег (или `tags`) в категорию `into`, сохраняя свое имя (`Paris` в `Places/France` - `Places/France/Paris`), или вне своей категории без `into`, на каждый файл в домашней папке (или `root`): файлы ищутся по рабочему и предложенному к просмотру плану

tags_move_file_already = { $name } уже был в { $tag }

tags_move_file_did = { $name } перемещен с { $from } на { $tag }

tags_move_file_will = переместить { $name } из { $from } в { $tag }

tags_move_into_plan = переместите тег { $tag } в { $into }

tags_move_item = Перейти в категорию…

tags_move_out_all_item = Выйдите из своих категорий

tags_move_out_item = Выехать из { $category }

tags_move_out_plan = переместите тег { $tag } из категории

tags_move_placeholder = Категория (Места/Франция)

tags_move_several_into_plan = переместите теги { $tags } в { $into }

tags_move_several_plan = переместите теги { $tags }

tags_move_tag_plan = перейти с тега { $from } на тег { $tag }

tags_narrow = Сузить местоположение тега

tags_narrow_deep_only = место тега сужается на `deep`; `{ $facet }` — линза панели (query.narrow)

tags_narrow_description = Показывать в расположении тега на панели все файлы внутри тега (`facet` `deep`), а не только те, которые точно помечены им; `on` false возвращает его, опущено — переключает. Другие теги, виды и годы — это линза панели (`query.narrow`)

tags_needs_name = тегу нужно имя

tags_needs_search = для поиска файлов с тегами требуется плагин поиска

tags_new = Новый тег

tags_new_accept = Создавать

tags_new_ask = Новый тег

tags_new_description = Создайте тег `name` в теге, который показывает местоположение тега (`location`): отображается там, пока файл не будет передан ему

tags_new_in_ask = Новый тег в { $tag }

tags_new_placeholder = Имя

tags_new_verb = Новый тег…

tags_no_comma = в имени тега нет запятой

tags_no_home = нет домашней папки

tags_no_home_to_find = нет домашней папки, в которой можно найти теги

tags_no_rating = Нет рейтинга

tags_no_such_pane = нет такой панели

tags_none_tagged_home = Ни один файл в домашней папке не имеет тега { $tags }

tags_none_tagged_in = Ни один файл в { $root } не имеет тега { $tags }

tags_one_at_a_time = Один тег { $category } за раз

tags_open = Открыть тег

tags_open_description = Показывать файлы домашней папки, имеющие тег, и место для каждого тега внутри него, как это делает закрепленная таблетка, на указанной или активной панели

tags_open_tag = Открыть тег

tags_pane_shows_no_tags = на панели нет тегов

tags_pane_shows_nothing = панель ничего не показывает

tags_pill = Тег здесь

tags_pill_description = Тег боковой панели, нажатый с помощью Shift (`how` `also`: показанные файлы, в которых он тоже есть) или Alt (`here`: его файлы в показанной папке)

tags_pin = Закрепить теги

tags_pin_description = Теги (`tag`, `tags`) оставляйте на боковой панели перед закрепленным тегом `before` или последним; перемещает закрепленные

tags_pin_item = Закрепить на боковой панели

tags_pin_moved = Перемещён тег { $tag }

tags_pinned = {
    $count ->
    [1] Прикрепил тег { $tag } к боковой панели.
   *[other] Закрепленные теги { $count } на боковой панели.
    }

tags_pinned_data = Теги, прикрепленные к боковой панели, в своем порядке

tags_pins = Установить закрепленные теги

tags_pins_back = Верните закрепленные теги на место

tags_pins_description = Закрепите точно `tags`, в их порядке: что происходит при отмене вывода

tags_pins_not_saved = закрепленные теги не сохранились

tags_pins_not_saved_said = Закрепленные теги не сохранились: { $error }

tags_place_menu = Меню тегов

tags_place_menu_description = Элементы контекстного меню для тегов, выбранных в местоположении тега. Ответы по памяти

tags_plan_note_home = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    } в домашней папке; то, что не учитывается в ваших исключениях, не учитывается.

tags_plan_note_home_merged = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    } в домашней папке; то, что не учитывается в ваших исключениях, не учитывается. { $merged }

tags_plan_note_in = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    } в { $root }; то, что не учитывается в ваших исключениях, не учитывается.

tags_plan_note_in_merged = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    } в { $root }; то, что не учитывается в ваших исключениях, не учитывается. { $merged }

tags_plugin_description = Теги, рейтинги и комментарии сохраняются в расширенных атрибутах файлов, без базы данных; откуда были загрузки

tags_plugin_off = плагин Теги отключен

tags_plugin_title = Теги

tags_rating_choice = Рейтинг

tags_remove = Удалить теги

tags_remove_all_plan = удалить теги

tags_remove_all_verb = Удалить все теги

tags_remove_description = Удалить теги из заданных записей или выбора (плана)

tags_remove_everywhere_item = Удалить тег из каждого файла…

tags_remove_everywhere_plan = удалить тег { $tag } из каждого файла

tags_remove_from_files = {
    $count ->
    [1] Удалить из этого файла
   *[other] Удалить из выбранных файлов
    }

tags_remove_from_verb = Удалить из { $tag }

tags_remove_plan = удалять {
    $count ->
    [1] ярлык
   *[other] теги
    } { $tags }

tags_remove_several_everywhere_plan = удалить теги { $tags } из каждого файла

tags_rename = Переименовать тег везде

tags_rename_accept = Переименовать

tags_rename_ask = Переименуйте тег { $tag } в каждом файле

tags_rename_description = Переименуйте тег (или объедините `tags`) для каждого файла в домашней папке (или `root`), в которой он есть, объединив его с тегом нового имени, где файл имеет и то, и другое: поиск файлов в рабочем файле и план, предлагаемый для просмотра

tags_rename_placeholder = Новое имя (существующий тег объединяет их)

tags_rename_plan = переименуйте тег { $tag } в { $to }

tags_rename_verb = Переименовать тег…

tags_restore_already = закрепленные теги и их цвета уже вернулись

tags_restore_did = верните закрепленные теги и их цвета обратно

tags_restore_will = верните закрепленные теги и их цвета обратно

tags_search_cancelled = отменен

tags_search_no_location = поиск не дал местоположения

tags_search_stopped = поиск остановлен

tags_selected = Тэги подборки

tags_selected_description = `{"{"} items, tags: [{"{"} name, count, color? {"}"}], known {"}"}`: теги выбора, считанные из его файлов, с указанием количества переносимых значений каждого и цвета, который файл придает одному (тег Finder), а также известных тегов: сначала закрепленные, затем самые последние использованные

tags_set = Установить теги

tags_set_description = Замените теги данных записей или выбора (плана)

tags_set_plan = набор {
    $count ->
    [1] ярлык
   *[other] теги
    } { $tags }

tags_show_files_here = Показать его файлы здесь

tags_stars = {
    $stars ->
    [one] Звезда { $stars }
    [few] { $stars } звезды
    [many] { $stars } звезд
   *[other] { $stars } звезды
    }

tags_store_appledouble = Файлы._ Mac, кроме файлов на томах без атрибутов

tags_store_finder = Теги и комментарии Finder для Mac

tags_store_xdg = Атрибуты рабочего стола (KDE, Dolphin, Baloo)

tags_suggested_description = Пока тег не закреплен, сколько из них предлагается на боковой панели, в первую очередь те, которые относятся к большинству файлов; 0 предполагает отсутствие.

tags_suggested_title = Теги, предлагаемые на боковой панели

tags_suggestion_detail = Тег · { $tag }

tags_tag_menu = Меню тега

tags_tag_menu_description = Пункты меню тега, где он отображается: его фишка в Свойствах (теги), его табличка в сайдбаре (локация). Ответы по памяти

tags_title = Теги

tags_toggle = Переключить тег

tags_toggle_description = Присвойте заданным записям или выборке тег или возьмите его из каждой записи, если он есть у всех: команда для привязки к клавише; с `on`, дайте это (истина) или возьмите (ложь), все, что у них есть (план)

tags_toggle_form = Переключить тег { $tag }

tags_unpin = Открепить теги

tags_unpin_description = Убрать теги (`tag`, `tags`) из боковой панели; их файлы хранят их

tags_unpin_item = Открепить от боковой панели

tags_unpinned = {
    $count ->
    [1] Открепил тег { $tag }
   *[other] Незакрепленные теги { $count }
    }

tags_untag = Удалить из тега

tags_untag_all_file_already = { $name } уже не имел тегов

tags_untag_all_file_did = удалены теги { $name }

tags_untag_all_file_will = удалите теги { $name }

tags_untag_all_plan = удалить все теги

tags_untag_description = Удалите тег, который показывает местоположение тега (панель или `location`), с выбранных файлов; Теги выбраны там сняты с каждого файла, есть план просмотра. Что делает удаление в местоположении тега

tags_untag_file_already = тег { $tag } уже был отключен { $name }

tags_untag_file_did = убрал тег { $tag } из { $name }

tags_untag_file_will = удалить тег { $tag } из { $name }

tags_untag_plan = удалить тег { $tag }

tags_what_new_name = какое новое имя?

tags_which_category = какая категория?

tags_which_tag = какой тег?

tags_with_sub_tags = С вложенными тегами

tags_xdg_limits = запятая в теге или цвет тега

tags_zone_origin = Скачано с

tags_zone_referrer = Найдено на
