# Russian catalog of skwir-plugin-tags, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
tags_add = Добавить теги

# draft
tags_add_description = Добавить теги указанным или выделенным элементам (план)

# draft
tags_add_plan = добавить { $count ->
        [1] тег
       *[other] теги
    } { $tags }

# draft
tags_add_remove_plan = добавить { $added ->
        [1] тег
       *[other] теги
    } { $add } и снять { $removed ->
        [1] тег
       *[other] теги
    } { $remove }

# draft
tags_add_tag_plan = добавить тег { $tag }

# draft
tags_all_tags = Все теги

# draft
tags_already_called = тег уже называется { $to }

# draft
tags_aside_no_name = у него нет имени, по которому можно назвать файл рядом с ним

# draft
tags_aside_other_layout = { $name } рядом с ним устроен не так, как пишет macOS, а другие такие файлы Skwir не перезаписывает

# draft
tags_aside_too_large = { $name } рядом с ним больше, чем Skwir может перезаписать

# draft
tags_aside_unreadable = не удаётся прочитать { $name } рядом с ним: { $error }

# draft
tags_aside_unwritable = его атрибуты macOS хранятся в виде, который Skwir не записывает

# draft
tags_aspect_close = Вернуться к папке

# draft
tags_aspect_open = Теги этой папки

# draft
tags_browse = Теги папки

# draft
tags_browse_description = Показать каждый тег файлов внутри папки (`in`, абсолютный путь) как место, которое можно открыть, то есть папку с его файлами; если папка не указана, берётся та, которую показывает панель или к которой относится показанное там расположение тега или поиск; с `toggle` и без папки расположение тега, наоборот, возвращается к своей папке

# draft
tags_browse_here = Просмотреть теги здесь

tags_browse_toggle = Теги этой папки или обратно к ней

# draft
tags_category_no_comma = в имени категории не может быть запятой

# draft
tags_change_plan = изменить теги

# draft
tags_color = Цвет тега

# draft
tags_color_blue = Синий

# draft
tags_color_choice = Цвет

# draft
tags_color_description = Выбрать цвет, которым тег отмечен везде, или вернуть тот, что определяется его именем

# draft
tags_color_from_name = По имени тега

# draft
tags_color_gray = Серый

# draft
tags_color_green = Зелёный

# draft
tags_color_not_saved = Цвет тега не сохранён: { $error }

# draft
tags_color_one_of = цвет тега может быть одним из { $colors }

# draft
tags_color_orange = Оранжевый

# draft
tags_color_pink = Розовый

# draft
tags_color_purple = Фиолетовый

# draft
tags_color_red = Красный

# draft
tags_color_teal = Бирюзовый

# draft
tags_color_yellow = Жёлтый

# draft
tags_colors_data = Цвета, выбранные для тегов, по тегам в нижнем регистре: {"{"} tag = color {"}"}

# draft
tags_comment_accept = Сохранить

# draft
tags_comment_item = Комментарий…

# draft
tags_comment_menu = Меню комментария

# draft
tags_comment_menu_description = Пункт контекстного меню «Комментарий…» с комментарием выделенного элемента

# draft
tags_comment_placeholder = Комментарий к выделенному (пустой удаляет его)

# draft
tags_comment_title = Комментарий

# draft
tags_counted = Подсчёт тегов

# draft
tags_counted_description = `{"{"} root, counting, counted, partial {"}"}`: подсчитываются ли теги файлов внутри `root` (если не указано, в домашней папке) для расположений тегов, на какой момент готов их подсчёт (`counted`, в секундах с 1970 года) и не пропущены ли некоторые из-за нехватки места (`partial`). Отвечает из памяти

# draft
tags_delete = Снять тег со всех файлов

# draft
tags_delete_description = Снять тег (или `tags`) со всех файлов в домашней папке (или в `root`), у которых он есть: файлы ищутся в фоне, а план предлагается на просмотр

# draft
tags_depth_below = С вложенными тегами

# draft
tags_depth_here = Этот тег

# draft
tags_depth_top_below = Все файлы с тегами

# draft
tags_depth_top_here = Эти теги

# draft
tags_drop = Перетащить на тег

# draft
tags_drop_description = Добавить файлам, перетащенным или вставленным в расположение тега (`location`), этот тег: выделенному в панели (`pane`) или `entries`; с `move` они при этом убираются из расположения тега, откуда пришли (того, что в панели, или `from`). Перетащенные теги становятся вложенными в него, план предлагается на просмотр

# draft
tags_drop_on_one = файлам добавляется один тег: перетащите их на него

# draft
tags_edit = Изменить теги

# draft
tags_edit_description = Добавить одни теги указанным или выделенным элементам и снять другие одним планом: остальные теги каждого элемента сохраняются

# draft
tags_edit_item = Изменить теги…

# draft
tags_empty_tag = Здесь нет файлов с этим тегом

# draft
tags_empty_tag_detail = Перетащите файлы сюда, чтобы добавить им этот тег.

# draft
tags_empty_top = Здесь нет файлов с тегами

# draft
tags_empty_top_detail = Добавьте файлам теги пунктом «Теги…» в их меню или перетащите файлы на тег на боковой панели.

# draft
tags_exclusive = Только один тег из категории

# draft
tags_exclusive_data = Категории, из которых у файла может быть только один тег: поля, значения которых — вложенные в них теги

# draft
tags_exclusive_description = Сделать так, чтобы из категории (`tag`) у файла был только один тег, то есть превратить её в поле, значения которого — её теги (`on`), или снова разрешить несколько

# draft
tags_exclusive_not_changed = Не удалось изменить { $tag }: { $error }

# draft
tags_exclusive_off = У файла снова может быть несколько тегов из { $tag }

# draft
tags_exclusive_on = Теперь у файла может быть только один тег из { $tag }

# draft
tags_export = Скопировать тег в папку

# draft
tags_export_description = Создать в `dest` папку с файлами, которые перечисляет расположение тега (`location`), названную по этому тегу, а внутри — папку для каждого вложенного в него тега; план предлагается на просмотр. Это происходит, когда тег перетаскивают или вставляют в папку

# draft
tags_export_one = копируется один тег, а не все сразу

# draft
tags_export_plan = скопировать файлы с тегом { $tag } в { $folder }

# draft
tags_files_menu = Меню тегов выделенного

# draft
tags_files_menu_description = Ряд готовых тегов контекстного меню и его подменю «Теги»: теги выделенных файлов, затем закреплённые; тег отмечен, если он есть у всех, отмечен частично, если только у некоторых, и неизвестен, если его нет ни у одного из прочитанных файлов, а часть не прочитана; нажатие добавляет его всем или снимает со всех

# draft
tags_files_not_found = Не удалось найти файлы с тегом { $tag }: { $error }

# draft
tags_filter_not_kept = { $done }; фильтр { $filter } вместе с ним не сохраняется

# draft
tags_finder_limits = оценка или цвет тега, которого нет среди семи цветов Finder

tags_follow_both_already = у { $to } уже были закрепление и цвет { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

tags_follow_both_did = для { $to } сохранены закрепление и цвет { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

tags_follow_both_will = сохранить для { $to } закрепление и цвет { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_color_already = у { $to } уже был цвет { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_color_did = для { $to } задан цвет { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_color_will = задать для { $to } цвет { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_pin_already = тег { $to } уже был закреплён на месте { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_pin_did = тег { $to } закреплён на месте { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_pin_will = закрепить тег { $to } на месте { $count ->
        [1] тега { $from }
       *[other] тегов { $from }
    }

# draft
tags_follow_unpin_already = { $count ->
        [1] тег { $from } уже был откреплён
       *[other] теги { $from } уже были откреплены
    }

# draft
tags_follow_unpin_did = { $count ->
        [1] откреплён тег { $from }
       *[other] откреплены теги { $from }
    }

# draft
tags_follow_unpin_will = открепить { $count ->
        [1] тег { $from }
       *[other] теги { $from }
    }

# draft
tags_give_file_already = у { $name } уже был тег { $tag }

# draft
tags_give_file_did = тег { $tag } добавлен к { $name }

# draft
tags_give_file_will = добавить тег { $tag } к { $name }

# draft
tags_in_category_already = эти теги уже в { $category }

# draft
tags_in_no_category = эти теги не входят ни в одну категорию

# draft
tags_include_sub_tags = Включая вложенные теги

# draft
tags_index_full = Некоторые файлы с тегами не учтены: место, которое Skwir отводит под них, закончилось

# draft
tags_inside_itself = { $tag } нельзя поместить внутрь самого себя

# draft
tags_keep = Закрепить показанный тег

# draft
tags_keep_description = Закрепить тег, который показывает расположение тега в панели: один тег домашней папки, без уточнений

# draft
tags_keep_forget = Открепить этот тег от боковой панели

# draft
tags_keep_one = на боковой панели можно закрепить только тег домашней папки без уточнений

# draft
tags_keep_save = Закрепить этот тег на боковой панели

# draft
tags_kind_field = Поле

# draft
tags_kind_tag = Тег

# draft
tags_known = Известные теги

# draft
tags_known_description = `{"{"} generation, tags? {"}"}`: все теги пользователя, каждый один раз, из памяти: сначала закреплённые, по порядку; затем добавленные последними; затем встреченные на файлах; затем подсчитанные в домашней папке, начиная с самых частых. `generation` — номер этого списка: если передать имеющийся и он ещё действителен, `tags` не возвращается

# draft
tags_labels_add = Добавить файл…

# draft
tags_labels_columns = в строке { $line } { $count ->
        [one] { $count } столбец
        [few] { $count } столбца
        [many] { $count } столбцов
       *[other] { $count } столбца
    }, а не тег и его перевод, и первая строка не называет столбцы «tag» и «translation»

# draft
tags_labels_description = Файлы, которые дают тегам названия на вашем языке: «blue_hair» может отображаться как «синие волосы».

# draft
tags_labels_description_more = Каждый — файл CSV с тегом и его переводом в каждой строке или файл JSON. Если тег есть в нескольких файлах, название даёт первый в списке: перетащите их, чтобы изменить порядок. Теги в ваших файлах остаются как есть.

# draft
tags_labels_file = Файл

# draft
tags_labels_no_columns = в нём нет полей «tag» и «translation»

# draft
tags_labels_not_json = не удалось прочитать JSON в строке { $line }

# draft
tags_labels_not_read = Не удалось прочитать переводы тегов из { $path }: { $why }

# draft
tags_labels_not_utf8 = его текст не в кодировке UTF-8

# draft
tags_labels_title = Переводы тегов

# draft
tags_labels_too_much = вместе с предыдущими в списке он слишком велик

# draft
tags_limit_description = Сколько памяти Skwir может отвести под сведения о файлах с тегами (около шестнадцати тысяч файлов на мегабайт) для просмотра тегов как папок, подсказок на боковой панели и ускорения поиска по тегам.

# draft
tags_limit_description_more = Сверх этого новые файлы с тегами не попадают в папки тегов, и Skwir об этом сообщает.

# draft
tags_limit_title = Место для файлов с тегами

# draft
tags_list = Список тегов

# draft
tags_list_description = Теги в списке файлов панели с их количеством (теги, которые различаются только регистром, считаются одним); с `read` теги читаются и из тех файлов, у которых список их ещё не прочитал

# draft
tags_looking_home = Поиск файлов с тегом { $tags } в домашней папке…

# draft
tags_looking_in = Поиск файлов с тегом { $tags } в { $root }…

# draft
tags_merge_accept = Объединить

# draft
tags_merge_ask = Объединить эти теги в один у всех файлов

# draft
tags_merge_item = Объединить в один…

# draft
tags_merge_placeholder = Тег, который их заменит

# draft
tags_merge_plan = объединить теги { $tags } в { $to }

# draft
tags_merged_into = { $merged ->
        [one] У { $merged } файла уже был { $to } или несколько переименованных тегов: { $to } останется в одном экземпляре.
        [few] У { $merged } файлов уже был { $to } или несколько переименованных тегов: { $to } останется в одном экземпляре.
        [many] У { $merged } файлов уже был { $to } или несколько переименованных тегов: { $to } останется в одном экземпляре.
       *[other] У { $merged } файла уже был { $to } или несколько переименованных тегов: { $to } останется в одном экземпляре.
    }

# draft
tags_merged_names = { $merged ->
        [one] У { $merged } файла было два тега, имена которых теперь совпадают: этот тег останется в одном экземпляре.
        [few] У { $merged } файлов было по два тега, имена которых теперь совпадают: этот тег останется в одном экземпляре.
        [many] У { $merged } файлов было по два тега, имена которых теперь совпадают: этот тег останется в одном экземпляре.
       *[other] У { $merged } файла было по два тега, имена которых теперь совпадают: этот тег останется в одном экземпляре.
    }

# draft
tags_move = Переместить тег в категорию

# draft
tags_move_accept = Переместить

# draft
tags_move_ask = Переместить в категорию, сохранив имена

# draft
tags_move_description = Поместить тег (или `tags`) в категорию `into`, сохранив его собственное имя (`Paris` в `Places/France` станет `Places/France/Paris`), или, без `into`, вынести его из категории у всех файлов в домашней папке (или в `root`): файлы ищутся в фоне, а план предлагается на просмотр

# draft
tags_move_file_already = у { $name } уже был тег { $tag }

# draft
tags_move_file_did = перемещено: { $name } из { $from } в { $tag }

# draft
tags_move_file_will = переместить { $name } из { $from } в { $tag }

# draft
tags_move_into_plan = переместить тег { $tag } в { $into }

# draft
tags_move_item = Переместить в категорию…

# draft
tags_move_out_all_item = Вынести из категорий

# draft
tags_move_out_item = Вынести из { $category }

# draft
tags_move_out_plan = вынести тег { $tag } из его категории

# draft
tags_move_placeholder = Категория (Places/France)

# draft
tags_move_several_into_plan = переместить теги { $tags } в { $into }

# draft
tags_move_several_plan = переместить теги { $tags }

# draft
tags_move_tag_plan = переместить из тега { $from } в тег { $tag }

# draft
tags_narrow = Уточнить расположение тега

# draft
tags_narrow_deep_only = место тега уточняется только с помощью `deep`; `{ $facet }` относится к постоянному фильтру панели (query.narrow)

# draft
tags_narrow_description = Показать в расположении тега, открытом в панели, все файлы внутри тега (`facet` `deep`), а не только отмеченные именно им; `on` со значением false отменяет это, а без `on` режим переключается. Другие теги, виды и годы задаёт постоянный фильтр панели (`query.narrow`)

# draft
tags_needs_name = тегу нужно имя

# draft
tags_needs_search = чтобы находить файлы с тегами, нужен плагин «Поиск»

# draft
tags_new = Новый тег

# draft
tags_new_accept = Создать

# draft
tags_new_ask = Новый тег

# draft
tags_new_description = Создать тег `name` внутри тега, который показывает расположение тега (`location`): он виден там, пока не будет добавлен какому-нибудь файлу

# draft
tags_new_in_ask = Новый тег в { $tag }

# draft
tags_new_placeholder = Имя

# draft
tags_new_verb = Создать тег…

# draft
tags_no_comma = в имени тега не может быть запятой

# draft
tags_no_home = нет домашней папки

# draft
tags_no_home_to_find = нет домашней папки, в которой можно искать теги

# draft
tags_no_rating = Без оценки

# draft
tags_no_such_pane = такой панели нет

# draft
tags_none_tagged_home = В домашней папке нет файлов с тегом { $tags }

# draft
tags_none_tagged_in = В { $root } нет файлов с тегом { $tags }

# draft
tags_one_at_a_time = Только один тег из { $category }

# draft
tags_open = Открыть тег

# draft
tags_open_description = Показать файлы домашней папки с этим тегом и место для каждого вложенного в него тега, как это делает закреплённая метка тега, в указанной или активной панели

# draft
tags_open_tag = Открыть тег

# draft
tags_pane_shows_no_tags = панель не показывает теги

# draft
tags_pane_shows_nothing = панель ничего не показывает

# draft
tags_pill = Показать здесь файлы с тегом

# draft
tags_pill_description = Тег боковой панели, нажатый с Shift (`how` `also`: те из показанных файлов, у которых есть и он) или с Alt (`here`: файлы с ним в показанной папке)

# draft
tags_pin = Закрепить теги

# draft
tags_pin_description = Закрепить теги (`tag`, `tags`) на боковой панели перед закреплённым тегом `before` или последними; уже закреплённые перемещаются

# draft
tags_pin_item = Закрепить на боковой панели

# draft
tags_pin_moved = Тег { $tag } перемещён

# draft
tags_pinned = { $count ->
        [1] Тег { $tag } закреплён на боковой панели
        [one] На боковой панели закреплён { $count } тег
        [few] На боковой панели закреплены { $count } тега
        [many] На боковой панели закреплено { $count } тегов
       *[other] На боковой панели закреплено { $count } тега
    }

# draft
tags_pinned_data = Теги, закреплённые на боковой панели, по порядку

# draft
tags_pins = Задать закреплённые теги

# draft
tags_pins_back = Закреплённые теги снова такие, как были

# draft
tags_pins_description = Закрепить ровно `tags` в указанном порядке: это выполняется при отмене закрепления

# draft
tags_pins_not_saved = закреплённые теги не сохранены

# draft
tags_pins_not_saved_said = Закреплённые теги не сохранены: { $error }

# draft
tags_place_files = { $files ->
        [0] Пока ни у одного файла в домашней папке нет этого тега
        [one] Этот тег есть у { $files } файла в домашней папке
       *[other] Этот тег есть у { $files } файлов в домашней папке
    }

# draft
tags_place_files_within = { $files ->
        [0] Ни у одного файла в домашней папке нет самой этой категории
        [one] Сама категория есть у { $files } файла в домашней папке
       *[other] Сама категория есть у { $files } файлов в домашней папке
    }; { $tags ->
        [one] у файлов есть { $tags } тег из этой категории
        [few] у файлов есть { $tags } тега из этой категории
       *[other] у файлов есть { $tags } тегов из этой категории
    }

# draft
tags_place_menu = Меню тегов

# draft
tags_place_menu_description = Пункты контекстного меню для тегов, выделенных в расположении тега. Отвечает из памяти

# draft
tags_plan_note_home = { $count ->
        [one] { $count } файл
        [few] { $count } файла
        [many] { $count } файлов
       *[other] { $count } файла
    } в домашней папке; файлы из ваших исключений не затрагиваются.

# draft
tags_plan_note_home_merged = { $count ->
        [one] { $count } файл
        [few] { $count } файла
        [many] { $count } файлов
       *[other] { $count } файла
    } в домашней папке; файлы из ваших исключений не затрагиваются. { $merged }

# draft
tags_plan_note_in = { $count ->
        [one] { $count } файл
        [few] { $count } файла
        [many] { $count } файлов
       *[other] { $count } файла
    } в { $root }; файлы из ваших исключений не затрагиваются.

# draft
tags_plan_note_in_merged = { $count ->
        [one] { $count } файл
        [few] { $count } файла
        [many] { $count } файлов
       *[other] { $count } файла
    } в { $root }; файлы из ваших исключений не затрагиваются. { $merged }

# draft
tags_plugin_description = Теги, оценки и комментарии, которые хранятся в расширенных атрибутах самих файлов, без базы данных; откуда скачаны файлы

# draft
tags_plugin_off = плагин «Теги» выключен

# draft
tags_plugin_title = Теги

# draft
tags_rating_choice = Оценка

# draft
tags_ready_both = Закреплённые теги и цвета

# draft
tags_ready_colors = Цвета

# draft
tags_ready_description = Теги, которые меню файлов предлагает рядом точек, по одному нажатию на каждый.

# draft
tags_ready_description_more = Закреплённые теги — это теги боковой панели, в их порядке и с их цветами: закрепите тег, чтобы он появился здесь. Показывается не больше { $most }.

# draft
tags_ready_none = Нет

# draft
tags_ready_pinned = Закреплённые теги

# draft
tags_ready_row = Теги

# draft
tags_ready_title = Готовые теги в меню

# draft
tags_remove = Снять теги

# draft
tags_remove_all_plan = снять теги

# draft
tags_remove_all_verb = Снять все теги

# draft
tags_remove_description = Снять теги с указанных или выделенных элементов (план)

# draft
tags_remove_everywhere_item = Снять тег со всех файлов…

# draft
tags_remove_everywhere_plan = снять тег { $tag } со всех файлов

# draft
tags_remove_from_files = { $count ->
        [1] Снять с этого файла
       *[other] Снять с выделенных файлов
    }

# draft
tags_remove_from_verb = Снять тег { $tag }

# draft
tags_remove_plan = снять { $count ->
        [1] тег
       *[other] теги
    } { $tags }

# draft
tags_remove_several_everywhere_plan = снять теги { $tags } со всех файлов

# draft
tags_rename = Переименовать тег у всех файлов

# draft
tags_rename_accept = Переименовать

# draft
tags_rename_ask = Переименовать тег { $tag } у всех файлов

# draft
tags_rename_description = Переименовать тег (или объединить `tags`) у всех файлов в домашней папке (или в `root`), у которых он есть; если у файла уже есть тег с новым именем, они объединяются: файлы ищутся в фоне, а план предлагается на просмотр

# draft
tags_rename_placeholder = Новое имя (если такой тег есть, они объединятся)

# draft
tags_rename_plan = переименовать тег { $tag } в { $to }

# draft
tags_rename_verb = Переименовать тег…

# draft
tags_restore_already = закреплённые теги и их цвета уже были возвращены

# draft
tags_restore_did = закреплённые теги и их цвета возвращены

# draft
tags_restore_will = вернуть закреплённые теги и их цвета

# draft
tags_search_cancelled = отменено

# draft
tags_search_no_location = поиск не вернул расположения

# draft
tags_search_stopped = поиск остановлен

# draft
tags_selected = Теги выделенного

# draft
tags_selected_description = `{"{"} items, tags: [{"{"} name, count, color? {"}"}], known {"}"}`: теги выделенных элементов, прочитанные из их файлов, с количеством элементов, у которых есть каждый, и цветом, заданным в самом файле (у тега Finder), а также известные теги: сначала закреплённые, затем использованные последними

# draft
tags_set = Задать теги

# draft
tags_set_description = Заменить теги указанных или выделенных элементов (план)

# draft
tags_set_plan = задать { $count ->
        [1] тег
       *[other] теги
    } { $tags }

# draft
tags_show_files_here = Показать его файлы здесь

# draft
tags_shown_both = Перевод и тег

# draft
tags_shown_description = Как отображаются теги, у которых есть перевод.

# draft
tags_shown_description_more = Если для обоих не хватает места, показывается только перевод. Тег можно найти, введя перевод или сам тег.

# draft
tags_shown_label = Перевод

# draft
tags_shown_tag = Тег

# draft
tags_shown_title = Переведённые теги

# draft
tags_stars = { $stars ->
        [one] { $stars } звезда
        [few] { $stars } звезды
        [many] { $stars } звёзд
       *[other] { $stars } звезды
    }

# draft
tags_store_appledouble = Файлы ._ от macOS рядом с файлами на томах без атрибутов

# draft
tags_store_finder = Теги и комментарии Finder в macOS

# draft
tags_store_xdg = Атрибуты рабочей среды (KDE, Dolphin, Baloo)

# draft
tags_suggested_description = Сколько тегов предлагает боковая панель, пока ни один не закреплён; первыми идут самые частые; 0 — не предлагать.

# draft
tags_suggested_title = Предлагаемые теги на боковой панели

# draft
tags_suggestion_detail = Тег · { $tag }

# draft
tags_tag_menu = Меню тега

# draft
tags_tag_menu_description = Пункты меню тега там, где он показан: его метки в Свойствах (tags) и на боковой панели (location). Отвечает из памяти

# draft
tags_title = Теги

# draft
tags_toggle = Добавить или снять тег

# draft
tags_toggle_description = Добавить тег указанным или выделенным элементам либо снять его со всех, если он есть у каждого: команда, которой можно назначить клавишу; с `on` тег добавляется (true) или снимается (false) независимо от того, у кого он есть (план)

# draft
tags_toggle_form = Добавить или снять тег { $tag }

# draft
tags_unpin = Открепить теги

# draft
tags_unpin_description = Убрать теги (`tag`, `tags`) с боковой панели; у файлов они остаются

# draft
tags_unpin_item = Открепить от боковой панели

# draft
tags_unpinned = { $count ->
        [1] Тег { $tag } откреплён
        [one] Откреплён { $count } тег
        [few] Откреплены { $count } тега
        [many] Откреплено { $count } тегов
       *[other] Откреплено { $count } тега
    }

# draft
tags_untag = Снять этот тег

# draft
tags_untag_all_file_already = у { $name } уже не было тегов

# draft
tags_untag_all_file_did = сняты теги с { $name }

# draft
tags_untag_all_file_will = снять теги с { $name }

# draft
tags_untag_all_plan = снять все теги

# draft
tags_untag_description = Снять с выделенных файлов тег, который показывает расположение тега (в панели или `location`); теги, выделенные там, снимаются со всех файлов, план предлагается на просмотр. Это делает Delete в расположении тега

# draft
tags_untag_file_already = тег { $tag } уже был снят с { $name }

# draft
tags_untag_file_did = тег { $tag } снят с { $name }

# draft
tags_untag_file_will = снять тег { $tag } с { $name }

# draft
tags_untag_plan = снять тег { $tag }

# draft
tags_what_new_name = какое новое имя?

# draft
tags_which_category = какая категория?

# draft
tags_which_tag = какой тег?

# draft
tags_with_sub_tags = С вложенными тегами

# draft
tags_xdg_limits = запятая в теге или цвет тега

# draft
tags_zone_origin = Скачано с

# draft
tags_zone_referrer = Найдено на
