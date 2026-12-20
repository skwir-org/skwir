# Russian catalog of skwir-plugin-tables, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
tables_blob = Двоичные данные, { $size }

# draft
tables_cells_cut = { $count ->
        [one] Сокращена { $count } ячейка
        [few] Сокращены { $count } ячейки
        [many] Сокращено { $count } ячеек
       *[other] Сокращено { $count } ячейки
    } длиннее { $characters ->
        [one] { $characters } символа
        [few] { $characters } символов
        [many] { $characters } символов
       *[other] { $characters } символа
    }

# draft
tables_columns_cut = { $count ->
        [one] Показаны только первые { $count } столбец
        [few] Показаны только первые { $count } столбца
        [many] Показаны только первые { $count } столбцов
       *[other] Показаны только первые { $count } столбца
    }

# draft
tables_database_empty = В базе данных нет таблиц

# draft
tables_detail_columns = Столбцы

# draft
tables_detail_rows = Строки

# draft
tables_detail_separator = Разделитель

# draft
tables_detail_sheet = Лист

# draft
tables_detail_sheets = Листы

# draft
tables_detail_table = Таблица

# draft
tables_detail_tables = Таблицы

# draft
tables_keys_cut = { $count ->
        [one] Показаны только первые { $count } ключ
        [few] Показаны только первые { $count } ключа
        [many] Показаны только первые { $count } ключей
       *[other] Показаны только первые { $count } ключа
    }

# draft
tables_line_too_long = Строка длиннее, чем допускает предпросмотр ({ $size })

# draft
tables_lines_invalid = { $count ->
        [one] { $count } строка не в формате JSON
        [few] { $count } строки не в формате JSON
        [many] { $count } строк не в формате JSON
       *[other] { $count } строки не в формате JSON
    }

# draft
tables_plugin_description = Показывать файлы CSV, TSV и JSON Lines, электронные таблицы и базы данных SQLite в виде ровных таблиц

# draft
tables_plugin_title = Таблицы

# draft
tables_row_too_long = строка длиннее { $size }

# draft
tables_rows_cut = { $count ->
        [one] { $count } строка сокращена
        [few] { $count } строки сокращены
        [many] { $count } строк сокращено
       *[other] { $count } строки сокращено
    } до { $columns ->
        [one] { $columns } столбца
        [few] { $columns } столбцов
        [many] { $columns } столбцов
       *[other] { $columns } столбца
    }

# draft
tables_rows_more = более { $count }

# draft
tables_separator_comma = Запятая

# draft
tables_separator_pipe = Вертикальная черта

# draft
tables_separator_semicolon = Точка с запятой

# draft
tables_separator_space = Пробел

# draft
tables_separator_tab = Табуляция

# draft
tables_spreadsheet_empty = В электронной таблице нет листов с ячейками

# draft
tables_spreadsheet_members = { $count ->
        [one] В электронной таблице более { $count } части
        [few] В электронной таблице более { $count } частей
        [many] В электронной таблице более { $count } частей
       *[other] В электронной таблице более { $count } части
    }

# draft
tables_spreadsheet_too_large = В распакованном виде электронная таблица больше { $size }

# draft
tables_spreadsheets = Электронные таблицы

# draft
tables_spreadsheets_description = Ячейки книг Excel (.xlsx, .xlsm, .xlsb) показываются в виде таблицы, лист за листом.

# draft
tables_spreadsheets_description_more = «Страницы» показывает их так, как их печатает LibreOffice, если он установлен.

# draft
tables_spreadsheets_pages = Страницы

# draft
tables_spreadsheets_table = Таблица

# draft
tables_title_database_rows = { $table } · строки { $first }–{ $last }

# draft
tables_title_json_lines = JSON Lines

# draft
tables_title_json_lines_rows = JSON Lines · строки { $first }–{ $last }

# draft
tables_title_sheet_rows = { $sheet } · строки { $first }–{ $last }

# draft
tables_title_table = Таблица

# draft
tables_title_table_rows = Таблица · строки { $first }–{ $last }
