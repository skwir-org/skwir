# Russian catalog of skwir-plugin-ops-basic, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
ops_basic_clipboard_clear = Забыть вырезанные или скопированные файлы

# draft
ops_basic_clipboard_clear_description = Очистить буфер обмена; вырезанные файлы остаются на месте

# draft
ops_basic_content_needs_folder = изображение или текст вставляется как файл: сначала откройте папку

# draft
ops_basic_copied_into_trash = Скопированные файлы нельзя поместить в корзину: вместо этого вырежьте их

# draft
ops_basic_copied_into_trash_move = Скопированные файлы нельзя поместить в корзину: вместо этого переместите их туда

# draft
ops_basic_copied_paths = { $count ->
        [1] Путь скопирован
        [one] Скопирован { $count } путь
        [few] Скопировано { $count } пути
        [many] Скопировано { $count } путей
       *[other] Скопировано { $count } пути
    }

# draft
ops_basic_copy = Копировать

# draft
ops_basic_copy_description = Запомнить выделенное или переданные элементы для последующей вставки (копирование)

# draft
ops_basic_copy_paths = Копировать пути

# draft
ops_basic_copy_paths_description = Выделенные пути или пути переданных элементов, а если ничего не выделено — путь показанной папки, как текст для буфера обмена, по одному в строке

# draft
ops_basic_cut = Вырезать

# draft
ops_basic_cut_description = Запомнить выделенное или переданные элементы для последующей вставки (перемещение)

# draft
ops_basic_cut_pasted = Завершить перемещение вырезанных файлов

# draft
ops_basic_cut_pasted_description = Завершить перемещение вырезанных здесь файлов, которые другое приложение вставило, скопировав их, и просит удалить оригиналы (Windows): план навсегда удаляет те из переданных, которые всё ещё являются вырезанными файлами, и только то, что было в них в момент вырезания, в том же состоянии. Запрашивается только системным буфером обмена, никогда агентом или скриптом

# draft
ops_basic_end_move_title = { $count ->
        [1] завершить перемещение { $name } после вставки в другом приложении
        [one] завершить перемещение { $count } элемента после вставки в другом приложении
        [few] завершить перемещение { $count } элементов после вставки в другом приложении
        [many] завершить перемещение { $count } элементов после вставки в другом приложении
       *[other] завершить перемещение { $count } элемента после вставки в другом приложении
    }

# draft
ops_basic_menu_copy = Копировать

# draft
ops_basic_menu_copy_path = Копировать путь

# draft
ops_basic_menu_copy_paths = Копировать пути

# draft
ops_basic_menu_cut = Вырезать

# draft
ops_basic_menu_delete = Удалить навсегда

# draft
ops_basic_menu_new_file = Создать файл

# draft
ops_basic_menu_new_folder = Создать папку

# draft
ops_basic_menu_open_tab = Открыть в новой вкладке

# draft
ops_basic_menu_open_window = Открыть в новом окне

# draft
ops_basic_menu_paste = Вставить

# draft
ops_basic_menu_refresh = Обновить

# draft
ops_basic_menu_rename = Переименовать

# draft
ops_basic_menu_show_in_folder = Показать в папке

# draft
ops_basic_menu_trash = Переместить в корзину

ops_basic_move_here = Переместить объект сюда

# draft
ops_basic_nothing_pasted_here = сюда ничего нельзя вставить

# draft
ops_basic_nothing_to_paste = нечего вставлять

# draft
ops_basic_pane_shows_nothing = панель ничего не показывает

# draft
ops_basic_paste = Вставить

# draft
ops_basic_paste_content = Вставить как файл

# draft
ops_basic_paste_content_description = Создать новый файл в папке, которую показывает панель, из изображения или текста в буфере обмена (план). Запрашивается окном, которое их прочитало, никогда агентом или скриптом

# draft
ops_basic_paste_description = Скопировать или переместить содержимое буфера обмена в текущую папку (план): буфера Skwir или файлы, переданные как `clipboard`; `move` перемещает скопированное («Переместить объект сюда» на Mac, где у файлов нет команды «Вырезать»)

# draft
ops_basic_paste_picture = вставить изображение в { $folder }

# draft
ops_basic_paste_text = вставить текст в { $folder }

# draft
ops_basic_path_not_text = Путь { $name } не является текстом, который можно поместить в буфер обмена

# draft
ops_basic_plugin_description = Стандартные сочетания клавиш, контекстное меню и буфер обмена

# draft
ops_basic_plugin_title = Основные операции

# draft
ops_basic_no_file = Выделенное не является файлом: его нельзя ни скопировать, ни переместить
