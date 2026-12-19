tables_blob = Большой двоичный объект { $size }

tables_cells_cut = {
    $count ->
    [one] Ячейка { $count }
    [few] { $count } ячейки
    [many] { $count } ячеек
   *[other] Ячейки { $count }
    } дольше, чем {
    $characters ->
   *[other] { $characters } символы
    } сокращенный

tables_columns_cut = {
    $count ->
   *[other] Показаны только первые столбцы { $count }.
    }

tables_database_empty = В базе данных нет таблицы

tables_detail_columns = Столбцы

tables_detail_rows = Строки

tables_detail_separator = Сепаратор

tables_detail_sheet = Лист

tables_detail_sheets = Листы

tables_detail_table = Стол

tables_detail_tables = Таблицы

tables_keys_cut = {
    $count ->
   *[other] Показаны только первые клавиши { $count }.
    }

tables_line_too_long = Строка превышает лимит предварительного просмотра { $size }

tables_lines_invalid = {
    $count ->
    [one] Строка { $count } не JSON
    [few] { $count } строки не JSON
    [many] { $count } строк не JSON
   *[other] Строки { $count } не JSON
    }

tables_plugin_description = Показывать файлы CSV, TSV и JSON Lines, электронные таблицы и базы данных SQLite в виде выровненных таблиц

tables_plugin_title = Таблицы

tables_row_too_long = строка длиннее { $size }

tables_rows_cut = {
    $count ->
    [one] { $count } строка
    [few] { $count } ряда
    [many] { $count } рядов
   *[other] { $count } строки
    } сократить до {
    $columns ->
   *[other] Столбцы { $columns }
    }

tables_rows_more = {
    $count ->
   *[other] больше, чем { $count }
    }

tables_separator_comma = Запятая

tables_separator_pipe = Трубка

tables_separator_semicolon = Точка с запятой

tables_separator_space = Космос

tables_separator_tab = Вкладка

tables_spreadsheet_empty = В электронной таблице нет листов ячеек

tables_spreadsheet_members = {
    $count ->
   *[other] В электронной таблице содержится более членов { $count }.
    }

tables_spreadsheet_too_large = Таблица превышает { $size } в распакованном виде

tables_spreadsheets = Таблицы

tables_spreadsheets_description = В книгах Excel (.xlsx,.xlsm,.xlsb) ячейки отображаются в виде таблицы, лист за листом.

tables_spreadsheets_description_more = Pages отображает их так, как их печатает LibreOffice после установки.

tables_spreadsheets_pages = Страницы

tables_spreadsheets_table = Стол

tables_title_database_rows = { $table } · строки { $first }–{ $last }

tables_title_json_lines = JSON-линии

tables_title_json_lines_rows = Строки JSON · строки { $first }–{ $last }

tables_title_sheet_rows = { $sheet } · строки { $first }–{ $last }

tables_title_table = Стол

tables_title_table_rows = Таблица · строки { $first }–{ $last }
