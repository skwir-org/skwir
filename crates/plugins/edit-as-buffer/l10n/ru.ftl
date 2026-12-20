# Russian catalog of skwir-plugin-edit-as-buffer, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
edit_as_buffer_command = Редактировать как текст…

# draft
edit_as_buffer_command_description = Открыть список файлов в $EDITOR; после сохранения предлагается план для просмотра

# draft
edit_as_buffer_duplicate_handle = строка { $line }: номер { $handle } встречается дважды

# draft
edit_as_buffer_duplicate_target = `{ $name }` указано сразу в нескольких строках

# draft
edit_as_buffer_editor_exited = редактор завершился с ошибкой: { $status }

# draft
edit_as_buffer_editor_failed = сбой редактора

# draft
edit_as_buffer_empty_name = имя не может быть пустым

# draft
edit_as_buffer_failed = редактирование как текста: { $error }

# draft
edit_as_buffer_header = # Skwir: отредактируйте этот список, сохраните его и закройте редактор.
    #   изменить имя             -> переименовать
    #   удалить строку           -> переместить в корзину
    #   имя с косой чертой       -> переместить в эту папку (при необходимости создать)
    #   новая строка с / в конце -> новая папка
    # Не меняйте номер в начале строки. Порядок строк не важен.
    # В именах \\ — это обратная косая черта, а \xHH — байт как есть
    # (\x0a — перевод строки, \x20 — пробел в начале или в конце).

# draft
edit_as_buffer_invalid_name = строка { $line }: недопустимое имя `{ $name }`: { $reason }

# draft
edit_as_buffer_menu = Редактировать как текст…

# draft
edit_as_buffer_new_file = строка { $line }: создавать файлы нельзя (`{ $name }`); чтобы создать папку, завершите строку знаком /

# draft
edit_as_buffer_no_changes = редактирование как текста: изменений нет

# draft
edit_as_buffer_no_pane = такой панели нет

# draft
edit_as_buffer_not_yet = Редактирование имён в редакторе пока недоступно в { $system }

# draft
edit_as_buffer_nothing_open = в панели ничего не открыто

# draft
edit_as_buffer_outside = путь не должен выходить за пределы этой папки

# draft
edit_as_buffer_plan = изменить { $folder }

# draft
edit_as_buffer_plugin_description = Редактировать список файлов в вашем редакторе; внесённые изменения становятся планом для просмотра

# draft
edit_as_buffer_plugin_title = Редактирование как текста

# draft
edit_as_buffer_taken = строка { $line }: `{ $name }` уже существует

# draft
edit_as_buffer_unknown_handle = строка { $line }: неизвестный номер { $handle }

# draft
edit_as_buffer_unreadable = не удалось прочитать отредактированный список
