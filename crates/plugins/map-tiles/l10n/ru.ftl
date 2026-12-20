# Russian catalog of skwir-plugin-map-tiles, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
map_tiles_add_server = Добавить сервер фрагментов

# draft
map_tiles_answered = сервер фрагментов ответил { $status }

# draft
map_tiles_area = от { $south }; { $west } до { $north }; { $east }

# draft
map_tiles_avif_notice = Фрагменты AVIF не отображаются: карта показывает, для каких мест они есть в файле

# draft
map_tiles_check_header_line = { $name }: значение заголовка должно занимать одну строку

# draft
map_tiles_check_header_name = { $name }: { $header } — недопустимое имя заголовка

# draft
map_tiles_check_header_reserved = { $name }: заголовок { $header } Skwir задаёт сам

# draft
map_tiles_check_https = { $name }: адрес должен начинаться с https://

# draft
map_tiles_check_needs = { $name }: в адресе нужны { "{z}" }, { "{x}" } и { "{y}" } (или { "{-y}" }) либо { "{q}" }

# draft
map_tiles_check_no_key = { $name }: используется { "{key}" }, но ключ API не задан

# draft
map_tiles_check_subdomains = { $name }: в адресе есть { "{s}" }, поэтому серверу нужны поддомены

# draft
map_tiles_check_unknown_part = { $name }: в адресе неизвестная часть { $part }

# draft
map_tiles_compressed = Фрагменты сжаты методом { $compression }, который Skwir не читает

# draft
map_tiles_detail_area = Область

# draft
map_tiles_detail_attribution = Указание авторства

# draft
map_tiles_detail_count = Число фрагментов

# draft
map_tiles_detail_description = Описание

# draft
map_tiles_detail_format = Формат

# draft
map_tiles_detail_layers = Слои

# draft
map_tiles_detail_name = Название

# draft
map_tiles_detail_tiles = Фрагменты

# draft
map_tiles_detail_version = Версия

# draft
map_tiles_detail_zoom = Масштаб

# draft
map_tiles_directory_damaged = Оглавление архива повреждено

# draft
map_tiles_directory_ends = Оглавление архива обрывается

# draft
map_tiles_directory_number = В оглавлении архива слишком большое число

# draft
map_tiles_format_avif = Изображения AVIF

# draft
map_tiles_format_jpeg = Изображения JPEG

# draft
map_tiles_format_png = Изображения PNG

# draft
map_tiles_format_unknown = Неизвестно

# draft
map_tiles_format_vector = Векторные фигуры

# draft
map_tiles_format_webp = Изображения WebP

# draft
map_tiles_its_compressed = Его фрагменты сжаты методом { $compression }, который Skwir не читает

# draft
map_tiles_layers = { $layers }

# draft
map_tiles_mbtiles_no_metadata = Это не файл MBTiles: в нём нет таблицы метаданных

# draft
map_tiles_mbtiles_no_tiles = Это не файл MBTiles: в нём нет фрагментов

# draft
map_tiles_more_choices = добавленные вами серверы фрагментов

# draft
map_tiles_no_key = Ключа API для { $name } нет в связке ключей

# draft
map_tiles_no_server = Нет сервера фрагментов { $id }

# draft
map_tiles_no_subdomains = У { $name } нет поддоменов для { "{s}" }

# draft
map_tiles_not_archive = Это не архив фрагментов карты

# draft
map_tiles_not_modified = сервер ответил, что фрагмент не изменился, но у Skwir его никогда не было

# draft
map_tiles_not_pmtiles = Это не файл PMTiles

# draft
map_tiles_outline = Контуры суши

# draft
map_tiles_outline_not = это не данные контуров

# draft
map_tiles_outline_number = слишком длинное число в данных контуров

# draft
map_tiles_outline_short = данные контуров обрываются

# draft
map_tiles_outline_too_large = фрагмент не может быть таким большим

# draft
map_tiles_part_too_large = Часть архива слишком велика

# draft
map_tiles_plugin_description = Рисовать карты на контурах суши без сети либо, если вы это выберете, на OpenStreetMap или добавленных вами серверах фрагментов, и показывать в предпросмотре карты, хранящиеся в файлах (PMTiles, MBTiles). Сеть использует только этот плагин

# draft
map_tiles_plugin_title = Фоны карт

# draft
map_tiles_pmtiles_short = Это не файл PMTiles: он обрывается до конца заголовка

# draft
map_tiles_pmtiles_version = PMTiles версии { $version } не поддерживается, только версия 3

# draft
map_tiles_points_outside = Архив ссылается за свои пределы

# draft
map_tiles_server_address = Адрес

# draft
map_tiles_server_address_description = Где находится фрагмент: { "{z}" }, { "{x}" } и { "{y}" } (или { "{-y}" }, если отсчёт снизу) либо { "{q}" } для quadkey; { "{s}" } — поддомен, { "{r}" } — @2x на экране высокой плотности, { "{key}" } — ключ API

# draft
map_tiles_server_answered = { $name } отвечает: получен фрагмент { $width }×{ $height }

# draft
map_tiles_server_attribution = Указание авторства

# draft
map_tiles_server_attribution_description = Что по лицензии сервера нужно показывать на карте с его фрагментами

# draft
map_tiles_server_failed = От { $name } не получен фрагмент: { $error }

# draft
map_tiles_server_headers = Заголовки

# draft
map_tiles_server_headers_description = Отправляются с каждым запросом: User-Agent вместо заданного Skwir, Referer, Authorization… { "{key}" } заменяется ключом API

# draft
map_tiles_server_key = Ключ API

# draft
map_tiles_server_key_description = Хранится в связке ключей, а не в настройках. Укажите { "{key}" } в адресе или заголовке там, где он нужен

# draft
map_tiles_server_max_zoom = Наибольший масштаб

# draft
map_tiles_server_max_zoom_description = При большем приближении фрагменты этого масштаба растягиваются

# draft
map_tiles_server_name = Название

# draft
map_tiles_server_name_description = Как сервер называется в списке

# draft
map_tiles_server_name_example = Топографическая

# draft
map_tiles_server_subdomains = Поддомены

# draft
map_tiles_server_subdomains_description = Что по очереди подставляется вместо { "{s}" }

# draft
map_tiles_server_test = Проверить

# draft
map_tiles_servers = Серверы фрагментов

# draft
map_tiles_servers_description = Фоны с других серверов: их можно выбрать в настройке «Фон карты» или на самой карте.

# draft
map_tiles_source = Фон карты

# draft
map_tiles_source_description = На чём рисуются карты.

# draft
map_tiles_source_description_more = Контурам суши сеть не нужна. С OpenStreetMap и других серверов загружаются фрагменты, которые вы просматриваете, и по ним серверу видно, какие места вы смотрите.

# draft
map_tiles_test_server = Проверить сервер фрагментов

# draft
map_tiles_test_server_description = Запросить сейчас у сервера один фрагмент и сообщить, что он ответил

# draft
map_tiles_tile_count = { $count }

# draft
map_tiles_tile_too_large = Фрагмент архива слишком велик

# draft
map_tiles_tiles_notice = Его фрагменты не отображаются: карта показывает, для каких мест они есть в файле

# draft
map_tiles_title = { $format } · { $name }

# draft
map_tiles_too_deep = Слишком глубокая вложенность оглавлений архива

# draft
map_tiles_unnamed_server = Сервер фрагментов

# draft
map_tiles_unreadable_notice = { $why }: карта показывает, для каких мест фрагменты есть

# draft
map_tiles_vector_notice = Векторные фрагменты не отображаются: карта показывает, для каких мест они есть в файле

# draft
map_tiles_zoom_level = { $level }

# draft
map_tiles_zoom_range = от { $from } до { $to }
