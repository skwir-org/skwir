# Russian catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
notes_sync_add = Добавить папку

# draft
notes_sync_agree = Заметки в папке { $folder } и в её файле заметок совпадают

# draft
notes_sync_agree_many = { $count ->
        [one] Заметки в { $count } папке и в её файле заметок совпадают
        [few] Заметки в { $count } папках и в их файлах заметок совпадают
        [many] Заметки в { $count } папках и в их файлах заметок совпадают
       *[other] Заметки в { $count } папки и в их файлах заметок совпадают
    }

# draft
notes_sync_cancelled = остановлено до завершения

# draft
notes_sync_changed_since = Файл { $file } изменён после того, как был прочитан: синхронизируйте ещё раз

# draft
notes_sync_command = Синхронизировать заметки

# draft
notes_sync_command_description = Объединить заметки папки из списка notes-sync.folders (по её `id` или всех папок) с её файлом заметок с подсчётом изменений каждой заметки, относительно последней синхронизации на этом компьютере: план, который задаёт заметки изменившихся здесь файлов, а затем записывает файл заметок

# draft
notes_sync_decided_here = { $count ->
        [one] У { $count } файла оценка или комментарий изменены и здесь, и на другом компьютере: сохранена версия этого компьютера.
        [few] У { $count } файлов оценки или комментарии изменены и здесь, и на другом компьютере: сохранены версии этого компьютера.
        [many] У { $count } файлов оценки или комментарии изменены и здесь, и на другом компьютере: сохранены версии этого компьютера.
       *[other] У { $count } файла оценки или комментарии изменены и здесь, и на другом компьютере: сохранены версии этого компьютера.
    }

# draft
notes_sync_file = Файл заметок

# draft
notes_sync_file_description = Файл, где хранятся её заметки, создаётся при первой синхронизации: в папке, доступной с других ваших компьютеров

# draft
notes_sync_file_gone = Файл { $file } не найден, хотя эта папка уже синхронизировалась с ним: подключитесь к его серверу или подключите его диск. Чтобы начать заново, уберите папку из списка и добавьте её снова.

# draft
notes_sync_file_shared = { $file } — файл заметок нескольких папок: задайте каждой свой в разделе Настройки › Теги и заметки

# draft
notes_sync_file_unread = не удалось прочитать { $file }: { $error }

# draft
notes_sync_file_wrong = { $file }: { $reason }

# draft
notes_sync_folder = Папка

# draft
notes_sync_folder_description = Папка, заметки о файлах которой хранятся, включая всё её содержимое

# draft
notes_sync_folder_gone = папка с файлом { $file } недоступна: подключитесь к её серверу или подключите её диск, затем синхронизируйте ещё раз

# draft
notes_sync_folders = Заметки в файле

# draft
notes_sync_folders_description = Теги, оценки и комментарии каждой папки хранятся в файле заметок, доступном и с других ваших компьютеров.

# draft
notes_sync_folders_more = Храните его в папке, которую синхронизирует программа синхронизации, в папке на сервере или в рабочей копии git. Синхронизация объединяет его с собственными заметками файлов здесь и на каждом компьютере.

# draft
notes_sync_later = Файл { $file } записан более новой версией Skwir: обновите Skwir, чтобы синхронизировать его

# draft
notes_sync_no_folder = Нет папки { $id }, заметки которой хранятся в файле заметок

# draft
notes_sync_no_header = это не файл заметок Skwir

# draft
notes_sync_none = Ни одна папка не хранит заметки в файле заметок: добавьте папку в разделе Настройки › Теги и заметки

# draft
notes_sync_not_utf8 = это не текст UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_plugin_description = Теги, оценки и комментарии папки хранятся в файле заметок там, где вы выберете (в синхронизируемой папке, в папке на сервере, в рабочей копии git), и при синхронизации объединяются с собственными заметками файлов

# draft
notes_sync_plugin_title = Заметки на нескольких компьютерах

# draft
notes_sync_put_back_did = возвращено прежнее состояние: { $file }

# draft
notes_sync_put_back_will = вернуть { $file } в прежнее состояние

# draft
notes_sync_retag_did = { $name }: добавлены теги { $tags }, сняты { $gone }

# draft
notes_sync_retag_will = { $name }: добавить теги { $tags }, снять { $gone }

# draft
notes_sync_root_encrypted = { $folder } находится на зашифрованном диске или в хранилище: файл заметок содержал бы имена и заметки её файлов в незашифрованном виде

# draft
notes_sync_root_not_read = не удалось прочитать { $folder }: { $error }

# draft
notes_sync_root_private = { $folder } — личная папка: в ней ничего не читается

# draft
notes_sync_set_already = { $name }: заметки уже синхронизированы

# draft
notes_sync_set_did = { $name }: заданы синхронизированные заметки

# draft
notes_sync_set_will = { $name }: задать синхронизированные заметки

# draft
notes_sync_sync_now = Синхронизировать сейчас

# draft
notes_sync_task = Синхронизация заметок папки { $folder }

# draft
notes_sync_task_many = { $count ->
        [one] Синхронизация заметок { $count } папки
        [few] Синхронизация заметок { $count } папок
        [many] Синхронизация заметок { $count } папок
       *[other] Синхронизация заметок { $count } папки
    }

# draft
notes_sync_title = синхронизировать заметки папки { $folder }

# draft
notes_sync_title_many = { $count ->
        [one] синхронизировать заметки { $count } папки
        [few] синхронизировать заметки { $count } папок
        [many] синхронизировать заметки { $count } папок
       *[other] синхронизировать заметки { $count } папки
    }

# draft
notes_sync_unnamed = { $count ->
        [one] { $count } имя не является текстом UTF-8: его заметки нельзя хранить в файле заметок.
        [few] { $count } имени не являются текстом UTF-8: их заметки нельзя хранить в файле заметок.
        [many] { $count } имён не являются текстом UTF-8: их заметки нельзя хранить в файле заметок.
       *[other] { $count } имени не являются текстом UTF-8: их заметки нельзя хранить в файле заметок.
    }

# draft
notes_sync_unread = { $count ->
        [one] Не удалось прочитать заметки { $count } файла: они оставлены как есть.
        [few] Не удалось прочитать заметки { $count } файлов: они оставлены как есть.
        [many] Не удалось прочитать заметки { $count } файлов: они оставлены как есть.
       *[other] Не удалось прочитать заметки { $count } файла: они оставлены как есть.
    }

# draft
notes_sync_untag_did = { $name }: сняты теги { $tags }

# draft
notes_sync_untag_will = { $name }: снять теги { $tags }

# draft
notes_sync_write_did = заметки папки { $folder } сохранены в { $file }

# draft
notes_sync_write_will = сохранить заметки папки { $folder } в { $file }

# draft
notes_sync_wrong_line = строка { $line } не содержит заметок файла
