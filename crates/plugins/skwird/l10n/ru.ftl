# Russian catalog of skwir-plugin-skwird, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
skwird_absent = skwird не установлен, поэтому поиск обходит папки одну за другой. skwird сразу отвечает на поиск по именам на целых дисках из индекса, который сам поддерживает актуальным; его можно получить на странице загрузки { $site }.

# draft
skwird_absent_get = Получить skwird

# draft
skwird_forget_volume = Забыть индекс диска

# draft
skwird_forget_volume_description = Прекратить индексирование съёмного диска в skwird, указав его идентификатор в том виде, как его пишет skwird, и удалить его индекс

# draft
skwird_index = индекс skwird

# draft
skwird_keep_live = Отслеживать для поиска

# draft
skwird_keep_live_description = Отслеживать папку в индексе skwird или прекратить: указанную, а если она не указана, выделенную

# draft
skwird_keep_live_item = Отслеживать для поиска

# draft
skwird_keep_live_menu = Пункт меню «Отслеживать для поиска»

# draft
skwird_keep_live_menu_description = Пункт меню, включающий отслеживание папки: появляется только после того, как поиск нашёл пользовательский движок skwird, который отслеживает папки

# draft
skwird_keep_live_one = Выделите одну папку, чтобы её отслеживать

# draft
skwird_keep_volume = Индексировать имена на диске

# draft
skwird_keep_volume_description = Поручить skwird индексировать имена файлов на съёмном диске, указав его идентификатор в том виде, как его пишет skwird, с этого момента и при каждом подключении

# draft
skwird_kept_add = Добавить папку…

# draft
skwird_kept_add_command = Отслеживать папку

# draft
skwird_kept_add_command_description = Добавить папку к тем, которые skwird отслеживает для поиска

# draft
skwird_kept_added = Добавленные вами

# draft
skwird_kept_bookmarks = Закладки

# draft
skwird_kept_data = Отслеживаемые папки: { $shape }

# draft
skwird_kept_description = Поиск внутри этих папок отвечает сразу и по актуальным данным; в остальных skwird сначала сверяет индекс, примерно полсекунды.

# draft
skwird_kept_description_more = Ваши Секреты в индекс skwird не попадают; кеши индексируются, но пропускаются при поиске, как задано в Исключениях.

# draft
skwird_kept_failed = { $folder } · не отслеживается: сбой наблюдения

# draft
skwird_kept_follow_command = Следовать источнику отслеживаемых папок

# draft
skwird_kept_follow_command_description = Отслеживать папки рабочей среды (own) или закладки по мере их появления и исчезновения либо прекратить это

# draft
skwird_kept_limit = { $folder } · не отслеживается: наблюдения системы заняты другими программами

# draft
skwird_kept_list = Отслеживаемые папки

# draft
skwird_kept_list_description = Папки, которые skwird отслеживает для поиска, как их перечисляет страница «Индекс»: группа каждой, отмечена ли она и что сообщает о ней skwird

# draft
skwird_kept_live = { $folder } · отслеживается

# draft
skwird_kept_missing = { $folder } · такой папки нет

# draft
skwird_kept_name = Папка

# draft
skwird_kept_no_source = { $source } — не источник отслеживаемых папок: own или bookmarks

# draft
skwird_kept_not = { $folder } · не отслеживается

# draft
skwird_kept_not_covered = { $folder } · не индексируется (сеть, точка подключения или исключение)

# draft
skwird_kept_not_saved = Список отслеживаемых папок не сохранён: { $error }

# draft
skwird_kept_note_none = Сейчас движок skwird не запущен: список будет отправлен при следующем поиске, который его запустит.

# draft
skwird_kept_note_none_off = Сейчас движок skwird не запущен: список будет отправлен, когда он запустится.

# draft
skwird_kept_note_share = Занято наблюдений: { $used } из { $size }. Если их не хватает, сначала отслеживаются добавленные вами папки, затем ваши папки, затем закладки.

# draft
skwird_kept_note_system = Системная служба skwird следит за всеми локальными папками: каждая уже отслеживается.

# draft
skwird_kept_note_user = Если наблюдений не хватает, сначала отслеживаются добавленные вами папки, затем ваши папки, затем закладки.

# draft
skwird_kept_own = Ваши папки

# draft
skwird_kept_pending = { $folder } · отслеживание включается…

# draft
skwird_kept_remove_command = Прекратить отслеживание папки

# draft
skwird_kept_remove_command_description = Убрать добавленную вами папку из тех, которые отслеживает skwird

# draft
skwird_kept_sending = { $folder } · отправляется в skwird

# draft
skwird_kept_share = { $folder } · не отслеживается: доля наблюдений уже занята папками выше

# draft
skwird_kept_state = Состояние

# draft
skwird_kept_system = { $folder } · отслеживается, как и все папки

# draft
skwird_kept_tick_command = Отметить отслеживаемую папку

# draft
skwird_kept_tick_command_description = Отслеживать папку из списка или нет, в зависимости от её отметки

# draft
skwird_kept_title = Отслеживаемые папки

# draft
skwird_kept_waiting = { $folder } · будет отслеживаться, когда запустится skwird

# draft
skwird_kept_within = { $folder } · отслеживается в составе { $within }

# draft
skwird_needs = Поиск с ответом из его индекса имён

# draft
skwird_plugin_description = Поиск отвечает из индекса имён всех файлов, который ведёт skwird, если тот подтверждает, что индекс актуален, и не обходит каждую папку

# draft
skwird_plugin_title = Индекс имён skwird

# draft
skwird_start = Запускать skwird, если он не запущен

# draft
skwird_start_description = Поиск или индексирование диска запускает движок skwird, который завершается через минуту после отключения последнего клиента.

# draft
skwird_start_description_more = При первом запуске читается вся домашняя папка: это занимает несколько секунд, а на время построения индекса — и память. Если выключено, запросы отправляются только уже запущенному движку.

# draft
skwird_volume_answer = Ответить, индексировать ли диск

# draft
skwird_volume_answer_description = Ответ на вопрос, который задаётся один раз при подключении съёмного диска: индексировать ли skwird имена на нём

# draft
skwird_volume_as_of = Проиндексировано по состоянию на { $when }, идёт сверка

# draft
skwird_volume_ask_contents = Индексировать { $label }, чтобы поиск сразу находил файлы на нём, а если включено фоновое индексирование, то и по содержимому? Индекс хранится на этом компьютере, но не на самом диске.

# draft
skwird_volume_away = Не подключено

# draft
skwird_volume_checked = Проиндексировано, сверено { $when }

# draft
skwird_volume_encrypted = { $name }: имена не индексируются — диск зашифрован, и индекс называл бы его файлы здесь, пока он заблокирован.

# draft
skwird_volume_forget = Забыть

# draft
skwird_volume_forget_refused = skwird отказался удалить индекс { $name }

# draft
skwird_volume_indexed = Проиндексировано

# draft
skwird_volume_item = Индексировать имена

# draft
skwird_volume_keep_again = Индексировать снова

# draft
skwird_volume_keep_refused = skwird отказался индексировать имена на { $name }

# draft
skwird_volume_live = Проиндексировано, отслеживается с { $when }

# draft
skwird_volume_menu = Пункт меню диска «Индексировать имена»

# draft
skwird_volume_menu_description = Пункт меню диска на боковой панели, который индексирует имена на нём или удаляет его индекс, если skwird в последний раз видел его подключённым и с идентификатором. Отвечает из памяти

# draft
skwird_volume_no = Нет

# draft
skwird_volume_not_forgotten = Индекс { $name } не удалён: не ответил ни один движок skwird, который индексирует диски.

# draft
skwird_volume_not_kept = Имена на { $name } не индексируются: не ответил ни один движок skwird, который индексирует диски.

# draft
skwird_volume_not_taken = Имена на { $name } не индексируются: skwird не принял этот диск.

# draft
skwird_volume_reading = Индексируется, идёт чтение

# draft
skwird_volume_released = Освобождено для извлечения

# draft
skwird_volume_still_kept = Индекс { $name } не удалён: skwird по-прежнему индексирует этот диск.

# draft
skwird_volume_twin = Отклонено: уже индексируется другой диск с тем же идентификатором

# draft
skwird_volume_unkept = Не индексируется в skwird

# draft
skwird_volume_unknown = Индексируется, когда запущен skwird

# draft
skwird_volume_yes = Да

# draft
skwird_volumes_description = Съёмные диски, имена файлов на которых индексирует skwird; каждый распознаётся по собственному идентификатору, а их индекс хранится на этом компьютере, но не на самих дисках.

# draft
skwird_volumes_description_more = Skwir спрашивает один раз, когда диск подключают при работающем skwird; включить индексирование диска или удалить его индекс можно и в меню диска на боковой панели.

# draft
skwird_volumes_list = Индексируемые диски

# draft
skwird_volumes_list_description = Съёмные диски, имена на которых индексирует skwird, как их перечисляет страница «Индекс»: идентификатор, метка и состояние каждого; из памяти

# draft
skwird_volumes_name = Диск

# draft
skwird_volumes_state_description = Что плагин skwird хранит о съёмных дисках: о каких из них уже был задан вопрос и метки индексируемых.

# draft
skwird_volumes_title = Индексируемые диски
