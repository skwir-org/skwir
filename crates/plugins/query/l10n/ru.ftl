query_about_inside = { $key } нельзя ни отрицать, ни объединять с помощью OR

query_about_not_within_place = { $key } ищет папки, а не { $place }

query_about_once = { $key } можно дать только один раз

query_about_with_like = { $about } и { $like } нельзя давать вместе

query_accept_filter = Фильтр

query_accept_search = Поиск

query_another_tag = Еще один тег…

query_app_ended = приложение завершилось

query_ask_tag_placeholder = Тег

query_bad_glob = плохой { $key } glob `{ $glob }`: { $error }

query_bad_regex = неправильное регулярное выражение `{ $regex }`: { $error }

query_bad_size = неправильный размер `{ $value }`

query_bad_time = неверная дата или продолжительность `{ $value }` (попробуйте 1 мая 2026 г., на этой неделе или 7 дней)

query_below = Эта папка и ее подпапки

query_below_description = Найдите в папке панели и ее подпапках то, что ее фильтрует: линзу и слова, напечатанные над ней

query_chip_accessed = Доступ

query_chip_contains = Содержит

query_chip_created = Созданный

query_chip_in = В { $place }

query_chip_kind = Добрый

query_chip_kinds = { $kinds }

query_chip_modified = Модифицированный

query_chip_name = Имя

query_chip_not_tag = Не отмечено

query_chip_size = Размер

query_chip_subfolders = И подпапки

query_chip_tag = Ярлык

query_chip_taken = Взятый

query_chip_when = { $when }

query_chip_when_days = { $first } → { $last }

query_complete = Завершить поиск

query_complete_description = { $shape }: что может продолжаться термин, заканчивающийся на `caret` (байты; конец, если опущен), `text` каждого элемента записывается вместо `range`: ключи, с которых начинается слово, значения ключей (виды, теги файлов панели, затем другие файлы пользователя, максимум 200 из них, `more` считая пропущенные, периоды, размеры, звезды); `typing`, когда этот термин еще не завершен

query_contains_placeholder = Текст, содержащийся в файлах

query_contents_index = указатель содержания

query_custom = Обычай…

query_depth_below = Эта папка и ее подпапки

query_depth_chip = Только эта папка

query_depth_here = Только эта папка

query_describe = Описать поиск

query_describe_description = Чипы поиска, поскольку поле адреса рисует их на панели, которая показывает поиск: каждый фасет (слова, вид, измененный, взятый, размер, тег, контент, где; созданный и доступный после установки) со своим значением и вызовом, каждый из его вариантов выполняется, затем части, которые не содержит ни один фасет

query_describe_filter = Описать фильтр

query_describe_filter_description = { $shape }: что фильтрует панель (ее линзу и напечатанные на ней слова, ADR-107) как фишки поиска (`query.describe`), каждый выбор меняет ее (`query.filter`): насколько глубоко она выглядит (папка: выполняется поиск только в этой папке или в ее подпапках, `query.below`), затем каждый фасет, устанавливается и нет

query_edit = Изменить сохраненный поиск

query_edit_accept = Сохранять

query_edit_description = Измените то, что ищет сохраненный поиск или что фильтрует сохраненное место; его название и место на боковой панели остаются

query_edit_filter_menu = Изменить фильтр…

query_edit_filter_title = Изменить фильтр

query_edit_search_menu = Редактировать поиск…

query_edit_search_placeholder = { $example } ({ $key } выбирает корень)

query_edit_search_title = Изменить сохраненный поиск

query_empty_regex = { $key } пустое регулярное выражение

query_error = запрос: { $error }

query_everything = Все

query_expected_bool = ожидалось { $yes } или { $no }, получил `{ $value }`

query_expected_comparison = ожидал сравнения после `{ $text }`

query_expected_term = ожидал срок

query_expects_distance = { $key } ожидает расстояние, например, 5 км или 500 м, получил `{ $value }`

query_expects_edges = { $key } ожидает южный, западный, северный и восточный края, например 9.9,19.9,10.2,20.3, получил `{ $value }`

query_expects_either = { $key } ожидает { $one } или { $other }, получил `{ $value }`

query_expects_extension = { $key } ожидает хотя бы одно расширение

query_expects_folder = { $key } ожидает папку

query_expects_kind = { $key } ожидает { $kinds }, получил `{ $value }`

query_expects_kinds = { $key } ожидает { $kinds }

query_expects_number = { $key } ожидает номер, получил `{ $value }`

query_expects_point = { $key } ожидает широту и долготу, например 45.1,6.2, получен `{ $value }`

query_expects_stars = { $key } ожидает звезд от 0 до 5 (допускаются половинки), получил `{ $value }`

query_expects_type = { $key } ожидает { $file }, { $dir } или { $link }, получил `{ $value }`

query_expects_value = { $key } ожидает значение

query_field_among = среди файлов в { $place }

query_field_close_quote = Закройте цитату для поиска

query_field_home = везде в доме

query_field_in_folders = в { $place } и его папках

query_field_more_tags = {
    $count ->
    [one] { $count } еще тег
    [few] еще { $count } тега
    [many] еще { $count } тегов
   *[other] { $count } еще теги
    }

query_field_narrow_tags = Введите больше имени, чтобы сузить их

query_field_recent_in = в { $place }

query_field_saved_in = { $filter } в { $place }

query_field_search = Поиск { $search }

query_field_search_contents = Содержание

query_field_search_disk = Весь диск

query_field_search_for = Искать { $words }

query_field_search_names = Имена

query_field_type_value = Введите значение для поиска

query_field_whole_disk = на всем диске

query_field_within = среди каждого файла в { $place }

query_filter = Фильтровать папку

query_filter_description = Измените один аспект того, что фильтрует панель (слова, введенные над ней в поле адреса, ее линзу), поскольку `query.refine` меняет результаты поиска; местоположение остается показанным

query_filter_tags = Фильтровать теги

query_filter_taken = этот фильтр уже сохранен как { $name }

query_forget = Удалить сохраненный поиск

query_forget_description = Возьмите сохраненный поиск из боковой панели, названный по его поиску (сохраненное место по его фильтру и `at`) или по его имени

query_forget_recent = Забыть недавний поиск

query_forget_recent_description = Выполните поиск среди тех, которые предлагаются в поле адреса и которые запускались в последнее время

query_group_100_to_1 = От 100 { $unit } до 1 { $next }

query_group_12_to_24_mp = от 12 до 24 MP

query_group_1_to_100 = от 1 до 100 { $unit }

query_group_1_to_4_mp = от 1 до 4 MP

query_group_1_to_5_minutes = от 1 до 5 минут

query_group_20_minutes_to_1_hour = от 20 минут до 1 часа

query_group_4_to_12_mp = от 4 до 12 MP

query_group_5_to_20_minutes = от 5 до 20 минут

query_group_digits = 0–9

query_group_earlier_this_month = Ранее в этом месяце

query_group_earlier_this_week = Ранее на этой неделе

query_group_earlier_this_year = Ранее в этом году

query_group_empty = Пустой

query_group_folders = Папки

query_group_future = В будущем

query_group_last_month = В прошлом месяце

query_group_last_week = На прошлой неделе

query_group_no_date = Без даты

query_group_no_dimensions = Нет размеров

query_group_no_duration = Нет продолжительности

query_group_no_extension = Нет расширения

query_group_no_folder = Нет папки

query_group_no_owner = Нет владельца

query_group_no_tags = Нет тегов

query_group_not_ranked = Не в рейтинге

query_group_other_kind = Другой

query_group_other_letters = Другие буквы

query_group_other_names = Другой

query_group_over_1 = Больше 1 { $unit }

query_group_over_1_hour = Более 1 часа

query_group_over_24_mp = Больше 24 MP

query_group_ranked = Ранжировано по смыслу

query_group_state_unknown = Не известно

query_group_strokes = {
    $strokes ->
    [one] { $strokes } ход
    [few] { $strokes } удара
    [many] { $strokes } ударов
   *[other] { $strokes } ударов
    }

query_group_today = Сегодня

query_group_unchanged = Без изменений

query_group_under_100 = Менее 100 { $unit }

query_group_under_1_minute = Менее 1 минуты

query_group_under_1_mp = Под 1 MP

query_group_unknown_type = Неизвестный тип

query_group_unrated = Без рейтинга

query_group_yesterday = Вчера

query_here = Только эта папка

query_here_description = Показывать поиск на панели как папку, в которой он просматривает, отфильтрованную по словам, когда только папка может их указать; иначе ищите только эту папку. Папка останется прежней

query_home = Дом

query_interpret = Читать слова как поиск

query_interpret_description = { $shape } или null: простые слова читаются как термины по правилам (периоды и годы, виды, расширения, размеры, теги панели), остальные сохраняются как имена; никогда не применялся сам по себе

query_keep_place = Сохранить с помощью этого фильтра

query_keep_search = Сохранить этот поиск

query_key_accessed = Последнее открытие

query_key_case = Столицы разделены или нет

query_key_comment = С комментарием

query_key_comment_example = слова в комментарии к файлу

query_key_content = Удержание текста

query_key_content_example = "слова" или /regex/

query_key_created = Сделал

query_key_depth = Как глубоко смотреть

query_key_depth_example = сколько папок внизу выглядит: 2

query_key_excluded = Исключенные папки тоже

query_key_excluded_example = что ваши исключения тоже не учитывают: { $yes }, { $no }

query_key_ext = С расширением

query_key_hidden = Скрытые файлы тоже, или никогда

query_key_in = Где искать

query_key_in_example = папка «~/Мои файлы»

query_key_inside = Сделано внутри коробки

query_key_inside_example = юг, запад, север, восток

query_key_kind = своего рода

query_key_mime = Типа

query_key_modified = Модифицированный

query_key_name = Именованный

query_key_near = Сделано рядом с точкой

query_key_rating = Рейтинг

query_key_size = Размера

query_key_tag = С тегом

query_key_tag_example = тег или * для любого; #тег тоже

query_key_taken = Снято, фото и видео

query_key_taken_example = 2023 год, прошлый год, по часам фотоаппарата

query_key_type = Файлы, папки или ссылки

query_like_no_file = { $key } не называет файл по адресу { $path }

query_like_not_utf8 = файлы типа { $path } не могут быть найдены: их путь не UTF-8

query_list = Список сохраненных поисков

query_list_description = Вернуть сохраненные поисковые запросы в порядке боковой панели

query_location = Поиск местоположения

query_location_description = { $shape }: поиск значения одного фасета (`tag` `work` или только `tag` для любого тега) из `root` или домашней папки для тех, кто показывает или запускает поиск без написания его синтаксиса

query_matches_nothing = { $term } ничего не соответствует

query_meaning_index = индекс значения

query_missing_paren = отсутствует `)`

query_move = Переместить сохраненный поиск

query_move_description = Поместите сохраненный поиск перед другим поиском на боковой панели или последним

query_name_change = Изменять…

query_name_contains = Имя содержит

query_name_contains_menu = Имя содержит…

query_name_placeholder = Слова или шаблоны: счет-фактура *.pdf

query_named_in = { $what } в { $place }

query_narrow = Сменить объектив

query_narrow_description = Измените один аспект линзы панели (ADR-107: какой фильтр или поиск может решить список, тип файлов, год, с тегом или без), сохраняется, пока панель показывает другие местоположения, пока не будет снято: поиск вместо него, любой другой фильтр; без `facet` сними линзу

query_needs_value = `{ $facet }` нужно значение

query_no_facet = без грани `{ $facet }`

query_no_kind = нет типа `{ $kind }`

query_no_meaning_index = никакой индекс значения не охватывает { $path }

query_no_pane = нет такой панели

query_no_pane_numbered = без панели { $pane }

query_no_part = нет детали `{ $part }`

query_no_saved_named = нет сохраненного поиска с именем { $name }

query_no_search_no_filter = на панели не отображаются ни поиск, ни фильтр

query_no_search_no_folder = на панели нет ни поиска, ни папки

query_no_tags_among = Среди этих файлов нет тегов

query_not_a_lens = объектив — это то, что известно о файлах: `{ $facet }` — это поиск (что они содержат, когда был сделан снимок, имена)

query_not_a_place = { $key } `{ $value }` — это не место

query_not_allowed = { $key } здесь не разрешен

query_not_on_earth = { $key } расстояние `{ $value }` не существует на Земле

query_not_one_condition = `{ $term }` — это не одно условие

query_not_tagged_instead = Вместо этого не отмечено так

query_not_within_search = поиск не может просматривать внутри другого поиска

query_nothing_found = Ничего не найдено

query_nothing_found_detail = Здесь нет файла, соответствующего { $text }. Проверьте правильность написания или найдите папку выше.

query_nothing_opens = ничего не открывается { $place }: папка пишется целиком ее путь

query_nothing_to_save = на панели не отображается ничего, что можно было бы сохранить

query_only_folders_below = на панели нет папок: можно искать только в подпапках папки

query_only_in_bytes = только { $key } принимает байты, отличные от UTF-8 (\xNN)

query_period_last_month = В прошлом месяце

query_period_last_week = На прошлой неделе

query_period_last_year = В прошлом году

query_period_older = Старше года

query_period_this_month = В этом месяце

query_period_this_week = На этой неделе

query_period_this_year = В этом году

query_period_today = Сегодня

query_period_yesterday = Вчера

query_place_changed = Изменен фильтр { $name }

query_place_moved = Перемещен { $name }

query_place_named = { $place } · { $filter }

query_place_needs_filter = сохраненному месту нужен фильтр

query_place_not_below = место ищется по его списку, а не ниже него

query_place_not_saved = Это не сохраняется

query_place_removed = { $name } удален из сохраненных

query_place_renamed = { $name } переименован в { $new }

query_place_saved = Сохранено

query_place_saved_already = Это уже сохранено как { $name }

query_plocate_database = база данных plocate

query_plugin_description = Поиск по местоположению: имя, размер, дата, тег, MIME и запросы по содержимому; сохраненные поисковые запросы на боковой панели

query_plugin_title = Поиск

query_rating_five = Пять звезд

query_rating_none = Без рейтинга

query_rating_one = Одна звезда или больше

query_rating_three = Три звезды и более

query_reading = { $subject }{ $named }{ $tagged }{ $year }{ $period }{ $size }

query_reading_archives = {
    $at ->
    [first] Архивы
   *[after] архивы
    }

query_reading_audio = {
    $at ->
    [first] Музыка и аудио
   *[after] музыка и аудио
    }

query_reading_documents = {
    $at ->
    [first] Документы
   *[after] документы
    }

query_reading_empty = {
    $of ->
    [extension] {" "}, которые пусты
    [folder] {" "}, которые пусты
    [image] {" "}, которые пусты
    [video] {" "}, которые пусты
    [pictures] {" "}, которые пусты
    [audio] {" "}, которые пусты
    [document] {" "}, которые пусты
    [spreadsheet] {" "}, которые пусты
    [presentation] {" "}, которые пусты
    [text] {" "}, которые пусты
    [archive] {" "}, которые пусты
    [font] {" "}, которые пусты
    [program] {" "}, которые пусты
    [several] {" "}, которые пусты
   *[file] {" "}, которые пусты
    }

query_reading_extension = { $ext }s

query_reading_files = Файлы

query_reading_folders = {
    $at ->
    [first] Папки
   *[after] папки
    }

query_reading_fonts = {
    $at ->
    [first] Шрифты
   *[after] шрифты
    }

query_reading_images = {
    $at ->
    [first] Изображения
   *[after] изображения
    }

query_reading_modified = {
    $of ->
    [extension] {" "}модифицированный { $when }
    [folder] {" "}модифицированный { $when }
    [image] {" "}модифицированный { $when }
    [video] {" "}модифицированный { $when }
    [pictures] {" "}модифицированный { $when }
    [audio] {" "}модифицированный { $when }
    [document] {" "}модифицированный { $when }
    [spreadsheet] {" "}модифицированный { $when }
    [presentation] {" "}модифицированный { $when }
    [text] {" "}модифицированный { $when }
    [archive] {" "}модифицированный { $when }
    [font] {" "}модифицированный { $when }
    [program] {" "}модифицированный { $when }
    [several] {" "}модифицированный { $when }
   *[file] {" "}модифицированный { $when }
    }

query_reading_named = {
    $of ->
    [extension] {" "}по имени { $names }
    [folder] {" "}по имени { $names }
    [image] {" "}по имени { $names }
    [video] {" "}по имени { $names }
    [pictures] {" "}по имени { $names }
    [audio] {" "}по имени { $names }
    [document] {" "}по имени { $names }
    [spreadsheet] {" "}по имени { $names }
    [presentation] {" "}по имени { $names }
    [text] {" "}по имени { $names }
    [archive] {" "}по имени { $names }
    [font] {" "}по имени { $names }
    [program] {" "}по имени { $names }
    [several] {" "}по имени { $names }
   *[file] {" "}по имени { $names }
    }

query_reading_over_1 = {" "}over 1 { $unit }

query_reading_over_100 = {" "}более 100 { $unit }

query_reading_presentations = {
    $at ->
    [first] Презентации
   *[after] презентации
    }

query_reading_programs = {
    $at ->
    [first] Программы
   *[after] программы
    }

query_reading_spreadsheets = {
    $at ->
    [first] Таблицы
   *[after] электронные таблицы
    }

query_reading_tagged = {
    $of ->
    [extension] {" "}с тегом
    [folder] {" "}с тегом
    [image] {" "}с тегом
    [video] {" "}с тегом
    [pictures] {" "}с тегом
    [audio] {" "}с тегом
    [document] {" "}с тегом
    [spreadsheet] {" "}с тегом
    [presentation] {" "}с тегом
    [text] {" "}с тегом
    [archive] {" "}с тегом
    [font] {" "}с тегом
    [program] {" "}с тегом
    [several] {" "}с тегом
   *[file] {" "}с тегом
    } {
    $count ->
    [one] { $tags }
    [few] { $tags }
    [many] { $tags }
   *[other] { $tags }
    }

query_reading_taken = {
    $of ->
    [extension] {" "}взят { $when }
    [folder] {" "}взят { $when }
    [image] {" "}взят { $when }
    [video] {" "}взят { $when }
    [pictures] {" "}взят { $when }
    [audio] {" "}взят { $when }
    [document] {" "}взят { $when }
    [spreadsheet] {" "}взят { $when }
    [presentation] {" "}взят { $when }
    [text] {" "}взят { $when }
    [archive] {" "}взят { $when }
    [font] {" "}взят { $when }
    [program] {" "}взят { $when }
    [several] {" "}взят { $when }
   *[file] {" "}взят { $when }
    }

query_reading_text = {
    $at ->
    [first] Текст и код
   *[after] текст и код
    }

query_reading_under_100 = {" "}under 100 { $unit }

query_reading_videos = {
    $at ->
    [first] Видео
   *[after] видео
    }

query_reading_when_last_month = в прошлом месяце

query_reading_when_last_week = на прошлой неделе

query_reading_when_last_year = в прошлом году

query_reading_when_older = больше года назад

query_reading_when_this_month = в этом месяце

query_reading_when_this_week = На этой неделе

query_reading_when_this_year = в этом году

query_reading_when_today = сегодня

query_reading_when_year = в { $year }

query_reading_when_yesterday = вчера

query_ref_brackets = […] один из этих

query_ref_content = Файлы, содержащие эти слова

query_ref_content_regex = Файлы, содержащие то, что соответствует шаблону

query_ref_contents = Содержание

query_ref_date = Год, месяц или день: 2026, 14 мая 2026 г

query_ref_date_range = От начала первой до конца второй

query_ref_duration = За последние 7 дней: { $m } минут, { $h } часов, { $d } дней, { $w } недель, { $mo } месяцев, { $y } лет

query_ref_flags = { $i }: заглавные или нет; { $c }: отдельные столицы

query_ref_key = { $means }: { $example }

query_ref_line = ^ и $ — начало и конец строки.

query_ref_minus = Не это: -draft, -#tag, -kind: image

query_ref_names = Имена

query_ref_not = Не: НЕ a, также пишется -a

query_ref_older = Больше года назад

query_ref_options = Где и как это выглядит

query_ref_or = Либо: а ИЛИ б

query_ref_parens = Вместе: (а ИЛИ б) в

query_ref_period = Точка: { $periods }

query_ref_question = ? один персонаж

query_ref_quotes = Как написано: «два слова», «ИЛИ», «№3»

query_ref_rating = По крайней мере (> < >= <=); рейтинг:0 находит файлы без рейтинга

query_ref_size = Более 10 { $mb }. Каждый из { $decimal } в 1000 раз больше предыдущего; каждый из { $binary } равен 1024 раза, и поэтому каждый из { $alone } записан отдельно.

query_ref_size_range = От одного размера к другому, оба в комплекте

query_ref_slash = Косая черта сама по себе: только одна завершает узор

query_ref_star = * любые символы

query_ref_terms = Условия

query_ref_title = Поиск

query_ref_together = Вместе (бок о бок: оба)

query_ref_values = Ценности

query_ref_word = Имена, содержащие его, заглавные или нет

query_reference = Скажите, что нужно для поиска

query_reference_description = Что включает в себя текст поиска (ADR-137): термины и параметры с указанием того, что каждый из них означает и примеры, как термины сочетаются друг с другом, значения, подстановочные знаки имен и то, что читает `content:`, включая знаки регулярных выражений; каждый пункт как написано, что он говорит и какой выбор пишет

query_refine = Уточнить поиск

query_refine_description = Измените один аспект поиска панели (или запустите его в его папке с добавленной линзой) и покажите результат: смена одной линзы вместо нее, любая другая, как шаг Назад, отменяет; его последний термин удален, на панели показано место, где он искал

query_remember_setting = Запомнить недавние поиски

query_remember_setting_description = Поле адреса предлагает поисковые запросы, выполненные из него в последнее время, сохраненные в кеше; выключены, они забыты.

query_remove_part = Удалять

query_rename = Переименовать сохраненный поиск

query_rename_accept = Переименовать

query_rename_description = Измените имя, которое сохраненный поиск показывает на боковой панели

query_rename_place_placeholder = Имя (пусто: сделано из фильтра)

query_rename_place_title = Переименовать

query_rename_search_placeholder = Имя (пусто: получено из поиска)

query_rename_search_title = Переименовать сохраненный поиск

query_requirement_plocate = Мгновенный поиск по имени по всему диску (в противном случае используется обход каталога)

query_root_not_absolute = корень запроса { $path } не является абсолютным путем

query_root_not_folder = корень запроса { $path } не является папкой: { $error }

query_root_not_path = `root` должен быть путем

query_save = Сохранить поиск

query_save_description = Сохраняйте поиск в разделе «Сохранено» на боковой панели или с помощью `at` по месту и тому, что его там фильтрует, и отображается так при открытии (ADR-109); что отображается на панели, если `expr` опущен

query_saved_not_changed = Сохраненные поисковые запросы не были изменены: { $error }

query_saved_not_written = сохраненные поисковые запросы не были записаны

query_saved_setting = Сохраненные поисковые запросы отображаются на боковой панели в порядке: { $shape }

query_saved_unreadable = сохраненные поиски в файле настроек не читаются; ничего не было написано

query_search = Поиск

query_search_changed = Изменен сохраненный поиск { $name }

query_search_description = Поиск, показанный на панели, добавлена ​​линза панели, кроме `as_is` (ADR-107: условия фильтра или поиска, которые может определить список, сохраняются при перемещении панели в другое место, пока не будут удалены; затем `entries` перечисляет то, что он нашел; поиск, который уже показывает панель, остается как есть, `refresh` перечисляет его снова): слова соответствуют именам; `name:`, `ext:pdf,md`, `kind:image,video` (документ, текст, аудио, архив…), `type:dir`, `tag:x`, `content:words` или `content:/regex/`, `comment:`, `size>10M`, `modified<7d` (также `today`, `this-week`, `2026-05`; `created`, `accessed` и `taken` для часов фотокамеры), `rating>=4`, `near:lat,lon~5km`; `OR`, `NOT` или `-`, круглые скобки; `hidden:yes` смотрит в скрытые папки, `excluded:yes` в папках поиск исключает (Настройки > Исключения: `node_modules`, кэши; никогда не корзина и не сетевую папку), `depth:2` ограничивает. `root` (или `in:`) — вот как он выглядит

query_search_here = Искать здесь…

query_search_moved = Перемещен сохраненный поиск { $name }

query_search_not_saved = Этот поиск не сохранен

query_search_removed = Удален сохраненный поиск { $name }

query_search_renamed = Сохраненный поиск { $name } переименован в { $new }

query_search_saved = Сохраненный поиск { $name }

query_search_saved_already = Этот поиск уже сохранен как { $name }

query_search_taken = этот поиск уже сохранен как { $name }

query_similar = Найти похожие

query_similar_day = В тот же день

query_similar_description = Поиск файлов, подобных выбранному: того же типа, измененных в тот же день, аналогичного размера, имеющих общий тег или ближайших по значению (их ранжирует индекс значения), в искомой или отображаемой папке

query_similar_kind = Тот же вид

query_similar_no_date = { $name } не имеет даты модификации

query_similar_no_kind = { $name } не похож на тот, который известен рабочему столу

query_similar_no_size = { $name } не имеет размера

query_similar_no_tags = { $name } не имеет тегов

query_similar_one = выберите один файл, чтобы найти другие похожие на него

query_similar_size = Аналогичный размер

query_similar_tags = Те же теги

query_similar_unreadable = { $name } не читается

query_size_1_to_100 = от 1 до 100 { $unit }

query_size_empty = Пустой

query_size_over_1 = Больше 1 { $unit }

query_size_over_100 = Более 100 { $unit }

query_size_placeholder = Размер или диапазон: >10{ $m }, 1{ $m }..5{ $m }, <500{ $k }

query_size_under_1 = Менее 1 { $unit }

query_size_under_100 = Менее 100 { $unit }

query_tag_all_of = Все { $tag }

query_tag_choices = Теги для уточнения

query_tag_choices_description = Средство выбора чипа тегов: теги в файлах панели, считываемые из них, каждый из которых уточняет поиск (или то, что называет `refines`: `narrowing` или `filter` папки)

query_tag_files = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }

query_tag_section_other = Другой

query_tagged = с тегами

query_tagged_instead = Вместо этого отмечено

query_tagged_menu = С тегом…

query_term_contains = Содержит

query_term_kind = Добрый

query_term_modified = Модифицированный

query_term_size = Размер

query_term_tag = Ярлык

query_term_taken = Взятый

query_text_in_file = Текст в файле…

query_this_folder_only = Только эта папка

query_tokens = Части поиска

query_tokens_description = { $shape }: фрагменты текста поиска в том виде, в котором их читает парсер (слово, ключ, значение, опция, оператор или ошибка в сообщении парсера), диапазоны байтов; термин, который все еще набирается в `caret`, еще не является ошибкой

query_unexpected_paren = неожиданно `)`

query_unkeep_place = Удалить из сохраненных

query_unkeep_search = Удалить сохраненный поиск

query_unknown_flag = { $key } неизвестный флаг регулярного выражения `{ $flag }` ({ $i }: заглавные или нет, { $c }: заглавные буквы разделены; текст кавычки, начинающийся с /)

query_unterminated_quote = незаконченная цитата

query_value_dir = Реж

query_value_false = ЛОЖЬ

query_value_file = Файл

query_value_insensitive = Нечувствительный

query_value_sensitive = Чувствительный

query_value_symlink = Симлинк

query_value_true = Истинный

query_waits_contents = какие файлы содержат

query_waits_meaning = о каких файлах идет речь

query_waits_places = где были сделаны фотографии

query_waits_taken = когда были сделаны фотографии

query_when_placeholder = Дата, диапазон или период: 2026-05, 2026-01-01..2026-03-31, <30d

query_where_excluded = исключен

query_where_excluded_files = Исключенные файлы и папки

query_where_hidden = скрытые файлы

query_where_hidden_excluded = скрытые файлы, исключены

query_where_hidden_files = Скрытые файлы

query_where_subfolders = Эта папка и ее подпапки

query_which_saved = какой сохраненный поиск? Передайте его `expr` или `name`
