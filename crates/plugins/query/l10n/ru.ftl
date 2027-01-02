# Russian catalog of skwir-plugin-query, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
query_about_inside = { $key } нельзя отрицать или соединять через OR

# draft
query_about_not_within_place = { $key } ищет в папках, а не в { $place }

# draft
query_about_once = { $key } можно указать только один раз

# draft
query_about_with_like = { $about } и { $like } нельзя указать вместе

# draft
query_accept_filter = Фильтровать

# draft
query_accept_search = Искать

# draft
query_another_tag = Другой тег…

# draft
query_app_ended = приложение завершило работу

# draft
query_ask_tag_placeholder = Тег

# draft
query_bad_glob = неверный шаблон { $key } `{ $glob }`: { $error }

# draft
query_bad_regex = неверное регулярное выражение `{ $regex }`: { $error }

# draft
query_bad_size = неверный размер `{ $value }`

# draft
query_bad_time = неверная дата или длительность `{ $value }` (попробуйте 2026-05-01, this-week или 7d)

# draft
query_below = Эта папка и вложенные в неё

# draft
query_below_description = Искать в папке панели и вложенных в неё папках то, по чему она отфильтрована: по постоянному фильтру и словам, введённым поверх него

# draft
query_chip_accessed = Открыт

# draft
query_chip_contains = Содержит

# draft
query_chip_created = Создан

# draft
query_chip_in = Где: { $place }

# draft
query_chip_kind = Вид

# draft
query_chip_kinds = { $kinds }

# draft
query_chip_modified = Изменён

# draft
query_chip_name = Имя

# draft
query_chip_not_tag = Без тега

# draft
query_chip_size = Размер

# draft
query_chip_subfolders = И вложенные папки

# draft
query_chip_tag = Тег

# draft
query_chip_taken = Снято

# draft
query_chip_when = { $when }

# draft
query_chip_when_days = { $first } → { $last }

# draft
query_complete = Дополнить запрос

# draft
query_complete_description = { $shape }: чем можно продолжить условие, которое заканчивается в позиции `caret` (в байтах; если не указана, конец текста); `text` каждого варианта вписывается на место `range`: ключи, которые начинаются с введённого слова, значения ключа (виды, теги файлов панели, затем остальные теги пользователя, не более 200, а `more` говорит, сколько не вошло, периоды, размеры, звёзды); `typing`, если это условие ещё не закончено

# draft
query_contains_placeholder = Текст, который есть в файлах

# draft
query_contents_index = индекс содержимого

# draft
query_custom = Другое…

# draft
query_depth_below = Эта папка и вложенные в неё

# draft
query_depth_chip = Только эта папка

# draft
query_depth_here = Только эта папка

# draft
query_describe = Описать поиск

# draft
query_describe_description = Метки поиска, как их рисует адресная строка для панели, показывающей поиск: каждый признак (слова, вид, дата изменения, дата съёмки, размер, тег, содержимое, место; даты создания и открытия, если они заданы) с его значением и командой, которую выполняет каждый из вариантов, затем части запроса, не относящиеся ни к одному признаку

# draft
query_describe_filter = Описать фильтр

# draft
query_describe_filter_description = { $shape }: чем отфильтрована панель (её постоянный фильтр и слова, введённые поверх него, ADR-107) в виде меток поиска (`query.describe`); каждый вариант меняет фильтр (`query.filter`): насколько глубоко искать (для папки: только в ней или поиск и во вложенных папках, `query.below`), затем каждый признак, заданный и нет

# draft
query_edit = Изменить сохранённый поиск

# draft
query_edit_accept = Сохранить

# draft
query_edit_description = Изменить то, что ищет сохранённый поиск или чем фильтруется сохранённое место; его имя и положение на боковой панели остаются прежними

# draft
query_edit_filter_menu = Изменить фильтр…

# draft
query_edit_filter_title = Изменить фильтр

# draft
query_edit_search_menu = Изменить поиск…

# draft
query_edit_search_placeholder = { $example } ({ $key } задаёт, где искать)

# draft
query_edit_search_title = Изменить сохранённый поиск

# draft
query_empty_regex = { $key } пустое регулярное выражение

# draft
query_error = запрос: { $error }

# draft
query_everything = Все файлы

# draft
query_expected_bool = ожидается { $yes } или { $no }, а не `{ $value }`

# draft
query_expected_comparison = после `{ $text }` ожидается сравнение

# draft
query_expected_term = ожидается условие поиска

# draft
query_expects_distance = после { $key } нужно расстояние, например 5km или 500m, а не `{ $value }`

# draft
query_expects_edges = после { $key } нужны южная, западная, северная и восточная границы, например 9.9,19.9,10.2,20.3, а не `{ $value }`

# draft
query_expects_either = после { $key } нужно { $one } или { $other }, а не `{ $value }`

# draft
query_expects_extension = после { $key } нужно хотя бы одно расширение

# draft
query_expects_folder = после { $key } нужна папка

# draft
query_expects_kind = после { $key } нужен вид файлов: { $kinds }, а не `{ $value }`

# draft
query_expects_kinds = после { $key } нужен вид файлов: { $kinds }

# draft
query_expects_number = после { $key } нужно число, а не `{ $value }`

# draft
query_expects_point = после { $key } нужны широта и долгота, например 45.1,6.2, а не `{ $value }`

# draft
query_expects_stars = после { $key } нужна оценка от 0 до 5 звёзд (можно половинки), а не `{ $value }`

# draft
query_expects_type = после { $key } нужно { $file }, { $dir } или { $link }, а не `{ $value }`

# draft
query_expects_value = после { $key } нужно значение

# draft
query_field_among = среди файлов { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] в { $place }
    }

# draft
query_field_close_quote = Закройте кавычку, чтобы начать поиск

# draft
query_field_home = везде в домашней папке

# draft
query_field_in_folders = { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] в { $place }
    } и вложенных папках

# draft
query_field_more_tags = { $count ->
        [one] Ещё { $count } тег
        [few] Ещё { $count } тега
        [many] Ещё { $count } тегов
       *[other] Ещё { $count } тега
    }

# draft
query_field_narrow_tags = Введите больше букв имени, чтобы сузить список

# draft
query_field_recent_in = { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] в { $place }
    }

# draft
query_field_saved_in = { $filter } { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] в { $place }
    }

# draft
query_field_search = Искать { $search }

# draft
query_field_search_contents = Содержимое

# draft
query_field_search_disk = Весь диск

# draft
query_field_search_for = Искать { $words }

# draft
query_field_search_names = Имена

# draft
query_field_type_value = Введите значение, чтобы начать поиск

# draft
query_field_whole_disk = на всём диске

# draft
query_field_within = среди всех файлов { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] в { $place }
    }, включая вложенные

# draft
query_filter = Фильтровать папку

# draft
query_filter_description = Изменить один признак того, чем отфильтрована панель (слов, введённых поверх неё в адресной строке, или её постоянного фильтра), как `query.refine` меняет признак поиска; показанное расположение остаётся прежним

# draft
query_filter_tags = Найти тег

# draft
query_filter_taken = этот фильтр уже сохранён как { $name }

# draft
query_forget = Удалить сохранённый поиск

# draft
query_forget_description = Убрать с боковой панели сохранённый поиск, указанный его запросом (сохранённое место: его фильтром и `at`) или именем

# draft
query_forget_recent = Забыть недавний поиск

# draft
query_forget_recent_description = Убрать поиск из числа недавних, которые предлагает адресная строка

# draft
query_group_100_to_1 = От 100 { $unit } до 1 { $next }

# draft
query_group_12_to_24_mp = От 12 до 24 Мп

# draft
query_group_1_to_100 = От 1 до 100 { $unit }

# draft
query_group_1_to_4_mp = От 1 до 4 Мп

# draft
query_group_1_to_5_minutes = От 1 до 5 минут

# draft
query_group_20_minutes_to_1_hour = От 20 минут до 1 часа

# draft
query_group_4_to_12_mp = От 4 до 12 Мп

# draft
query_group_5_to_20_minutes = От 5 до 20 минут

# draft
query_group_digits = 0–9

# draft
query_group_earlier_this_month = Ранее в этом месяце

# draft
query_group_earlier_this_week = Ранее на этой неделе

# draft
query_group_earlier_this_year = Ранее в этом году

# draft
query_group_empty = Пустые

# draft
query_group_folders = Папки

# draft
query_group_future = В будущем

# draft
query_group_last_month = В прошлом месяце

# draft
query_group_last_week = На прошлой неделе

# draft
query_group_matched_further = Дальше

# draft
query_group_matched_start = В начале

# draft
query_group_no_date = Без даты

# draft
query_group_no_dimensions = Разрешение не указано

# draft
query_group_no_duration = Длительность не указана

# draft
query_group_no_extension = Без расширения

# draft
query_group_no_folder = Вне папок

# draft
query_group_no_owner = Без владельца

# draft
query_group_no_tags = Без тегов

# draft
query_group_not_matched = Место не отмечено

# draft
query_group_not_ranked = Не оценено по смыслу

# draft
query_group_other_kind = Другие

# draft
query_group_other_letters = Другие буквы

# draft
query_group_other_names = Другие

# draft
query_group_over_1 = Более 1 { $unit }

# draft
query_group_over_1_hour = Более 1 часа

# draft
query_group_over_24_mp = Более 24 Мп

query_group_ranked = По близости смысла

# draft
query_group_state_unknown = Неизвестно

# draft
query_group_strokes = { $strokes ->
        [one] { $strokes } черта
        [few] { $strokes } черты
        [many] { $strokes } черт
       *[other] { $strokes } черты
    }

# draft
query_group_today = Сегодня

# draft
query_group_unchanged = Без изменений

# draft
query_group_under_100 = Менее 100 { $unit }

# draft
query_group_under_1_minute = Менее 1 минуты

# draft
query_group_under_1_mp = Менее 1 Мп

# draft
query_group_unknown_type = Неизвестный тип

# draft
query_group_unrated = Без оценки

# draft
query_group_yesterday = Вчера

# draft
query_here = Только эта папка

# draft
query_here_description = Вместо поиска показать в панели папку, в которой он ведётся, отфильтрованную его словами, если их можно проверить по самой папке; иначе искать только в этой папке. Если панель показывает папку, ничего не меняется

# draft
query_home = Домашняя папка
    .gender = feminine
    .genitive = Домашней папки
    .accusative = Домашнюю папку
    .in = в Домашней папке

# draft
query_interpret = Прочитать слова как запрос

# draft
query_interpret_description = { $shape } или null: обычные слова, по правилам прочитанные как условия поиска (периоды и годы, виды, расширения, размеры, теги панели), а остальные оставлены как имена; само по себе никогда не применяется

# draft
query_keep_place = Сохранить с этим фильтром

# draft
query_keep_search = Сохранить этот поиск

# draft
query_key_accessed = Дата открытия

# draft
query_key_case = Учитывать ли регистр букв

# draft
query_key_comment = Комментарий

# draft
query_key_comment_example = слова из комментария файла

# draft
query_key_content = Текст в файлах

# draft
query_key_content_example = "слова" или /регулярное выражение/

# draft
query_key_created = Дата создания

# draft
query_key_depth = Глубина поиска

# draft
query_key_depth_example = на сколько уровней папок вглубь искать: 2

# draft
query_key_excluded = Искать и в исключённых папках

# draft
query_key_excluded_example = и в том, что пропускают исключения: { $yes }, { $no }

# draft
query_key_ext = Расширение

# draft
query_key_hidden = Искать ли скрытые файлы

# draft
query_key_in = Где искать

# draft
query_key_in_example = папка, "~/My Files"

# draft
query_key_inside = Снято внутри области

# draft
query_key_inside_example = юг,запад,север,восток

# draft
query_key_kind = Вид

# draft
query_key_mime = Тип

# draft
query_key_modified = Дата изменения

# draft
query_key_name = Имя

# draft
query_key_near = Снято рядом с точкой

# draft
query_key_page = Архив, где у страницы есть тег

# draft
query_key_rating = Оценка

# draft
query_key_size = Размер

# draft
query_key_tag = Тег

# draft
query_key_tag_example = тег или * для любого; можно и #tag

# draft
query_key_taken = Дата съёмки изображений и видео

# draft
query_key_taken_example = 2023, last-year, по часам камеры

# draft
query_key_type = Файлы, папки или ссылки

# draft
query_like_no_file = { $key } не указывает на файл: { $path }

# draft
query_like_not_utf8 = найти файлы, похожие на { $path }, нельзя: путь к нему не в UTF-8

# draft
query_list = Список сохранённых поисков

# draft
query_list_description = Вернуть сохранённые поиски в порядке боковой панели

# draft
query_location = Расположение поиска

# draft
query_location_description = { $shape }: поиск по значению одного признака (`tag` `work` или один `tag` для любого тега) от `root` или домашней папки, для тех, кто показывает или выполняет поиск, не составляя сам запрос

# draft
query_matches_nothing = { $term } ничему не соответствует

# draft
query_meaning_index = смысловой индекс

# draft
query_missing_paren = не хватает `)`

# draft
query_move = Переместить сохранённый поиск

# draft
query_move_description = Поставить сохранённый поиск перед другим на боковой панели или последним

# draft
query_name_change = Изменить…

# draft
query_name_contains = Имя содержит

# draft
query_name_contains_menu = Имя содержит…

# draft
query_name_placeholder = Слова или шаблоны: invoice *.pdf

# draft
query_named_in = { $what } { GENDER($place) ->
        [masculine] { FORM($place, case: "in") }
        [feminine] { FORM($place, case: "in") }
       *[other] в { $place }
    }

# draft
query_narrow = Изменить постоянный фильтр

# draft
query_narrow_description = Изменить один признак постоянного фильтра панели (ADR-107: то из её фильтра или поиска, что можно проверить по самому списку: файлы одного вида, за год, с тегом или без него), который сохраняется, пока панель показывает другие расположения, и пока его не снимут: у поиска он меняется на месте, у остального меняется фильтр; без `facet` постоянный фильтр снимается

# draft
query_needs_value = для `{ $facet }` нужно значение

# draft
query_no_facet = нет признака `{ $facet }`

# draft
query_no_kind = нет вида `{ $kind }`

# draft
query_no_meaning_index = { $path } не входит ни в один смысловой индекс

# draft
query_no_pane = такой панели нет

# draft
query_no_pane_numbered = нет панели { $pane }

# draft
query_no_part = нет части `{ $part }`

# draft
query_no_saved_named = нет сохранённого поиска с именем { $name }

# draft
query_no_search_no_filter = панель не показывает ни поиска, ни фильтра

# draft
query_no_search_no_folder = панель не показывает ни поиска, ни папки

# draft
query_no_tags_among = У этих файлов нет тегов

# draft
query_not_a_lens = постоянный фильтр проверяет то, что известно о файлах: `{ $facet }` может проверить только поиск (что в них содержится, когда снято изображение, имена)

# draft
query_not_a_place = { $key } точки `{ $value }` нет на Земле

# draft
query_not_allowed = { $key } здесь нельзя использовать

# draft
query_not_on_earth = { $key } расстояния `{ $value }` на Земле не бывает

# draft
query_not_one_condition = `{ $term }` — это не одно условие

# draft
query_not_tagged_instead = Наоборот, без этого тега

# draft
query_not_within_search = нельзя искать внутри другого поиска

# draft
query_nothing_found = Ничего не найдено

# draft
query_nothing_found_detail = Здесь нет файлов, соответствующих запросу { $text }. Проверьте, нет ли опечатки, или ищите в папке уровнем выше.

# draft
query_nothing_opens = нечем открыть { $place }: папка указывается полным путём

# draft
query_nothing_to_save = в панели нечего сохранять

# draft
query_only_folders_below = панель не показывает папку, а искать во вложенных папках можно только в ней

# draft
query_only_in_bytes = только { $key } принимает байты не в UTF-8 (\xNN)

# draft
query_page_expects_tags = после { $key } нужны теги: { $one } или { $group }, если оба на одной странице

# draft
query_page_tags_unread = Ничто из того, что читает теги внутри архивов, не включено. Включите TagSpaces, а также «Комиксы» или «Архивы» в разделе «Настройки › Плагины» и разрешите чтение TagSpaces в разделе «Настройки › Теги и заметки».

# draft
query_page_without_tag = после { $key } нужен тег, который есть у страницы; { $none } исключает архивы, где у страницы есть этот тег

# draft
query_period_last_month = В прошлом месяце

# draft
query_period_last_week = На прошлой неделе

# draft
query_period_last_year = В прошлом году

# draft
query_period_older = Больше года назад

# draft
query_period_this_month = В этом месяце

# draft
query_period_this_week = На этой неделе

# draft
query_period_this_year = В этом году

# draft
query_period_today = Сегодня

# draft
query_period_yesterday = Вчера

# draft
query_place_changed = Фильтр изменён: { $name }

# draft
query_place_moved = Перемещено: { $name }

# draft
query_place_named = { $place } · { $filter }

# draft
query_place_needs_filter = сохранённому месту нужен фильтр

# draft
query_place_not_below = в месте ищут среди того, что оно показывает, но не глубже

# draft
query_place_not_saved = Это не сохранено

# draft
query_place_removed = Удалено из сохранённых: { $name }

# draft
query_place_renamed = Переименовано: { $name } → { $new }

# draft
query_place_saved = Сохранено: { $name }

# draft
query_place_saved_already = Уже сохранено как { $name }

# draft
query_plocate_database = база данных plocate

# draft
query_plugin_description = Поиск как расположение: запросы по имени, размеру, дате, тегу, типу MIME и содержимому; сохранённые поиски на боковой панели

# draft
query_plugin_title = Поиск

# draft
query_rating_five = Пять звёзд

# draft
query_rating_none = Без оценки

# draft
query_rating_one = От одной звезды

# draft
query_rating_three = От трёх звёзд

# draft
query_reading = { $subject }{ $named }{ $tagged }{ $size }{ $year }{ $period }

# draft
query_reading_archives = { $at ->
        [first] Архивы
       *[after] архивы
    }

# draft
query_reading_audio = { $at ->
        [first] Музыка и аудио
       *[after] музыка и аудио
    }

# draft
query_reading_documents = { $at ->
        [first] Документы
       *[after] документы
    }

# draft
query_reading_empty = { $of ->
        [extension] {" "}без содержимого
        [folder] {" "}без содержимого
        [image] {" "}без содержимого
        [video] {" "}без содержимого
        [pictures] {" "}без содержимого
        [audio] {" "}без содержимого
        [document] {" "}без содержимого
        [spreadsheet] {" "}без содержимого
        [presentation] {" "}без содержимого
        [text] {" "}без содержимого
        [archive] {" "}без содержимого
        [font] {" "}без содержимого
        [program] {" "}без содержимого
        [several] {" "}без содержимого
       *[file] {" "}без содержимого
    }

# draft
query_reading_extension = { $ext }-файлы

# draft
query_reading_files = Файлы

# draft
query_reading_folders = { $at ->
        [first] Папки
       *[after] папки
    }

# draft
query_reading_fonts = { $at ->
        [first] Шрифты
       *[after] шрифты
    }

# draft
query_reading_images = { $at ->
        [first] Изображения
       *[after] изображения
    }

# draft
query_reading_modified = { $of ->
        [extension] , изменённые { $when }
        [folder] , изменённые { $when }
        [image] , изменённые { $when }
        [video] , изменённые { $when }
        [pictures] , изменённые { $when }
        [audio] , изменённые { $when }
        [document] , изменённые { $when }
        [spreadsheet] , изменённые { $when }
        [presentation] , изменённые { $when }
        [text] , изменённые { $when }
        [archive] , изменённые { $when }
        [font] , изменённые { $when }
        [program] , изменённые { $when }
        [several] , изменённые { $when }
       *[file] , изменённые { $when }
    }

# draft
query_reading_named = { $of ->
        [extension] {" "}с именем { $names }
        [folder] {" "}с именем { $names }
        [image] {" "}с именем { $names }
        [video] {" "}с именем { $names }
        [pictures] {" "}с именем { $names }
        [audio] {" "}с именем { $names }
        [document] {" "}с именем { $names }
        [spreadsheet] {" "}с именем { $names }
        [presentation] {" "}с именем { $names }
        [text] {" "}с именем { $names }
        [archive] {" "}с именем { $names }
        [font] {" "}с именем { $names }
        [program] {" "}с именем { $names }
        [several] {" "}с именем { $names }
       *[file] {" "}с именем { $names }
    }

# draft
query_reading_over_1 = {" "}размером более 1 { $unit }

# draft
query_reading_over_100 = {" "}размером более 100 { $unit }

# draft
query_reading_presentations = { $at ->
        [first] Презентации
       *[after] презентации
    }

# draft
query_reading_programs = { $at ->
        [first] Программы
       *[after] программы
    }

# draft
query_reading_spreadsheets = { $at ->
        [first] Таблицы
       *[after] таблицы
    }

# draft
query_reading_tagged = {" "}{ $count ->
        [1] с тегом { $tags }
       *[other] с тегами { $tags }
    }

# draft
query_reading_taken = { $of ->
        [extension] , снятые { $when }
        [folder] , снятые { $when }
        [image] , снятые { $when }
        [video] , снятые { $when }
        [pictures] , снятые { $when }
        [audio] , снятые { $when }
        [document] , снятые { $when }
        [spreadsheet] , снятые { $when }
        [presentation] , снятые { $when }
        [text] , снятые { $when }
        [archive] , снятые { $when }
        [font] , снятые { $when }
        [program] , снятые { $when }
        [several] , снятые { $when }
       *[file] , снятые { $when }
    }

# draft
query_reading_text = { $at ->
        [first] Текст и код
       *[after] текст и код
    }

# draft
query_reading_under_100 = {" "}размером менее 100 { $unit }

# draft
query_reading_videos = { $at ->
        [first] Видео
       *[after] видео
    }

# draft
query_reading_when_last_month = в прошлом месяце

# draft
query_reading_when_last_week = на прошлой неделе

# draft
query_reading_when_last_year = в прошлом году

# draft
query_reading_when_older = больше года назад

# draft
query_reading_when_this_month = в этом месяце

# draft
query_reading_when_this_week = на этой неделе

# draft
query_reading_when_this_year = в этом году

# draft
query_reading_when_today = сегодня

# draft
query_reading_when_year = в { $year } году

# draft
query_reading_when_yesterday = вчера

# draft
query_ref_brackets = […] один из этих символов

# draft
query_ref_content = Файлы, в которых есть эти слова

# draft
query_ref_content_regex = Файлы, в которых есть текст, подходящий под шаблон

# draft
query_ref_contents = Содержимое

# draft
query_ref_date = Год, месяц или день: 2026, 2026-05-14

# draft
query_ref_date_range = От начала первой даты до конца второй

# draft
query_ref_duration = За последние 7 дней: { $m } — минуты, { $h } — часы, { $d } — дни, { $w } — недели, { $mo } — месяцы, { $y } — годы

# draft
query_ref_flags = { $i }: без учёта регистра; { $c }: с учётом регистра

# draft
query_ref_key = { $means }: { $example }

# draft
query_ref_line = ^ и $ — начало и конец строки.

# draft
query_ref_minus = Кроме этого: -draft, -#tag, -kind:image

# draft
query_ref_names = Имена

# draft
query_ref_not = Отрицание: NOT a, или короче: -a

# draft
query_ref_older = Больше года назад

# draft
query_ref_options = Где и как искать

# draft
query_ref_or = Любое из двух: a OR b

# draft
query_ref_parens = Группа: (a OR b) c

# draft
query_ref_period = Период: { $periods }

# draft
query_ref_question = ? один любой символ

# draft
query_ref_quotes = Как написано: "two words", "OR", "#3"

# draft
query_ref_rating = Не ниже (> < >= <=); rating:0 находит файлы без оценки

# draft
query_ref_size = Более 10 { $mb }. Каждая из единиц { $decimal } в 1000 раз больше предыдущей; каждая из { $binary } — в 1024 раза, как и каждая из { $alone }, написанная отдельно.

# draft
query_ref_size_range = От одного размера до другого включительно

# draft
query_ref_slash = Сама косая черта: без \ она завершает шаблон

# draft
query_ref_star = * любые символы

# draft
query_ref_terms = Условия

# draft
query_ref_title = Поиск

# draft
query_ref_together = Сочетания (рядом — выполняются оба)

# draft
query_ref_values = Значения

# draft
query_ref_word = Имена, в которых оно есть, без учёта регистра

# draft
query_reference = Показать, что понимает поиск

# draft
query_reference_description = Что можно писать в тексте поиска (ADR-137): условия и параметры с их значением и примерами, как условия сочетаются, значения, подстановочные знаки в именах и то, что читает `content:`, включая знаки регулярных выражений; для каждого пункта: как он пишется, что означает и что впишет его выбор

# draft
query_refine = Уточнить поиск

# draft
query_refine_description = Изменить один признак поиска в панели (или начать поиск в её папке, добавив её постоянный фильтр) и показать результат: если меняется только постоянный фильтр, результат заменяет прежний, любое другое изменение — шаг, который отменяет «Назад»; когда убрано последнее условие, панель показывает место, в котором шёл поиск

# draft
query_remember_setting = Запоминать недавние поиски

# draft
query_remember_setting_description = Адресная строка предлагает поиски, недавно выполненные из неё; они хранятся в кеше. Если выключить, они будут забыты.

# draft
query_remove_part = Убрать

# draft
query_rename = Переименовать сохранённый поиск

# draft
query_rename_accept = Переименовать

# draft
query_rename_description = Изменить имя, под которым сохранённый поиск показан на боковой панели

# draft
query_rename_place_placeholder = Имя (если пусто, по фильтру)

# draft
query_rename_place_title = Переименовать

# draft
query_rename_search_placeholder = Имя (если пусто, по запросу)

# draft
query_rename_search_title = Переименовать сохранённый поиск

# draft
query_requirement_plocate = Мгновенный поиск по именам на целых дисках (без plocate папки обходятся одна за другой)

# draft
query_root_not_absolute = папка поиска { $path } указана не полным путём

# draft
query_root_not_folder = место поиска { $path } — не папка: { $error }

# draft
query_root_not_path = в `root` нужно указать путь

# draft
query_save = Сохранить поиск

# draft
query_save_description = Сохранить на боковой панели, в разделе «Сохранённые», поиск или, с `at`, место и то, чем оно отфильтровано, чтобы открывать его в таком виде (ADR-109); если `expr` не указано, сохраняется то, что показывает панель

# draft
query_saved_not_changed = Сохранённые поиски не изменены: { $error }

# draft
query_saved_not_written = сохранённые поиски не записаны

# draft
query_saved_setting = Сохранённые поиски на боковой панели, по порядку: { $shape }

# draft
query_saved_unreadable = сохранённые поиски в файле настроек не читаются; ничего не записано

# draft
query_search = Искать

# draft
query_search_changed = Сохранённый поиск изменён: { $name }

# draft
query_search_description = Искать и показать найденное в панели, добавив её постоянный фильтр, если не указано `as_is` (ADR-107: условия фильтра или поиска, которые можно проверить по самому списку, сохраняются, когда панель переходит в другое место, пока их не снимут; найденное затем перечисляет `entries`; поиск, который панель уже показывает, остаётся как есть, а `refresh` выполняет его заново): слова ищутся в именах; `name:`, `ext:pdf,md`, `kind:image,video` (document, text, audio, archive…), `type:dir`, `tag:x`, `content:words` или `content:/regex/`, `page:#x` (архивы, где у страницы есть тег), `comment:`, `size>10M`, `modified<7d` (а также `today`, `this-week`, `2026-05`; `created`, `accessed` и `taken` для времени по часам камеры), `rating>=4`, `near:lat,lon~5km`; `OR`, `NOT` или `-`, скобки; `hidden:yes` ищет и в скрытых папках, `excluded:yes` — в папках, которые поиск пропускает (Настройки › Исключения: `node_modules`, кеши; но никогда в корзине и сетевых папках), `depth:2` ограничивает глубину. `root` (или `in:`) задаёт, где искать

# draft
query_search_here = Искать здесь…

# draft
query_search_moved = Сохранённый поиск перемещён: { $name }

# draft
query_search_not_saved = Этот поиск не сохранён

# draft
query_search_removed = Сохранённый поиск удалён: { $name }

# draft
query_search_renamed = Сохранённый поиск переименован: { $name } → { $new }

# draft
query_search_saved = Поиск сохранён: { $name }

# draft
query_search_saved_already = Этот поиск уже сохранён как { $name }

# draft
query_search_taken = этот поиск уже сохранён как { $name }

# draft
query_similar = Найти похожие

# draft
query_similar_day = За тот же день

# draft
query_similar_description = Искать файлы, похожие на выделенный: того же вида, изменённые в тот же день, близкого размера, с общим тегом или самые близкие по смыслу (их упорядочивает смысловой индекс), в папке, где ведётся поиск или которая показана

# draft
query_similar_kind = Того же вида

# draft
query_similar_no_date = У { $name } нет даты изменения

# draft
query_similar_no_kind = Вид { $name } системе неизвестен

# draft
query_similar_no_size = У { $name } нет размера

# draft
query_similar_no_tags = У { $name } нет тегов

# draft
query_similar_one = выделите один файл, чтобы найти похожие на него

# draft
query_similar_size = Близкого размера

# draft
query_similar_tags = С теми же тегами

# draft
query_similar_unreadable = Не удаётся прочитать { $name }

# draft
query_size_1_to_100 = От 1 до 100 { $unit }

# draft
query_size_empty = Пустые

# draft
query_size_over_1 = Более 1 { $unit }

# draft
query_size_over_100 = Более 100 { $unit }

# draft
query_size_placeholder = Размер или диапазон: >10{ $m }, 1{ $m }..5{ $m }, <500{ $k }

# draft
query_size_under_1 = Менее 1 { $unit }

# draft
query_size_under_100 = Менее 100 { $unit }

# draft
query_tag_all_of = Все теги в { $tag }

# draft
query_tag_choices = Теги для уточнения

# draft
query_tag_choices_description = Список метки «Тег»: теги, прочитанные из файлов панели; каждый уточняет поиск (или то, что указано в `refines`: `narrowing` или `filter` папки)

# draft
query_tag_files = { $count ->
        [one] { $count } файл
        [few] { $count } файла
        [many] { $count } файлов
       *[other] { $count } файла
    }

# draft
query_tag_section_other = Другое

# draft
query_tagged = С тегом

# draft
query_tagged_instead = Наоборот, с этим тегом

# draft
query_tagged_menu = С тегом…

# draft
query_term_contains = Содержит

# draft
query_term_kind = Вид

# draft
query_term_modified = Изменён

# draft
query_term_size = Размер

# draft
query_term_tag = Тег

# draft
query_term_taken = Снято

# draft
query_text_in_file = Текст в файле…

# draft
query_this_folder_only = Только эта папка

# draft
query_tokens = Составные части запроса

# draft
query_tokens_description = { $shape }: части текста поиска, как их читает разборщик (слово, ключ, значение, параметр, оператор или ошибка с сообщением разборщика), диапазоны в байтах; условие, которое ещё вводится в позиции `caret`, пока не считается ошибкой

# draft
query_unexpected_paren = лишняя `)`

# draft
query_unkeep_place = Удалить из сохранённых

# draft
query_unkeep_search = Удалить сохранённый поиск

# draft
query_unknown_flag = { $key } неизвестный флаг регулярного выражения `{ $flag }` ({ $i }: без учёта регистра, { $c }: с учётом регистра; текст, который начинается с /, возьмите в кавычки)

# draft
query_unterminated_quote = незакрытая кавычка

# draft
query_value_dir = Папка

# draft
query_value_false = Нет

# draft
query_value_file = Файл

# draft
query_value_insensitive = Без учёта регистра

# draft
query_value_sensitive = С учётом регистра

# draft
query_value_symlink = Ссылка

# draft
query_value_true = Да

# draft
query_waits_contents = что содержится в файлах

# draft
query_waits_meaning = о чём файлы

# draft
query_waits_pages = теги страниц в архивах

# draft
query_waits_places = где сняты изображения

# draft
query_waits_taken = когда сняты изображения

# draft
query_when_placeholder = Дата, диапазон или период: 2026-05, 2026-01-01..2026-03-31, <30d

# draft
query_where_excluded = исключённые файлы

# draft
query_where_excluded_files = Исключённые файлы и папки

# draft
query_where_hidden = скрытые файлы

# draft
query_where_hidden_excluded = скрытые и исключённые файлы

# draft
query_where_hidden_files = Скрытые файлы

# draft
query_where_subfolders = Эта папка и вложенные в неё

# draft
query_which_saved = какой сохранённый поиск? Укажите его `expr` или `name`
