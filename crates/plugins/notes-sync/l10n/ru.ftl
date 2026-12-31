# Russian catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
notes_sync_add = Добавить папку

# draft
notes_sync_agree = Заметки папки { $folder } одинаковы здесь и на других ваших компьютерах

# draft
notes_sync_agree_many = { $count ->
        [one] Заметки { $count } папки одинаковы здесь и на других ваших компьютерах
        [few] Заметки { $count } папок одинаковы здесь и на других ваших компьютерах
        [many] Заметки { $count } папок одинаковы здесь и на других ваших компьютерах
       *[other] Заметки { $count } папки одинаковы здесь и на других ваших компьютерах
    }

# draft
notes_sync_ask_first = Заметки папки { $folder } готовы к первой синхронизации с другими вашими компьютерами

# draft
notes_sync_ask_waits = { $count ->
        [one] { $count } файл в { $folder } потерял заметки вне Skwir: убрать их и на других ваших компьютерах?
        [few] { $count } файла в { $folder } потеряли заметки вне Skwir: убрать их и на других ваших компьютерах?
        [many] { $count } файлов в { $folder } потеряли заметки вне Skwir: убрать их и на других ваших компьютерах?
       *[other] { $count } файла в { $folder } потеряли заметки вне Skwir: убрать их и на других ваших компьютерах?
    }

# draft
notes_sync_automatic = Синхронизировать автоматически

# draft
notes_sync_automatic_description = Пока Skwir открыт, заметки, изменённые на одном компьютере, меняются и на других.

# draft
notes_sync_automatic_more = Ваши изменения передаются через несколько секунд, а изменения с другого компьютера применяются, как только приходит его файл, без просмотра: каждая синхронизация есть в истории действий, и её можно отменить. Два случая ждут вашего просмотра: первая синхронизация папки и заметки, пропавшие вне Skwir.

# draft
notes_sync_automatic_synced = { $machines ->
        [0] Включено. Последняя синхронизация в { $time }; другие компьютеры ещё не синхронизировались.
        [one] Включено. Последняя синхронизация в { $time }, с { $machines } другим компьютером.
        [few] Включено. Последняя синхронизация в { $time }, с { $machines } другими компьютерами.
        [many] Включено. Последняя синхронизация в { $time }, с { $machines } другими компьютерами.
       *[other] Включено. Последняя синхронизация в { $time }, с { $machines } другими компьютерами.
    }

# draft
notes_sync_cancelled = остановлено до завершения

# draft
notes_sync_carry_did = ваша команда выполнена в папке синхронизации

# draft
notes_sync_carry_will = выполнить вашу команду в папке синхронизации

# draft
notes_sync_clear_did = { $name }: заметки убраны

# draft
notes_sync_clear_will = { $name }: убрать заметки

# draft
notes_sync_command = Синхронизировать заметки

# draft
notes_sync_command_description = Объединить заметки папки из notes-sync.folders (по её `id` или каждой) с тем, что другие компьютеры сообщают о её файлах в папке синхронизации, сохраняя последнее изменение каждой заметки: план, который задаёт заметки изменяемых здесь файлов, а затем записывает файл заметок этого компьютера

# draft
notes_sync_command_failed = Команда папки синхронизации завершилась с ошибкой: { $reason }

# draft
notes_sync_command_setting = Выполняемая команда

# draft
notes_sync_command_setting_description = Выполняется в папке синхронизации при каждой синхронизации — для инструмента, который не следит за папкой сам: git, rclone.

# draft
notes_sync_command_setting_more = Skwir записывает файл этого компьютера, выполняет команду, затем читает файлы других компьютеров; при автоматической синхронизации — не чаще раза в две минуты. В руководстве есть строки для git и для WebDAV. Skwir не хранит паролей: инструмент использует свои.

# draft
notes_sync_decided = { $count ->
        [one] Оценка или комментарий { $count } файла изменены здесь и на другом компьютере: сохранено последнее изменение.
        [few] Оценки или комментарии { $count } файлов изменены здесь и на другом компьютере: сохранены последние изменения.
        [many] Оценки или комментарии { $count } файлов изменены здесь и на другом компьютере: сохранены последние изменения.
       *[other] Оценки или комментарии { $count } файла изменены здесь и на другом компьютере: сохранены последние изменения.
    }

# draft
notes_sync_file_gone = Файл { $file } не найден, хотя эта папка уже синхронизировалась с ним: подключитесь к его серверу или подключите его диск. Чтобы начать заново, уберите папку из списка и добавьте её снова.

# draft
notes_sync_file_unread = не удалось прочитать { $file }: { $error }

# draft
notes_sync_file_unwritten = не удалось записать { $file }: { $error }

# draft
notes_sync_file_wrong = { $file }: { $reason }

# draft
notes_sync_folder = Папка

# draft
notes_sync_folder_description = Папка, заметки файлов которой синхронизируются, вместе со всем её содержимым

# draft
notes_sync_folders = Синхронизируемые папки

# draft
notes_sync_folders_description = Папки, теги, оценки и комментарии файлов которых одинаковы на ваших компьютерах.

# draft
notes_sync_folders_more = На каждом компьютере своя копия папки, где угодно: две копии связывают их имя и путь файла внутри.

# draft
notes_sync_later = Файл { $file } записан более новой версией Skwir: обновите Skwir, чтобы синхронизировать его

# draft
notes_sync_look = Просмотреть

# draft
notes_sync_machine_description = Имя файлов этого компьютера в папке синхронизации, создаётся один раз.

# draft
notes_sync_name = Имя на каждом компьютере

# draft
notes_sync_name_description = Одинаковое на каждом компьютере; если пусто — имя самой папки

# draft
notes_sync_name_shared = Несколько папок называются { $name }: дайте каждой своё имя в разделе Настройки › Теги и заметки

# draft
notes_sync_name_wrong = { $name } не может быть именем файла в любой системе: дайте папке { $folder } другое имя в разделе Настройки › Теги и заметки

# draft
notes_sync_no_folder = Папка { $id } не синхронизируется

# draft
notes_sync_no_header = это не файл заметок Skwir

# draft
notes_sync_no_place = Папка синхронизации не выбрана: укажите доступную другим вашим компьютерам в разделе Настройки › Теги и заметки

# draft
notes_sync_none = Ни одна папка не синхронизируется: добавьте папку в разделе Настройки › Теги и заметки

# draft
notes_sync_not_utf8 = это не текст UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_place = Папка синхронизации

# draft
notes_sync_place_description = Папка, доступная всем вашим компьютерам, где каждый хранит заметки своих файлов.

# draft
notes_sync_place_gone = папка синхронизации { $folder } недоступна: подключитесь к её серверу или подключите её диск, затем синхронизируйте ещё раз

# draft
notes_sync_place_more = Папка инструмента синхронизации (Syncthing, Nextcloud, Dropbox), папка сервера, открытая в Skwir, или копия git. Каждый компьютер пишет в ней свой файл, поэтому два никогда не пишут в один.

# draft
notes_sync_plugin_description = Теги, оценки и комментарии ваших папок, одинаковые на ваших компьютерах, через общую для них папку: инструмента синхронизации, сервера или копию git

# draft
notes_sync_plugin_title = Заметки на нескольких компьютерах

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
notes_sync_section = На нескольких компьютерах

# draft
notes_sync_set_already = { $name }: заметки уже синхронизированы

# draft
notes_sync_set_did = { $name }: заданы заметки: { $notes }

# draft
notes_sync_set_will = { $name }: задать заметки: { $notes }

# draft
notes_sync_settle_did = заметки папки { $folder } переданы другим вашим компьютерам

# draft
notes_sync_settle_will = передать заметки папки { $folder } другим вашим компьютерам

# draft
notes_sync_sync_now = Синхронизировать сейчас

# draft
notes_sync_tags = Также цвета, закреплённые теги и категории

# draft
notes_sync_tags_description = У ваших тегов одинаковые цвета, закрепление и категории с одним тегом на каждом компьютере.

# draft
notes_sync_tags_did = вашим тегам заданы цвета, закрепление и категории с других ваших компьютеров

# draft
notes_sync_tags_more = Они хранятся в папке синхронизации вместе с заметками, сохраняется последнее изменение каждого. Словарь тегов, помещённый в эту папку и добавленный на одном компьютере, используется на всех.

# draft
notes_sync_tags_tell_did = цвета, закрепление и категории ваших тегов переданы другим вашим компьютерам

# draft
notes_sync_tags_tell_will = передать цвета, закрепление и категории ваших тегов другим вашим компьютерам

# draft
notes_sync_tags_will = задать вашим тегам цвета, закрепление и категории с других ваших компьютеров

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
notes_sync_tell_did = { $name }: исчезнувшие здесь заметки убраны и на других ваших компьютерах

# draft
notes_sync_tell_tags_did = { $name }: теги { $tags } сняты и на других ваших компьютерах

# draft
notes_sync_tell_tags_will = { $name }: снять теги { $tags } и на других ваших компьютерах

# draft
notes_sync_tell_will = { $name }: убрать исчезнувшие здесь заметки и на других ваших компьютерах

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
        [one] { $count } имя — не текст UTF-8: файл заметок не может хранить его заметки.
        [few] { $count } имени — не текст UTF-8: файл заметок не может хранить их заметки.
        [many] { $count } имён — не текст UTF-8: файл заметок не может хранить их заметки.
       *[other] { $count } имени — не текст UTF-8: файл заметок не может хранить их заметки.
    }

# draft
notes_sync_unread = { $count ->
        [one] Не удалось прочитать заметки { $count } файла: они остаются как есть.
        [few] Не удалось прочитать заметки { $count } файлов: они остаются как есть.
        [many] Не удалось прочитать заметки { $count } файлов: они остаются как есть.
       *[other] Не удалось прочитать заметки { $count } файла: они остаются как есть.
    }

# draft
notes_sync_unsettle_did = заметки папки { $folder } оставлены здесь прежними

# draft
notes_sync_unsettle_will = оставить заметки папки { $folder } здесь прежними

# draft
notes_sync_untag_did = { $name }: сняты теги { $tags }

# draft
notes_sync_untag_will = { $name }: снять теги { $tags }

# draft
notes_sync_untags_did = вашим тегам возвращены прежние здесь цвета, закрепление и категории

# draft
notes_sync_untags_will = вернуть вашим тегам прежние здесь цвета, закрепление и категории

# draft
notes_sync_untell_did = { $name }: заметки возвращены на других ваших компьютерах

# draft
notes_sync_untell_will = { $name }: вернуть заметки на других ваших компьютерах

# draft
notes_sync_waits = { $count ->
        [one] { $count } файл потерял заметки вне Skwir: нажмите «Синхронизировать сейчас», чтобы просмотреть.
        [few] { $count } файла потеряли заметки вне Skwir: нажмите «Синхронизировать сейчас», чтобы просмотреть.
        [many] { $count } файлов потеряли заметки вне Skwir: нажмите «Синхронизировать сейчас», чтобы просмотреть.
       *[other] { $count } файла потеряли заметки вне Skwir: нажмите «Синхронизировать сейчас», чтобы просмотреть.
    }

# draft
notes_sync_waits_first = { $folder } ждёт первой синхронизации: нажмите «Синхронизировать сейчас», чтобы просмотреть её.

# draft
notes_sync_wrong_line = строка { $line } не содержит заметок файла
