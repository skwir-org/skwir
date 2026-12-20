# Russian catalog of skwir-plugin-index, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
index_background = Индексировать в фоне

# draft
index_background_always = Всегда, пока Skwir открыт

# draft
index_background_description = Читает индексируемые папки, пока вы не работаете со Skwir, чтобы поиск по содержимому отвечал из индекса.

# draft
index_background_description_more = Если выключено, файлы читаются, только когда этого требует поиск или когда вы запускаете индексирование сами.

# draft
index_background_idle = Во время простоя

# draft
index_background_off = Выключено

# draft
index_build = Индексировать сейчас

# draft
index_build_description = Прочитать индексируемые папки или одну указанную сейчас, независимо от настройки фонового индексирования; выполняется в фоне и завершается, когда всё прочитано

# draft
index_build_not_indexed = { $folder } не входит в число индексируемых папок

# draft
index_folder_as_of = { $folder } · по состоянию на { $when }: { $read ->
        [one] прочитан { $read } файл
        [few] прочитано { $read } файла
        [many] прочитано { $read } файлов
       *[other] прочитано { $read } файла
    }, не прочитано: { $unread }

# draft
index_folder_checked = { $folder } · индекс сверен { $when }: { $read ->
        [one] прочитан { $read } файл
        [few] прочитано { $read } файла
        [many] прочитано { $read } файлов
       *[other] прочитано { $read } файла
    }, не прочитано: { $unread }

# draft
index_folder_excluded = { $folder } · не индексируется: исключено из индекса настройками или файлом-меткой в самой папке

# draft
index_folder_full = { $folder } · чтение остановлено, индекс заполнен: { $read ->
        [one] прочитан { $read } файл
        [few] прочитано { $read } файла
        [many] прочитано { $read } файлов
       *[other] прочитано { $read } файла
    }, не прочитано: { $unread }

# draft
index_folder_gone = { $folder } · папка не найдена

# draft
index_folder_private = { $folder } · не индексируется: это личная папка

# draft
index_folder_reading = { $folder } · идёт чтение, пока { $read ->
        [one] прочитан { $read } файл
        [few] прочитано { $read } файла
        [many] прочитано { $read } файлов
       *[other] прочитано { $read } файла
    }

# draft
index_folder_remote = { $folder } · не индексируется: папка на сервере, файлы которого читаются только по запросу

# draft
index_folder_unread = { $folder } · файлы ещё не прочитаны

# draft
index_folder_waits = { $folder } · ожидание: { $why }

# draft
index_folders = Индексируемые папки

# draft
index_folders_add = Добавить папку…

# draft
index_folders_add_command = Индексировать папку

# draft
index_folders_add_command_description = Добавить папку к тем, файлы которых читаются для поиска по содержимому

# draft
index_folders_add_home = Сама домашняя папка не индексируется: добавьте те папки в ней, файлы которых вы ищете по содержимому

# draft
index_folders_add_not_text = { $folder } нельзя индексировать: имя этой папки — не текст, и настройки не могут его сохранить

# draft
index_folders_add_within = { $folder } уже индексируется вместе с { $root }

# draft
index_folders_description_first = Их файлы читаются один раз, чтобы искать по содержимому.

# draft
index_folders_description_more = То, что исключено из индекса, пропускается.

# draft
index_folders_list = Индексируемые папки

# draft
index_folders_list_description = Индексируемые папки, как их перечисляет страница «Индекс»: состояние каждой и то, чем занято фоновое индексирование

# draft
index_folders_name = Папка

# draft
index_folders_note_off = Фоновое индексирование выключено: файлы читаются, когда этого требует поиск или по команде «Индексировать сейчас» в палитре команд.

# draft
index_folders_note_on = Читаются в фоне, пока вы не работаете со Skwir. Поиск по содержимому в этих папках отвечает из индекса.

# draft
index_folders_remove = Прекратить индексирование папки

# draft
index_folders_remove_description = Убрать папку из тех, файлы которых читаются для поиска по содержимому, и забыть всё прочитанное из неё

# draft
index_folders_state = Состояние

# draft
index_forget = Забыть индекс

# draft
index_forget_description = Забыть всё прочитанное из индексируемых папок или из одной указанной: при следующем запуске индексирования файлы будут прочитаны снова

# draft
index_max_mb = Наибольший размер читаемого файла

# draft
index_max_mb_description_first = В мегабайтах.

# draft
index_max_mb_description_more = Файл большего размера не читается для индекса; его читает сам поиск, когда просматривает папку.

# draft
index_pause = Приостановить индексирование

# draft
index_pause_description = Не читать больше файлы для индекса в фоне, пока индексирование не будет возобновлено

# draft
index_plugin_description = Поиск по содержимому находит слова в PDF и в любых текстовых файлах; прочитанный из файлов текст хранится для последующих поисков

# draft
index_plugin_title = Индекс

# draft
index_resume = Возобновить индексирование

# draft
index_resume_description = Снова читать файлы для индекса в фоне, как задано в настройках

# draft
index_room_mb = Место для прочитанного текста

# draft
index_room_mb_description_first = В мегабайтах, в кеше.

# draft
index_room_mb_description_more = Когда место заканчивается, самый старый прочитанный текст удаляется из кеша и при необходимости читается снова.

# draft
index_roots_data = Индексируемые папки: { $shape }

# draft
index_status = Состояние индекса

# draft
index_status_description = Для каждой индексируемой папки: сверен ли её индекс или на какой момент он составлен, прочитанные и непрочитанные файлы, пропущенные папки и читается ли она сейчас

# draft
index_waits_battery = работа от батареи

# draft
index_waits_busy = компьютер занят

# draft
index_waits_input = вы работаете с окном

# draft
index_waits_memory = не хватает памяти

# draft
index_waits_no_idle = рабочая среда не сообщает, когда вас нет за компьютером

# draft
index_waits_off = индексирование выключено

# draft
index_waits_user = вы приостановили индексирование

# draft
index_while_closed = Также когда Skwir закрыт

# draft
index_while_closed_description = Читает индексируемые папки через несколько минут после входа в систему, а затем каждый час, пока сеанс простаивает.

# draft
index_while_closed_description_more = Для этого в диспетчер служб системы добавляется запись, которая удаляется при выключении. Если рабочая среда не сообщает, когда вас нет за компьютером, ничего не читается.

# draft
index_while_closed_failed = Не удалось включить индексирование при закрытом Skwir: { $error }
