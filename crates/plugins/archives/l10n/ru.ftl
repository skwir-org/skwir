# Russian catalog of skwir-plugin-archives, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
archives_already_extracted_into = { $archive }: содержимое уже было распаковано в { $into }

# draft
archives_already_extracted_to = { $archive }: содержимое уже было распаковано в { $into }

# draft
archives_already_held = { $count ->
        [1] В { $archive } уже есть { $name }
        [one] В { $archive } уже есть { $count } элемент
        [few] В { $archive } уже есть { $count } элемента
        [many] В { $archive } уже есть { $count } элементов
       *[other] В { $archive } уже есть { $count } элемента
    }

# draft
archives_already_there = { $name } уже существует

# draft
archives_among_inputs = { $name } входит в число того, что добавляется в архив

# draft
archives_ask_as = { $count ->
        [1] Имя архива для { $name }
        [one] Имя архива для { $count } элемента
        [few] Имя архива для { $count } элементов
        [many] Имя архива для { $count } элементов
       *[other] Имя архива для { $count } элементов
    }

# draft
archives_ask_as_note = Расширение задаёт формат: { $endings }

# draft
archives_ask_with_password = { $count ->
        [1] Имя архива с паролем для { $name }
        [one] Имя архива с паролем для { $count } элемента
        [few] Имя архива с паролем для { $count } элементов
        [many] Имя архива с паролем для { $count } элементов
       *[other] Имя архива с паролем для { $count } элементов
    }

# draft
archives_ask_with_password_note = Зашифрованный архив ZIP: пароль будет запрошен на следующем шаге

# draft
archives_attributes_unread = не удалось прочитать теги и атрибуты { $name }

# draft
archives_cancelled_compress = Отменено: ничего не сжато

# draft
archives_cancelled_extract = Отменено: ничего не распаковано

# draft
archives_cannot_list_whole = Не удалось получить полный список содержимого { $name }

# draft
archives_choose_format = Выбрать формат…

# draft
archives_column_name = Имя

# draft
archives_column_size = Размер

# draft
archives_column_status = Состояние

# draft
archives_compress = Сжать

# draft
archives_compress_as = { $count ->
        [1] сжать { $name } в { $archive }
        [one] сжать { $count } элемент в { $archive }
        [few] сжать { $count } элемента в { $archive }
        [many] сжать { $count } элементов в { $archive }
       *[other] сжать { $count } элемента в { $archive }
    }

# draft
archives_compress_ask = Сжать…

# draft
archives_compress_ask_description = Спросить имя архива для выделенного (расширение задаёт его формат) и создать его

# draft
archives_compress_button = Сжать

# draft
archives_compress_description = Создать архив из выделенного или из указанных элементов рядом с ними или в `dest`: формат определяется расширением в `name` (.zip, .7z, .tar.gz, .tar.xz, .tar.zst, .tar.bz2, .tar), иначе `format`, иначе ZIP (план)

# draft
archives_compress_plan = { $count ->
        [1] сжать { $name }
        [one] сжать { $count } элемент
        [few] сжать { $count } элемента
        [many] сжать { $count } элементов
       *[other] сжать { $count } элемента
    }

# draft
archives_compressed_as = { $count ->
        [1] сжато: { $name } в { $archive }
        [one] сжато: { $count } элемент в { $archive }
        [few] сжато: { $count } элемента в { $archive }
        [many] сжато: { $count } элементов в { $archive }
       *[other] сжато: { $count } элемента в { $archive }
    }

# draft
archives_detail_encrypted = Зашифровано

# draft
archives_detail_files = Файлы

# draft
archives_detail_folders = Папки

# draft
archives_detail_unpacked = Размер после распаковки

# draft
archives_encrypted_members = { $count ->
        [one] { $count } элемент
        [few] { $count } элемента
        [many] { $count } элементов
       *[other] { $count } элемента
    }

# draft
archives_endings = .zip, .7z, .tar.gz, .tar.xz, .tar.zst, .tar.bz2 или .tar

# draft
archives_extract = Распаковать сюда

# draft
archives_extract_button = Распаковать

# draft
archives_extract_description = Распаковать каждый выделенный или указанный архив рядом с ним или в `dest`: из архива с одной папкой или одним файлом получается эта папка или этот файл, из архива с несколькими — папка с именем архива (план)

# draft
archives_extract_here = Распаковать сюда

# draft
archives_extract_into = распаковать { $archive } в { $into }

# draft
archives_extract_plan = { $count ->
        [1] распаковать { $name }
        [one] распаковать { $count } архив
        [few] распаковать { $count } архива
        [many] распаковать { $count } архивов
       *[other] распаковать { $count } архива
    }

# draft
archives_extract_to = распаковать { $archive } в { $into }

# draft
archives_extract_verb = Распаковать

# draft
archives_extracted_into = распаковано: { $archive } в { $into }

# draft
archives_extracted_to = распаковано: { $archive } в { $into }

# draft
archives_first_members = { $count ->
        [1] Показан только первый элемент · чтобы увидеть остальные, откройте архив в программе для архивов
       *[other] Показаны не все элементы, только первые { $count } · чтобы увидеть остальные, откройте архив в программе для архивов
    }

# draft
archives_folder_not_there = папки, в которую нужно поместить { $name }, нет

# draft
archives_format_differs = Имя { $name } означает формат { $said }, а указан формат { $asked }

# draft
archives_holds_archive = В { $there } находится { $archive } — архив, который нужно распаковать

# draft
archives_holds_input = В { $there } находится { $input }, а это нужно добавить в архив

# draft
archives_in_a_folder = архив должен находиться в папке

# draft
archives_member_not_previewed = Предпросмотр этого элемента недоступен (папка, ссылка или зашифрованный файл)

# draft
archives_no_format = В имени { $name } не указан формат: добавьте в конце { $endings }

# draft
archives_no_longer_there = { $name } больше не существует

# draft
archives_not_a_folder = { $name } — не папка

# draft
archives_not_a_folder_to_extract_into = { $name } — не папка, распаковать туда нельзя

# draft
archives_not_an_archive = { $name } — не архив

# draft
archives_not_in_archive = Файла { $member } больше нет в { $archive }

# draft
archives_not_placed = Не удалось поместить { $name } в { $folder }

# draft
archives_not_writable = В { $name } нельзя записывать: туда ничего не распаковано

# draft
archives_nothing_compressed = Ничего не сжимается, пока вы не сделаете выбор.

# draft
archives_nothing_extracted = Ничего не распаковывается, пока вы не сделаете выбор.

# draft
archives_nothing_to_compress = Нечего сжимать

# draft
archives_only_zip_password = Пароль может быть только у архива ZIP

# draft
archives_only_zip_password_end = Пароль может быть только у архива ZIP: добавьте в конце имени .zip

# draft
archives_password_again = Введите тот же пароль ещё раз для проверки

# draft
archives_password_differed = Пароли не совпали: новый пароль для { $name }

# draft
archives_password_empty = Пароль для { $name }: он не может быть пустым

# draft
archives_password_for = Пароль для { $name }

# draft
archives_password_new = Новый пароль для { $name }

# draft
archives_password_new_empty = Новый пароль для { $name }: он не может быть пустым

# draft
archives_password_next = Далее

# draft
archives_password_unasked = Архив { $name } должен быть зашифрован: пароль спрашивается в окне Skwir

# draft
archives_plugin_description = Показывать содержимое архивов ZIP, tar, 7z и других, просматривать их файлы без распаковки, распаковывать архивы («Распаковать сюда» в меню архива и при перетаскивании) и создавать их («Сжать» в меню выделенного)

# draft
archives_plugin_title = Архивы

# draft
archives_requirement = Просмотр, чтение, распаковка и создание архивов

# draft
archives_status_encrypted = Зашифровано

# draft
archives_status_link = Ссылка / особый

# draft
archives_through_link = { $name } — ссылка: через неё ничего не распаковывается

# draft
archives_title = { $count ->
        [one] Архив · { $count } элемент
        [few] Архив · { $count } элемента
        [many] Архив · { $count } элементов
       *[other] Архив · { $count } элемента
    }

# draft
archives_to_zip = В ZIP

# draft
archives_too_deep = { $count ->
        [one] Вложенность пути в архиве больше { $count } уровня
        [few] Вложенность пути в архиве больше { $count } уровней
        [many] Вложенность пути в архиве больше { $count } уровней
       *[other] Вложенность пути в архиве больше { $count } уровней
    }

# draft
archives_two_as_one = два элемента были бы распакованы под одним именем { $name }

# draft
archives_unasked = Архив { $name } зашифрован: пароль спрашивается в окне Skwir

# draft
archives_unknown_format = { $format } — неизвестный формат: укажите { $endings }

# draft
archives_unreadable = Не удалось прочитать { $name }

# draft
archives_went_missing = Во время создания пропало: { $name }

# draft
archives_with_password = С паролем…

# draft
archives_would_leave = распакованное в { $name } вышло бы за пределы этой папки

# draft
archives_wrong_password = Неверный пароль для { $name }: попробуйте ещё раз
