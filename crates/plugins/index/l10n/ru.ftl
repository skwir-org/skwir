index_background = Индекс на заднем плане

index_background_always = Всегда, пока открыто

index_background_description = Читает проиндексированные папки, пока вы оставляете Skwir в покое, поэтому поиск по содержимому отвечает из индекса.

index_background_description_more = Выключено: файлы читаются только по запросу поиска или по запросу на индексацию.

index_background_idle = Во время простоя

index_background_off = Выключенный

index_build = Индексировать сейчас

index_build_description = Прочитайте проиндексированные папки сейчас или названные, в зависимости от того, что указано в настройках фона; в фоновом режиме и заканчивается, когда все будет готово

index_build_not_indexed = { $folder } нет среди проиндексированных папок

index_folder_as_of = { $folder } · начиная с { $when }: {
    $read ->
    [one] Чтение файла { $read }
    [few] { $read } файла прочитаны
    [many] { $read } файлов прочитано
   *[other] Файлы { $read } читаются
    }, { $unread } нет

index_folder_checked = { $folder } · проверено { $when }: {
    $read ->
    [one] Чтение файла { $read }
    [few] { $read } файла прочитаны
    [many] { $read } файлов прочитано
   *[other] Файлы { $read } читаются
    }, { $unread } нет

index_folder_excluded = { $folder } · не индексируется: исключено из индекса путем исключения или наличия в нем маркера

index_folder_full = { $folder } · перестал учиться, индекс заполнен: {
    $read ->
    [one] Чтение файла { $read }
    [few] { $read } файла прочитаны
    [many] { $read } файлов прочитано
   *[other] Файлы { $read } читаются
    }, { $unread } нет

index_folder_gone = { $folder } · не найден

index_folder_private = { $folder } · не индексируется: является частным

index_folder_reading = { $folder } · читают, {
    $read ->
    [one] { $read } файл на данный момент
    [few] { $read } файла пока
    [many] { $read } файлов на данный момент
   *[other] Файлы { $read } на данный момент
    }

index_folder_remote = { $folder } · не индексируется: на сервере, файлы которого читаются только по запросу

index_folder_unread = { $folder } · еще не прочитано

index_folder_waits = { $folder } · ждет: { $why }

index_folders = Папки проиндексированы

index_folders_add = Добавить папку…

index_folders_add_command = Индексировать папку

index_folders_add_command_description = Добавить папку в прочитанные для поиска по содержимому

index_folders_add_home = Сама ваша домашняя папка не индексируется: добавьте в нее папки, файлы которых вы ищете, по тому, что они содержат

index_folders_add_not_text = { $folder } не может быть проиндексирован: настройки не могут сохранить его имя, которое не является текстовым

index_folders_add_within = { $folder } уже проиндексирован с { $root }

index_folders_description_first = Их файлы читаются один раз для поиска по тому, что они хранят.

index_folders_description_more = То, что исключено из индекса, не учитывается.

index_folders_list = Папки проиндексированы

index_folders_list_description = Папки проиндексированы, так как они перечислены на странице индекса: состояние каждой из них и то, что индексирует в фоновом режиме

index_folders_name = Папка

index_folders_note_off = Индексирование в фоновом режиме отключено: файлы считываются по запросу поиска или с помощью команды «Индексировать сейчас» в палитре.

index_folders_note_on = Читайте в фоновом режиме, пока оставляете Skwir в покое. Поиск по содержимому этих папок отвечает по индексу.

index_folders_remove = Прекратить индексирование папки

index_folders_remove_description = Вынести папку из прочитанных для поиска по содержимому и отпустить прочитанное из нее

index_folders_state = Состояние

index_forget = Забудьте об индексе

index_forget_description = Отпустите то, что было прочитано из проиндексированных папок или из названной: прочитайте еще раз при следующем запуске

index_max_mb = Самый большой прочитанный файл

index_max_mb_description_first = В мегабайтах.

index_max_mb_description_more = Файл большего размера не читается для индекса; поиск читает его, когда смотрит.

index_pause = Приостановить индексирование

index_pause_description = Больше не читайте файлы для индекса в фоновом режиме до возобновления

index_plugin_description = Поиск по содержимому находит слова в PDF-файлах и в любом текстовом файле; какие файлы читаются как текст, сохраняются для поиска

index_plugin_title = Индекс

index_resume = Возобновить индексирование

index_resume_description = Снова прочитайте файлы для индекса в фоновом режиме, как сказано в его настройках

index_room_mb = Место для чтения

index_room_mb_description_first = В мегабайтах, в кэше.

index_room_mb_description_more = После него самый старый прочитанный текст отпускается и при необходимости читается снова.

index_roots_data = Папки проиндексированы: { $shape }

index_status = Статус индекса

index_status_description = Каждая проиндексированная папка: проверяется ли ее индекс или когда, файлы читаются и не читаются, папки остаются без внимания и читается ли она

index_waits_battery = на батарее

index_waits_busy = компьютер занят

index_waits_input = ты используешь окно

index_waits_memory = память короткая

index_waits_no_idle = рабочий стол не сообщает, когда тебя нет дома

index_waits_off = индексирование было отключено

index_waits_user = вы приостановили индексирование

index_while_closed = Также пока Skwir закрыт

index_while_closed_description = Считывает проиндексированные папки через несколько минут после входа в систему, а затем каждый час, пока ваш сеанс простаивает.

index_while_closed_description_more = Он добавляет запись в диспетчер служб вашей системы, которая удаляется при выключении. Там, где на рабочем столе не написано, когда вас нет, ничего не читается.

index_while_closed_failed = Не удалось включить индексирование при закрытом Skwir: { $error }
