# Russian catalog of skwir-plugin-geo, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
geo_already_at = { $name } уже имеет координаты { $lat }; { $lon }

# draft
geo_already_no_location = В { $name } уже не было данных о местоположении

# draft
geo_altitude_flight = { $feet } фт · { $metres } м

# draft
geo_altitude_flight_ground = { $feet } фт · { $metres } м над землёй

# draft
geo_altitude_flight_takeoff = { $feet } фт · { $metres } м над точкой взлёта

# draft
geo_altitude_ground = { $metres } м над землёй

# draft
geo_altitude_takeoff = { $metres } м над точкой взлёта

# draft
geo_changed_since = Файл { $name } изменился после составления плана

# draft
geo_clocks_corrected = { $sign ->
        [plus] поправка часов камер: +{ $seconds } с
       *[minus] поправка часов камер: −{ $seconds } с
    }

# draft
geo_compass_e = В

# draft
geo_compass_n = С

# draft
geo_compass_ne = СВ

# draft
geo_compass_nw = СЗ

# draft
geo_compass_s = Ю

# draft
geo_compass_se = ЮВ

# draft
geo_compass_sw = ЮЗ

# draft
geo_compass_w = З

# draft
geo_contents_areas = { $count ->
        [one] { $count } область
        [few] { $count } области
        [many] { $count } областей
       *[other] { $count } области
    }

# draft
geo_contents_routes = { $count ->
        [one] { $count } маршрут
        [few] { $count } маршрута
        [many] { $count } маршрутов
       *[other] { $count } маршрута
    }

# draft
geo_contents_tracks = { $count ->
        [one] { $count } трек
        [few] { $count } трека
        [many] { $count } треков
       *[other] { $count } трека
    }

# draft
geo_contents_waypoints = { $count ->
        [one] { $count } путевая точка
        [few] { $count } путевые точки
        [many] { $count } путевых точек
       *[other] { $count } путевой точки
    }

# draft
geo_damaged = Файл повреждён ({ $why }); показано то, что было до повреждения

# draft
geo_dropped_places = { $count ->
        [one] Ещё { $count } место не показано на карте
        [few] Ещё { $count } места не показаны на карте
        [many] Ещё { $count } мест не показано на карте
       *[other] Ещё { $count } места не показано на карте
    }

# draft
geo_exiftool_cannot_write = ExifTool не умеет записывать местоположение в { $name }

# draft
geo_exiftool_could_not_write = ExifTool не удалось записать { $name }: { $why }

# draft
geo_exiftool_missing = Чтобы записывать местоположение в изображения, установите ExifTool

# draft
geo_exiftool_unreadable = ExifTool не удалось прочитать файл

# draft
geo_fact_areas = Области

# draft
geo_fact_climb = Набор высоты

# draft
geo_fact_created_by = Создано с помощью

# draft
geo_fact_cruise = Крейсерская высота

# draft
geo_fact_departure = Пункт отправления

# draft
geo_fact_descent = Сброс высоты

# draft
geo_fact_description = Описание

# draft
geo_fact_destination = Пункт назначения

# draft
geo_fact_distance = Расстояние

# draft
geo_fact_duration = Продолжительность

# draft
geo_fact_ended = Окончание

# draft
geo_fact_flight_height = Высота полёта

# draft
geo_fact_highest_point = Высшая точка

# draft
geo_fact_highest_waypoint = Высшая путевая точка

# draft
geo_fact_legs = Участки

# draft
geo_fact_lowest_point = Низшая точка

# draft
geo_fact_moving_speed = Скорость в движении

# draft
geo_fact_moving_time = Время в движении

# draft
geo_fact_name = Название

# draft
geo_fact_points = Точки

# draft
geo_fact_route_distance = Длина маршрутов

# draft
geo_fact_routes = Маршруты

# draft
geo_fact_start = Начальная точка

# draft
geo_fact_started = Начало

# draft
geo_fact_tracks = Треки

# draft
geo_fact_waypoints = Путевые точки

# draft
geo_fit_byte_order = в сообщении неизвестный порядок байтов

# draft
geo_fit_checksum_mismatch = контрольная сумма файла не соответствует его содержимому

# draft
geo_fit_ends_in_record = файл обрывается внутри записи

# draft
geo_fit_no_checksum = файл обрывается до контрольной суммы

# draft
geo_fit_not_fit = это не файл FIT

# draft
geo_fit_record_past_end = запись выходит за конец данных

# draft
geo_fit_trailing = после данных идёт что-то, что не является файлом FIT

# draft
geo_fit_undefined_message = тип сообщения не был определён

# draft
geo_fit_unfinished = запись не была завершена

# draft
geo_flight_distance = { $distance } · { $nautical } мор. миль

# draft
geo_fms_fewer_waypoints = { $expected ->
        [one] в плане заявлена { $expected } путевая точка, а содержится { $read }
        [few] в плане заявлены { $expected } путевые точки, а содержится { $read }
        [many] в плане заявлено { $expected } путевых точек, а содержится { $read }
       *[other] в плане заявлено { $expected } путевой точки, а содержится { $read }
    }

# draft
geo_fms_not_plan = это не план полёта X-Plane

# draft
geo_fms_version = план полёта X-Plane версии { $version }, чтение которой не поддерживается

# draft
geo_format_garmin_plan = План полёта Garmin

# draft
geo_format_litchi_mission = Миссия Litchi

# draft
geo_format_little_navmap_plan = План Little Navmap

# draft
geo_format_mavlink_mission = Миссия MAVLink

# draft
geo_format_qgc_plan = План QGroundControl

# draft
geo_format_sim_plan = План Flight Simulator

# draft
geo_format_xplane_plan = План X-Plane

# draft
geo_fpl_not_plan = это не план полёта Garmin

# draft
geo_geojson_invalid = Недопустимый GeoJSON: { $error }

# draft
geo_geojson_too_large = Этот файл GeoJSON больше, чем допускает предпросмотр ({ $size })

# draft
geo_geotag = Привязать изображения к карте по треку

# draft
geo_geotag_description = Разместить выделенные изображения вдоль единственного выделенного трека (GPX, FIT, любой читаемый трек): каждое изображение, снятое во время его записи, получает координаты этого момента; изменения предлагаются для просмотра. Работает в фоновом потоке: результат приходит предложением или уведомлением

# draft
geo_geotag_menu = Привязать к карте по треку

# draft
geo_gone = { $name } больше не существует

# draft
geo_holds_no_track = В { $name } нет трека

# draft
geo_invalid_points = { $count ->
        [one] Пропущена { $count } точка: недопустимые координаты
        [few] Пропущены { $count } точки: недопустимые координаты
        [many] Пропущено { $count } точек: недопустимые координаты
       *[other] Пропущено { $count } точки: недопустимые координаты
    }

# draft
geo_kilometres = { $km } км

# draft
geo_kmz_members = { $count ->
        [one] В этом KMZ больше { $count } файла
        [few] В этом KMZ больше { $count } файлов
        [many] В этом KMZ больше { $count } файлов
       *[other] В этом KMZ больше { $count } файлов
    }

# draft
geo_kmz_no_kml = В этом KMZ нет документа KML

# draft
geo_kmz_unreadable = Не удалось прочитать документ в этом KMZ

# draft
geo_left_others = { $count ->
        [one] { $count } другой файл пропущен
        [few] { $count } других файла пропущено
        [many] { $count } других файлов пропущено
       *[other] { $count } другого файла пропущено
    }

# draft
geo_left_out = { $what }

# draft
geo_left_outside = { $count ->
        [one] { $count } изображение вне времени записи трека
        [few] { $count } изображения вне времени записи трека
        [many] { $count } изображений вне времени записи трека
       *[other] { $count } изображения вне времени записи трека
    }

# draft
geo_left_placed = { $count ->
        [one] { $count } изображение с уже указанным местоположением оставлено как есть
        [few] { $count } изображения с уже указанным местоположением оставлены как есть
        [many] { $count } изображений с уже указанным местоположением оставлено как есть
       *[other] { $count } изображения с уже указанным местоположением оставлено как есть
    }

# draft
geo_left_raw = { $count ->
        [one] { $count } изображение RAW пропущено: запись сопутствующих файлов пока не поддерживается
        [few] { $count } изображения RAW пропущены: запись сопутствующих файлов пока не поддерживается
        [many] { $count } изображений RAW пропущено: запись сопутствующих файлов пока не поддерживается
       *[other] { $count } изображения RAW пропущено: запись сопутствующих файлов пока не поддерживается
    }

# draft
geo_left_undated = { $count ->
        [one] { $count } изображение без времени съёмки
        [few] { $count } изображения без времени съёмки
        [many] { $count } изображений без времени съёмки
       *[other] { $count } изображения без времени съёмки
    }

# draft
geo_left_unreadable = { $count ->
        [one] { $count } изображение, которое не удалось прочитать
        [few] { $count } изображения, которые не удалось прочитать
        [many] { $count } изображений, которые не удалось прочитать
       *[other] { $count } изображения, которые не удалось прочитать
    }

# draft
geo_left_unwritable = { $count ->
        [one] { $count } изображение, в которое ExifTool не умеет записывать
        [few] { $count } изображения, в которые ExifTool не умеет записывать
        [many] { $count } изображений, в которые ExifTool не умеет записывать
       *[other] { $count } изображения, в которые ExifTool не умеет записывать
    }

# draft
geo_litchi_columns = Это не миссия Litchi: у CSV другие столбцы

# draft
geo_litchi_empty = Это не миссия Litchi: файл пуст

# draft
geo_litchi_point_of_interest = Точка интереса

# draft
geo_lnmpln_not_plan = это не план Little Navmap

# draft
geo_locate = Где находится место

# draft
geo_locate_description = Вернуть места с таким названием, известные Skwir без сети, начиная с самых крупных, с их координатами: для скриптов и агентов

# draft
geo_location_already_back = данные о местоположении { $name } уже были на месте

# draft
geo_mavlink_empty = Это не миссия MAVLink: файл пуст

# draft
geo_mavlink_no_header = Это не миссия MAVLink: первая строка — не «QGC WPL 110»

# draft
geo_metres = { $metres } м

# draft
geo_mission_exclusion_zone = Запретная зона

# draft
geo_mission_geofence = Геозона

# draft
geo_mission_home = Домашняя точка

# draft
geo_mission_survey = Площадная съёмка

# draft
geo_no_pane = нет панели { $pane }

# draft
geo_no_picture_selected = Изображения не выделены

# draft
geo_no_picture_selected_because = Изображения не выделены: { $why }

# draft
geo_no_position = В этом файле нет координат

# draft
geo_not_a_map = Это не файл карты

# draft
geo_nothing_along = Нет изображений, которые можно разместить вдоль трека { $track }

# draft
geo_nothing_along_because = Нет изображений, которые можно разместить вдоль трека { $track }: { $why }

# draft
geo_place_along = { $count ->
        [1] разместить { $name } вдоль трека { $track }
        [one] разместить { $count } изображение вдоль трека { $track }
        [few] разместить { $count } изображения вдоль трека { $track }
        [many] разместить { $count } изображений вдоль трека { $track }
       *[other] разместить { $count } изображения вдоль трека { $track }
    }

# draft
geo_place_at = указать для { $name } координаты { $lat }; { $lon }

# draft
geo_place_label = Место

# draft
geo_place_near = { $distance } на { $direction } от { $place }

# draft
geo_placed_at = указаны координаты для { $name }: { $lat }; { $lon }

# draft
geo_plan_too_large = Этот план больше, чем допускает предпросмотр ({ $size })

# draft
geo_pln_not_plan = это не план Flight Simulator

# draft
geo_plugin_description = Показать на карте треки и маршруты GPS (GPX, KML, KMZ, GeoJSON, TCX, FIT, IGC, NMEA), планы полётов (Garmin, Flight Simulator, X-Plane, Little Navmap) и миссии дронов (QGroundControl, MAVLink, Litchi, DJI) с их расстоянием, временем и набором высоты, а также изображения и видео папки в виде «Карта». Ничего из того, на что ссылается файл, не загружается

# draft
geo_plugin_title = Карты

# draft
geo_points = Где находятся файлы на карте

# draft
geo_points_description = Изображения и треки из показанного на панели, размещённые на карте после первых `since`

# draft
geo_position = { $lat }; { $lon }

# draft
geo_qgc_invalid = Недопустимый план QGroundControl: { $error }

# draft
geo_qgc_structure_scan = Облёт сооружения

# draft
geo_rally_point = R{ $number }

# draft
geo_read_first = Прочитаны только первые { $size }

# draft
geo_release = Забыть, где файлы находятся на карте

# draft
geo_release_description = Перестать искать, где находятся файлы панели: её вид «Карта» закрыт

# draft
geo_remove_location = Удалить координаты GPS из изображений

# draft
geo_remove_location_description = Удалить данные о местоположении из выделенных изображений (план); изображения без них остаются как есть

# draft
geo_remove_location_menu = Удалить координаты GPS

# draft
geo_remove_location_of = удалить данные о местоположении из { $name }

# draft
geo_remove_locations = { $count ->
        [1] удалить данные о местоположении из { $name }
        [one] удалить данные о местоположении из { $count } изображения
        [few] удалить данные о местоположении из { $count } изображений
        [many] удалить данные о местоположении из { $count } изображений
       *[other] удалить данные о местоположении из { $count } изображений
    }

# draft
geo_removed_location_of = удалены данные о местоположении из { $name }

# draft
geo_requirement = Запись и удаление местоположения изображений

# draft
geo_restore_location_of = восстановить данные о местоположении в { $name }

# draft
geo_restored_location_of = восстановлены данные о местоположении в { $name }

# draft
geo_scan = Найти, где файлы находятся на карте

# draft
geo_scan_description = Найти среди показанного на панели изображения и треки, в которых указано местоположение, для вида «Карта»

# draft
geo_search_area = Искать в этой области

# draft
geo_search_area_description = Показать изображения и видео из папки и вложенных папок, снятые в пределах области

# draft
geo_search_subfolders = Искать места во вложенных папках

# draft
geo_search_subfolders_description = Показать изображения и треки из папки и всех вложенных папок

# draft
geo_select_one_track = Выделите один трек, а не несколько (выделено: { $count })

# draft
geo_select_pictures = Выделите изображения, из которых нужно удалить местоположение

# draft
geo_select_track = Выделите трек и изображения, которые нужно разместить вдоль него

# draft
geo_speed = { $speed } км/ч

# draft
geo_stop_named = { $ident } ({ $name })

# draft
geo_summary_flight = План полёта

# draft
geo_summary_flight_route = План полёта · { $from } → { $to }

# draft
geo_summary_mission = Миссия дрона

# draft
geo_summary_mission_waypoints = Миссия дрона · { $count ->
        [one] { $count } путевая точка
        [few] { $count } путевые точки
        [many] { $count } путевых точек
       *[other] { $count } путевой точки
    }

# draft
geo_text_line_not_text = строка { $line } — не текст

# draft
geo_text_line_too_long = строка { $line } длиннее { $size }

# draft
geo_thinned = На карте показана одна точка из { $stride }

# draft
geo_title = { $format } · { $contents }

# draft
geo_track_no_times = В { $name } нет времени: разместить изображения можно только по записанному треку

# draft
geo_unreadable = Не удалось прочитать { $name }: { $error }

# draft
geo_view = Карта

# draft
geo_wpml_first_waypoint = Первая путевая точка

# draft
geo_wpml_takeoff = Точка взлёта

# draft
geo_wpml_unreadable = Не удалось прочитать эту миссию

# draft
geo_xml_end_closes_nothing = закрывающий тег ничего не закрывает

# draft
geo_xml_error_at = { $error } (байт { $byte })

# draft
geo_xml_text_too_long = элемент содержит больше { $size } текста

# draft
geo_xml_too_deep = глубина вложенности элементов больше { $depth }
