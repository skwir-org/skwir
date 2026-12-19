map_tiles_add_server = Добавить сервер тайлов

map_tiles_answered = тайловый сервер ответил { $status }

map_tiles_area = { $south }, { $west } — { $north }, { $east }

map_tiles_avif_notice = Плитки AVIF не рисуются: на карте показано, где в файле есть плитки

map_tiles_check_header_line = { $name }: значение заголовка — одна строка

map_tiles_check_header_name = { $name }: { $header } не является именем заголовка

map_tiles_check_header_reserved = { $name }: Skwir сам устанавливает заголовок { $header }

map_tiles_check_https = { $name }: адрес должен начинаться с https://

map_tiles_check_needs = { $name }: адрес требует { "{z}" }, { "{x}" } и { "{y}" } (или { "{-y}" }), или { "{q}" }

map_tiles_check_no_key = { $name }: { "{key}" } используется, но ключ API не установлен

map_tiles_check_subdomains = { $name }: адрес использует { "{s}" }, поэтому серверу нужны поддомены

map_tiles_check_unknown_part = { $name }: в адресе есть неизвестная часть { $part }

map_tiles_compressed = Тайлы сжаты { $compression }, который Skwir не читает

map_tiles_detail_area = Область

map_tiles_detail_attribution = Атрибуция

map_tiles_detail_count = Количество плиток

map_tiles_detail_description = Описание

map_tiles_detail_format = Формат

map_tiles_detail_layers = Слои

map_tiles_detail_name = Имя

map_tiles_detail_tiles = Плитка

map_tiles_detail_version = Версия

map_tiles_detail_zoom = Увеличить

map_tiles_directory_damaged = Директория архива повреждена

map_tiles_directory_ends = Каталог архива заканчивается раньше времени

map_tiles_directory_number = В каталоге архива содержится слишком большое число

map_tiles_format_avif = AVIF-изображения

map_tiles_format_jpeg = изображения в формате JPEG

map_tiles_format_png = PNG картинки

map_tiles_format_unknown = Неизвестный

map_tiles_format_vector = Векторные фигуры

map_tiles_format_webp = WebP-изображения

map_tiles_its_compressed = Его тайлы сжаты { $compression }, который Skwir не читает

map_tiles_layers = { $layers }

map_tiles_mbtiles_no_metadata = Не файл MBTiles: у него нет таблицы метаданных

map_tiles_mbtiles_no_tiles = Не файл MBTiles: в нем нет плиток

map_tiles_more_choices = серверы тайлов, которые вы добавляете

map_tiles_no_key = Ключ API { $name } отсутствует в связке ключей

map_tiles_no_server = Нет тайлового сервера { $id }

map_tiles_no_subdomains = У { $name } нет поддоменов для { "{s}" }

map_tiles_not_archive = Не тайловый архив

map_tiles_not_modified = сервер сказал, что тайл не менялся, но у Skwir его никогда не было

map_tiles_not_pmtiles = Не файл PMTiles

map_tiles_outline = Контур

map_tiles_outline_not = не общие данные

map_tiles_outline_number = число в структурных данных слишком длинное

map_tiles_outline_short = данные структуры заканчиваются раньше времени

map_tiles_outline_too_large = плитка не может быть такой большой

map_tiles_part_too_large = Часть архива слишком велика

map_tiles_plugin_description = Рисуйте карты на очертаниях земли, в автономном режиме или на OpenStreetMap или серверах плиток, которые вы добавляете после выбора, и предварительно просматривайте карты, хранящиеся в файлах (PMTiles, MBTiles). Только этот плагин использует сеть

map_tiles_plugin_title = Фоны карт

map_tiles_pmtiles_short = Не файл PMTiles: он заканчивается перед заголовком

map_tiles_pmtiles_version = Версия PMTiles { $version } не читается; версия 3

map_tiles_points_outside = Архив указывает за пределы себя

map_tiles_server_address = Адрес

map_tiles_server_address_description = Где плитка: { "{z}" }, { "{x}" } и { "{y}" } (или { "{-y}" }, считая снизу), или { "{q}" } для четырехклавишной клавиши; { "{s}" } для поддомена, { "{r}" } для @2x на плотном экране, { "{key}" } для ключа API

map_tiles_server_answered = { $name } ответил плиткой { $width }×{ $height }

map_tiles_server_attribution = Атрибуция

map_tiles_server_attribution_description = Что лицензия сервера просит показывать на карте под его тайлами

map_tiles_server_failed = { $name } не дал тайла: { $error }

map_tiles_server_headers = Заголовки

map_tiles_server_headers_description = Отправляется с каждым запросом: User-Agent заменяет Skwir, Referer, Authorization… { "{key}" } заменяется ключом API

map_tiles_server_key = API-ключ

map_tiles_server_key_description = Хранится в брелоке, а не в настройках. Поместите { "{key}" } в адрес или заголовок, по которому он идет

map_tiles_server_max_zoom = Самый глубокий зум

map_tiles_server_max_zoom_description = При более близком рассмотрении плитки этого увеличения увеличиваются

map_tiles_server_name = Имя

map_tiles_server_name_description = Как сервер называется в списке

map_tiles_server_name_example = Топографический

map_tiles_server_subdomains = Субдомены

map_tiles_server_subdomains_description = Что означает { "{s}" }, одно за другим

map_tiles_server_test = Тест

map_tiles_servers = Тайловые серверы

map_tiles_servers_description = Фоны с других серверов, на выбор в фоне карты или с карты.

map_tiles_source = Фон карты

map_tiles_source_description = На каких картах нарисованы.

map_tiles_source_description_more = Контур земли не нуждается в сети. OpenStreetMap и другие серверы загружают плитки, на которые вы смотрите, и сообщают им, куда вы смотрите.

map_tiles_test_server = Тестирование тайлового сервера

map_tiles_test_server_description = Спросите у тайлового сервера одну тайл прямо сейчас и скажите, что он ответил

map_tiles_tile_count = { $count }

map_tiles_tile_too_large = Плитка архива слишком велика

map_tiles_tiles_notice = Его тайлы не рисуются: на карте показано, где в файле есть тайлы

map_tiles_title = { $format } · { $name }

map_tiles_too_deep = Каталоги архива расположены слишком глубоко

map_tiles_unnamed_server = Тайловый сервер

map_tiles_unreadable_notice = { $why }: на карте показано, где есть плитки

map_tiles_vector_notice = Векторные тайлы не рисуются: на карте видно, где в файле есть тайлы

map_tiles_zoom_level = { $level }

map_tiles_zoom_range = { $from } — { $to }
