# Russian catalog of skwir-plugin-rename-bulk, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
rename_bulk_bad_date_format = неверный формат даты `{ $format }`: { $why }

# draft
rename_bulk_bad_width = неверная ширина счётчика `{ $width }`

# draft
rename_bulk_brace = Сама фигурная скобка ({ $open } и { $close })

# draft
rename_bulk_cancelled = отменено

# draft
rename_bulk_command = Переименовать несколько по шаблону

# draft
rename_bulk_command_description = Переименовать выделенные или указанные элементы по шаблону, регулярному выражению и правилу регистра (план)

# draft
rename_bulk_conflict = { $item } получит имя { $name }, которое уже занято

# draft
rename_bulk_counter = Счётчик

# draft
rename_bulk_counter_overflows = слишком большое значение счётчика

# draft
rename_bulk_counter_too_wide = { $width ->
        [one] счётчик из { $width } цифры длиннее, чем может быть имя (не более { $most })
        [few] счётчик из { $width } цифр длиннее, чем может быть имя (не более { $most })
        [many] счётчик из { $width } цифр длиннее, чем может быть имя (не более { $most })
       *[other] счётчик из { $width } цифры длиннее, чем может быть имя (не более { $most })
    }

# draft
rename_bulk_counts = Считает от значения поля «Начать с», прибавляя единицу для каждого элемента, в показанном порядке

# draft
rename_bulk_date_note = Внутри { $placeholder }: %Y — год, %m — месяц, %d — день, %H — час, %M — минуты, %S — секунды, %B — название месяца (%b — краткое), %A — день недели, %j — номер дня в году. Время — в часовом поясе этой системы.

# draft
rename_bulk_day = Дата

# draft
rename_bulk_day_and_time = Дата и время

# draft
rename_bulk_day_first = Дата, начиная с числа

# draft
rename_bulk_day_without_dashes = Дата без дефисов

# draft
rename_bulk_dollar = Знак доллара

# draft
rename_bulk_duplicate = { $count ->
        [2] сразу несколько элементов получат имя { $name }: { $first }, { $second }
        [3] сразу несколько элементов получат имя { $name }: { $first }, { $second }, { $third }
       *[other] сразу несколько элементов получат имя { $name }: { $first }, { $second }, { $third } и ещё { $more }
    }

# draft
rename_bulk_empty_replacement_note = Если оставить пустым, найденное по выражению удаляется.

# draft
rename_bulk_extension = Расширение без точки

# draft
rename_bulk_extension_with_dot = Расширение с точкой; если расширения нет — ничего

# draft
rename_bulk_first_group = Содержимое первой группы ($2, $3…)

# draft
rename_bulk_group_before_letter = То же, если дальше идёт буква, цифра или _

# draft
rename_bulk_group_name_note = { $written } читается как группа с именем { $read }, которая пуста: пишите { $meant }.

# draft
rename_bulk_invalid_name = { $item } получит недопустимое имя { $name }: { $reason }

# draft
rename_bulk_invalid_regex = неверное регулярное выражение: { $why }

# draft
rename_bulk_invalid_template = неверный шаблон: { $why }

# draft
rename_bulk_menu = Переименовать несколько…

# draft
rename_bulk_missing_date = дата изменения { $item } ещё неизвестна (нужна для { $placeholder })

# draft
rename_bulk_month_and_year = Месяц и год

# draft
rename_bulk_name_without_extension = Имя без расширения

# draft
rename_bulk_named_group = Содержимое группы с именем year

# draft
rename_bulk_no_location = в панели ничего не открыто

# draft
rename_bulk_no_such_pane = такой панели нет

# draft
rename_bulk_not_read_yet = значение для `{ $placeholder }` ещё не прочитано

# draft
rename_bulk_not_text = имя { $item } — не текст; переименуйте этот элемент отдельно

# draft
rename_bulk_nothing = переименовывать нечего

# draft
rename_bulk_parent = Папка, в которой он лежит

# draft
rename_bulk_parts_note = Сначала применяется регулярное выражение: здесь — части имени, которое после него получилось. Регистр меняется в последнюю очередь и не затрагивает расширение. У папок расширения нет.

# draft
rename_bulk_parts_of_the_name = Части имени

# draft
rename_bulk_plan = { $count ->
        [one] переименовать { $count } элемент
        [few] переименовать { $count } элемента
        [many] переименовать { $count } элементов
       *[other] переименовать { $count } элемента
    }

# draft
rename_bulk_plugin_description = Переименовывать выделенное по шаблону, регулярному выражению и правилам регистра

# draft
rename_bulk_plugin_title = Массовое переименование

# draft
rename_bulk_preview = Предпросмотр массового переименования

# draft
rename_bulk_preview_description = Вернуть пары «старое → новое имя», которые дало бы массовое переименование (`renames`, первые `limit` из них, если указано; в каждой — где регулярное выражение нашло совпадения в старом имени, `matched`, и что оно вставило в новое, `put`, диапазонами байтов), их число (`count`) и имя первого элемента (`first`), на котором показаны примеры в справке по регулярному выражению и замене

# draft
rename_bulk_recipe_brackets = Убрать то, что в скобках

# draft
rename_bulk_recipe_jpeg = Одно расширение для изображений JPEG → { $shown }

# draft
rename_bulk_recipe_numbers = Убрать числа в начале

# draft
rename_bulk_recipe_one_space = Несколько пробелов в один → пробел

# draft
rename_bulk_recipe_spaces = Пробелы в подчёркивания → { $shown }

# draft
rename_bulk_recipe_start = Убрать начало (IMG_)

# draft
rename_bulk_recipe_swap = Поменять местами части вокруг « - » → { $shown }

# draft
rename_bulk_recipe_underscores = Подчёркивания в пробелы → пробел

# draft
rename_bulk_recipes = Готовые решения

# draft
rename_bulk_reference = Показать, что принимает поле массового переименования

# draft
rename_bulk_reference_description = Вернуть, что принимает `field` (template, regex, replacement): подстановки или знаки, для каждого — что он даёт для первого из указанных или выделенных элементов при остальных аргументах переименования как есть, а также готовые решения, заполняющие регулярное выражение и замену

# draft
rename_bulk_regex = Регулярное выражение

# draft
rename_bulk_regex_groups_note = Содержимое группы в замене — $1, $2…; содержимое группы с именем year — { $named }.

# draft
rename_bulk_regex_note = ^ и $ — начало и конец имени. Выражение применяется ко всему имени вместе с расширением, заменяется каждое совпадение; шаблон применяется после него.

# draft
rename_bulk_replacement = Замена

# draft
rename_bulk_signs = Знаки

# draft
rename_bulk_template = Шаблон

# draft
rename_bulk_three_digits = То же, не менее трёх цифр

# draft
rename_bulk_two_digits = То же, не менее двух цифр

# draft
rename_bulk_unclosed = не закрыта `{ $brace }` в `{ $template }`

# draft
rename_bulk_unknown_placeholder = неизвестная подстановка `{ $placeholder }`

# draft
rename_bulk_what_a_match_becomes = На что заменяется совпадение

# draft
rename_bulk_when_modified = Дата изменения

# draft
rename_bulk_whole_match = Всё совпадение

# draft
rename_bulk_whole_name = Всё имя
