rename_bulk_bad_date_format = неверный формат даты `{ $format }`: { $why }

rename_bulk_bad_width = неверная ширина счетчика `{ $width }`

rename_bulk_brace = Сама скобка ({ $open } и { $close })

rename_bulk_cancelled = отменен

rename_bulk_command = Переименование нескольких из шаблона

rename_bulk_command_description = переименовать выделенный фрагмент или заданные записи из шаблона, регулярного выражения и правила случая (плана)

rename_bulk_conflict = { $item } станет { $name }, который уже существует

rename_bulk_counter = Прилавок

rename_bulk_counter_overflows = счетчик переполняется

rename_bulk_counter_too_wide = {
    $width ->
    [one] ширина цифры счетчика { $width } шире, чем может быть имя (максимум { $most })
    [few] счетчик шириной в { $width } цифры шире, чем может быть имя (максимум { $most })
    [many] счетчик шириной в { $width } цифр шире, чем может быть имя (максимум { $most })
   *[other] ширина счетчика { $width } в цифрах шире, чем может быть имя (максимум { $most })
    }

rename_bulk_counts = Отсчет начинается с начала, еще по одному для каждого, в указанном порядке

rename_bulk_date_note = Внутри { $placeholder }: %Y год, %m месяц, %d день, %H час, %M минута, %S секунда, %B название месяца (сокращенно %b), %A день, %j день года. В часовом поясе этой системы.

rename_bulk_day = Его день

rename_bulk_day_and_time = Его день и время

rename_bulk_day_first = Его день, день первый

rename_bulk_day_without_dashes = Его день, без черточек

rename_bulk_dollar = Знак доллара

rename_bulk_duplicate = {
    $count ->
    [2] несколько элементов станут { $name }: { $first }, { $second }
    [3] несколько элементов станут { $name }: { $first }, { $second }, { $third }.
   *[other] несколько элементов станут { $name }: { $first }, { $second }, { $third } и { $more } подробнее
    }

rename_bulk_empty_replacement_note = Если оставить пустым, то, что соответствует шаблону, будет удалено.

rename_bulk_extension = Расширение без точки

rename_bulk_extension_with_dot = Расширение с точкой; ничего, когда его нет

rename_bulk_first_group = Что было у первой группы (2 доллара, 3 доллара…)

rename_bulk_group_before_letter = То же, перед буквой, цифрой или _

rename_bulk_group_name_note = { $written } читается как группа с именем { $read }, которая ничего не содержит: напишите { $meant }.

rename_bulk_invalid_name = { $item } станет недопустимым именем. { $name }: { $reason }

rename_bulk_invalid_regex = неверное регулярное выражение: { $why }

rename_bulk_invalid_template = неверный шаблон: { $why }

rename_bulk_menu = Переименовать несколько…

rename_bulk_missing_date = У { $item } еще нет времени модификации (нужно для { $placeholder })

rename_bulk_month_and_year = Его месяц и год

rename_bulk_name_without_extension = Имя без расширения

rename_bulk_named_group = Что провела группа под названием год

rename_bulk_no_location = панель не имеет открытого места

rename_bulk_no_such_pane = нет такой панели

rename_bulk_not_read_yet = заполнитель `{ $placeholder }` еще не прочитан

rename_bulk_not_text = { $item } — это не текстовое имя; переименуйте его самостоятельно

rename_bulk_nothing = нечего переименовывать

rename_bulk_parent = Папка, в которой он находится

rename_bulk_parts_note = Регулярное выражение запускается первым: это имя, которое оно оставляет. Дело идет последним, а расширение остается как есть. Папка не имеет расширения.

rename_bulk_parts_of_the_name = Части имени

rename_bulk_plan = {
    $count ->
    [one] переименовать элемент { $count }
    [few] переименовать { $count } элемента
    [many] переименовать { $count } элементов
   *[other] переименовать элементы { $count }
    }

rename_bulk_plugin_description = Переименуйте выборку из шаблона, регулярного выражения и правил регистра

rename_bulk_plugin_title = Массовое переименование

rename_bulk_preview = Предварительный просмотр массового переименования

rename_bulk_preview_description = Возвращает старые → новые имена, которые будут созданы при массовом переименовании (`renames`, первый из них `limit`, если он задан; каждое с указанием того, где регулярное выражение `matched` в старом имени и что это `put` в новом, диапазоны байтов), сколько их (`count`) и имя первого элемента (`first`), которое является регулярным выражением и ссылки на замену работают отдельно

rename_bulk_recipe_brackets = Уберите то, что в скобках

rename_bulk_recipe_jpeg = Одно расширение для изображений JPEG → { $shown }

rename_bulk_recipe_numbers = Уберите цифры в начале

rename_bulk_recipe_one_space = Несколько пробелов в один → пробел

rename_bulk_recipe_spaces = Пробелы для подчеркивания → { $shown }

rename_bulk_recipe_start = Уберите начало (IMG_)

rename_bulk_recipe_swap = Поменяйте местами две части местами «-» → { $shown }

rename_bulk_recipe_underscores = Подчеркивание пробелов → пробел

rename_bulk_recipes = Рецепты

rename_bulk_reference = Скажите, что занимает поле массового переименования

rename_bulk_reference_description = Возвращает то, что принимает `field` (шаблон, регулярное выражение, замена): его заполнители или знаки, каждый из которых дает то, что он дает для первой из заданных или выбранных записей, остальные аргументы переименования указаны так, как указано, и рецепты заполнения регулярного выражения и его замены

rename_bulk_regex = регулярное выражение

rename_bulk_regex_groups_note = У группы было 1, 2 доллара… взамен; что за год провела группа под названием { $named }.

rename_bulk_regex_note = ^ и $ — начало и конец имени. Он работает с полным именем, включая расширение, с заменой каждого совпадения; шаблон идет после него.

rename_bulk_replacement = Замена

rename_bulk_signs = Знаки

rename_bulk_template = Шаблон

rename_bulk_three_digits = То же, минимум три цифры

rename_bulk_two_digits = То же, минимум две цифры

rename_bulk_unclosed = незамкнутый `{ $brace }` в `{ $template }`

rename_bulk_unknown_placeholder = неизвестный заполнитель `{ $placeholder }`

rename_bulk_what_a_match_becomes = Каким становится матч

rename_bulk_when_modified = Когда он был изменен

rename_bulk_whole_match = Весь матч

rename_bulk_whole_name = Полное имя
