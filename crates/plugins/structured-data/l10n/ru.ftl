# Russian catalog of skwir-plugin-structured-data, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
structured_data_formatted_too_large = Отформатированный текст больше, чем допускает предпросмотр ({ $size })

# draft
structured_data_line_too_long = { $count ->
        [one] В файле есть строка длиннее { $count } байта, предпросмотр кода невозможен
        [few] В файле есть строка длиннее { $count } байт, предпросмотр кода невозможен
        [many] В файле есть строка длиннее { $count } байт, предпросмотр кода невозможен
       *[other] В файле есть строка длиннее { $count } байт, предпросмотр кода невозможен
    }

# draft
structured_data_plugin_description = Показывать JSON (с комментариями, а также JSON5), YAML и TOML с подсветкой синтаксиса и сворачиваемыми блоками

# draft
structured_data_plugin_title = Структурированные данные

# draft
structured_data_title_formatted = { $format } · отформатировано

# draft
structured_data_too_deep = { $count ->
        [one] Вложенность больше { $count } уровня, предпросмотр кода невозможен
        [few] Вложенность больше { $count } уровней, предпросмотр кода невозможен
        [many] Вложенность больше { $count } уровней, предпросмотр кода невозможен
       *[other] Вложенность больше { $count } уровней, предпросмотр кода невозможен
    }

# draft
structured_data_too_many_lines = { $count ->
        [one] В файле больше { $count } строки, предпросмотр кода невозможен
        [few] В файле больше { $count } строк, предпросмотр кода невозможен
        [many] В файле больше { $count } строк, предпросмотр кода невозможен
       *[other] В файле больше { $count } строк, предпросмотр кода невозможен
    }

# draft
structured_data_too_many_nodes = { $count ->
        [one] В файле больше { $count } значения, предпросмотр кода невозможен
        [few] В файле больше { $count } значений, предпросмотр кода невозможен
        [many] В файле больше { $count } значений, предпросмотр кода невозможен
       *[other] В файле больше { $count } значений, предпросмотр кода невозможен
    }

# draft
structured_data_unprinted = Не удалось отформатировать JSON
