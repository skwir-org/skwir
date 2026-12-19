edit_as_buffer_command = Редактировать как текст…

edit_as_buffer_command_description = открыть список в $EDITOR; сохранение предлагает план на рассмотрение

edit_as_buffer_duplicate_handle = строка { $line }: дескриптор { $handle } появляется дважды

edit_as_buffer_duplicate_target = `{ $name }` является целью нескольких строк

edit_as_buffer_editor_exited = редактор вышел с { $status }

edit_as_buffer_editor_failed = редактор не удался

edit_as_buffer_empty_name = имя не может быть пустым

edit_as_buffer_failed = редактировать как текст: { $error }

edit_as_buffer_header = # Skwir: отредактируйте этот список, сохраните и выйдите.
    # меняем имя -> переименовываем
    # удалить строку -> перенести в корзину
    # имя через косую черту -> перейти в эту папку (создается при необходимости)
    # новая строка, заканчивающаяся / -> новая папка
    # Сохраняйте число в начале каждой строки. Порядок не имеет значения.
    # В именах \\ — это обратная косая черта, а \xHH — необработанный байт (\x0a — новая строка,
    # \x20 пробел с обоих концов).

edit_as_buffer_invalid_name = строка { $line }: неверное имя `{ $name }`: { $reason }

edit_as_buffer_menu = Редактировать как текст…

edit_as_buffer_new_file = строка { $line }: новые файлы не поддерживаются (`{ $name }`); завершите строку с помощью / для папки

edit_as_buffer_no_changes = редактировать как текст: без изменений

edit_as_buffer_no_pane = нет такой панели

edit_as_buffer_not_yet = Редактирование имен в редакторе пока недоступно на { $system }

edit_as_buffer_nothing_open = панель не имеет открытого места

edit_as_buffer_outside = путь должен оставаться внутри этой папки

edit_as_buffer_plan = редактировать { $folder }

edit_as_buffer_plugin_description = Отредактируйте объявление в своем редакторе; разница становится планом обзора

edit_as_buffer_plugin_title = Редактировать как текст

edit_as_buffer_taken = строка { $line }: `{ $name }` уже существует

edit_as_buffer_unknown_handle = строка { $line }: неизвестный дескриптор { $handle }

edit_as_buffer_unreadable = не могу прочитать отредактированный буфер
