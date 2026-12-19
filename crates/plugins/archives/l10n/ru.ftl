archives_already_extracted_into = { $archive } уже был извлечен в { $into }

archives_already_extracted_to = { $archive } уже был извлечен в { $into }

archives_already_held = {
    $count ->
    [1] { $archive } уже провел { $name }
   *[other] { $archive } уже содержит элементы { $count }
    }

archives_already_there = { $name } уже есть

archives_among_inputs = { $name } входит в число того, что попадает в архив

archives_ask_as = {
    $count ->
    [1] Сжать { $name } как
   *[other] Сжимайте элементы { $count } как
    }

archives_ask_as_note = В его окончании указан формат: { $endings }

archives_ask_with_password = {
    $count ->
    [1] Сжать { $name } с паролем, как
   *[other] Сжимайте элементы { $count } с помощью пароля, как
    }

archives_ask_with_password_note = ZIP-архив в зашифрованном виде: далее запрашивается его пароль

archives_attributes_unread = теги и атрибуты { $name } не удалось прочитать

archives_cancelled_compress = Отменено: ничего не было сжато

archives_cancelled_extract = Отменено: ничего не было извлечено

archives_cannot_list_whole = { $name } не может быть указан целиком

archives_choose_format = Выберите Формат…

archives_column_name = Имя

archives_column_size = Размер

archives_column_status = Статус

archives_compress = Компресс

archives_compress_as = {
    $count ->
    [1] сжать { $name } как { $archive }
   *[other] сжимать элементы { $count } как { $archive }
    }

archives_compress_ask = Компресс…

archives_compress_ask_description = Спросите имя архива подборки, его окончание с указанием его формата и сделайте это

archives_compress_button = Компресс

archives_compress_description = создать архив выбора или данных записей рядом с ними или в `dest`: его формат соответствует тому, на что заканчивается `name` (.zip,.7z,.tar.gz,.tar.xz,.tar.zst,.tar.bz2,.tar), иначе `format`, иначе ZIP (план)

archives_compress_plan = {
    $count ->
    [1] сжать { $name }
   *[other] сжимать элементы { $count }
    }

archives_compressed_as = {
    $count ->
    [1] сжатый { $name } как { $archive }
   *[other] сжатые элементы { $count } как { $archive }
    }

archives_detail_encrypted = Зашифрованный

archives_detail_files = Файлы

archives_detail_folders = Папки

archives_detail_unpacked = Распаковано

archives_encrypted_members = {
    $count ->
    [one] Участник { $count }
    [few] { $count } участника
    [many] { $count } участников
   *[other] Участники { $count }
    }

archives_endings = .zip,.7z,.tar.gz,.tar.xz,.tar.zst,.tar.bz2 или.tar

archives_extract = Извлечь здесь

archives_extract_button = Извлекать

archives_extract_description = извлечь каждый выбранный архив или указанные записи рядом с ним или в `dest`: архив одной папки или файла дает эту папку или файл, один из нескольких - папку, названную в его честь (план)

archives_extract_here = Извлечь здесь

archives_extract_into = извлечь { $archive } в { $into }

archives_extract_plan = {
    $count ->
    [1] извлечь { $name }
   *[other] извлечь архивы { $count }
    }

archives_extract_to = извлечь { $archive } в { $into }

archives_extract_verb = Извлекать

archives_extracted_into = извлек { $archive } в { $into }

archives_extracted_to = извлечен { $archive } в { $into }

archives_first_members = {
    $count ->
    [1] В списке указан только первый участник · остальные откройте архив в архивном приложении
   *[other] В списке указаны только первые участники { $count } · остальные откройте архив в архивном приложении
    }

archives_folder_not_there = папки { $name } там нет

archives_format_differs = { $name } говорит { $said }, а формат { $asked }

archives_holds_archive = { $there } содержит { $archive }, архив для распаковки

archives_holds_input = { $there } содержит { $input }, который уходит в архив

archives_in_a_folder = архив находится в папке

archives_member_not_previewed = Этот участник не может быть просмотрен (каталог, ссылка или зашифрованный файл)

archives_no_format = { $name } говорит: нет формата: завершите его { $endings }

archives_no_longer_there = { $name } больше нет

archives_not_a_folder = { $name } — это не папка

archives_not_a_folder_to_extract_into = { $name } — это не папка для распаковки

archives_not_an_archive = { $name } - это не архив

archives_not_in_archive = { $member } больше нет в { $archive }

archives_not_placed = { $name } не удалось поместить в { $folder }

archives_not_writable = { $name } нельзя записать: в него ничего не извлекается

archives_nothing_compressed = Ничего не сжимается, пока вы не выберете.

archives_nothing_extracted = Ничего не извлекается, пока вы не выберете.

archives_nothing_to_compress = Нечего сжимать

archives_only_zip_password = Только ZIP-архив может иметь пароль

archives_only_zip_password_end = Только ZIP-архив может иметь пароль: заканчивайте его имя на.zip

archives_password_again = Еще раз тот же пароль, чтобы быть в этом уверенным

archives_password_differed = Два пароля различались: пароль для { $name }

archives_password_empty = Пароль для { $name }: не может быть пустым

archives_password_for = Пароль для { $name }

archives_password_new = Пароль для { $name }

archives_password_new_empty = Пароль для { $name }: он не может быть пустым

archives_password_next = Следующий

archives_password_unasked = { $name } будет зашифрован: его пароль запрашивается в окне Skwir

archives_plugin_description = Перечислите содержимое ZIP, tar, 7z и других архивов, просмотрите их элементы без распаковки, извлеките их (Извлечь здесь, в меню архива и в дропах) и создайте их (Сжать, в меню того, что вы выбираете)

archives_plugin_title = Архивы

archives_requirement = Листинг, чтение, извлечение и создание архивов

archives_status_encrypted = Зашифрованный

archives_status_link = Ссылка / специальный

archives_through_link = { $name } — ссылка: по ней ничего не извлекается

archives_title = {
    $count ->
    [one] Архив · Участник { $count }
    [few] Архив · { $count } участника
    [many] Архив · { $count } участников
   *[other] Архив · Участники { $count }
    }

archives_to_zip = В ZIP

archives_too_deep = {
    $count ->
    [one] Путь к архиву превышает компонент { $count }
    [few] Путь к архиву превышает { $count } компонента
    [many] Путь к архиву превышает { $count } компонентов
   *[other] Путь к архиву превышает компоненты { $count }
    }

archives_two_as_one = два элемента будут извлечены как { $name }

archives_unasked = { $name } зашифрован: его пароль запрашивается в окне Skwir

archives_unknown_format = { $format } здесь не формат: скажем, один из { $endings }

archives_unreadable = { $name } не удалось прочитать

archives_went_missing = { $name } пропал при создании

archives_with_password = С паролем…

archives_would_leave = то, что извлечено в { $name }, оставит его

archives_wrong_password = Неверный пароль для { $name }: повторите попытку
