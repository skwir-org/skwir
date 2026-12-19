geo_already_at = { $name } уже был на { $lat }, { $lon }

geo_already_no_location = У { $name } уже не было местоположения

geo_altitude_flight = { $feet } ft · { $metres } m

geo_altitude_flight_ground = { $feet } ft · { $metres } м над землей

geo_altitude_flight_takeoff = { $feet } ft · { $metres } m выше взлета

geo_altitude_ground = { $metres } м над землей

geo_altitude_takeoff = { $metres } m выше взлета

geo_changed_since = { $name } изменился с момента составления плана

geo_clocks_corrected = {
    $sign ->
    [plus] часы камер исправлены +{ $seconds } s
   *[minus] часы камер исправлены с помощью −{ $seconds } s
    }

geo_compass_e = Э

geo_compass_n = Н

geo_compass_ne = СВ

geo_compass_nw = СЗ

geo_compass_s = С

geo_compass_se = ЮВ

geo_compass_sw = ЮВ

geo_compass_w = Вт

geo_contents_areas = {
    $count ->
    [one] { $count } область
    [few] { $count } зоны
    [many] { $count } областей
   *[other] { $count } области
    }

geo_contents_routes = {
    $count ->
    [one] Маршрут { $count }
    [few] { $count } маршрута
    [many] { $count } маршрутов
   *[other] { $count } маршруты
    }

geo_contents_tracks = {
    $count ->
    [one] { $count } трек
    [few] { $count } трека
    [many] { $count } треков
   *[other] { $count } треки
    }

geo_contents_waypoints = {
    $count ->
    [one] { $count } путевая точка
    [few] { $count } путевые точки
    [many] { $count } путевых точек
   *[other] { $count } путевые точки
    }

geo_damaged = Файл поврежден ({ $why }); показано то, что было раньше

geo_dropped_places = {
    $count ->
    [one] { $count } еще место не показано на карте
    [few] Еще { $count } места не показаны на карте
    [many] Еще { $count } мест не показаны на карте
   *[other] { $count } еще места не показаны на карте
    }

geo_exiftool_cannot_write = ExifTool не может записать местоположение в { $name }

geo_exiftool_could_not_write = ExifTool не смог записать { $name }: { $why }

geo_exiftool_missing = Установите ExifTool для записи местоположений изображений

geo_exiftool_unreadable = ExifTool не смог его прочитать

geo_fact_areas = Области

geo_fact_climb = Взбираться

geo_fact_created_by = Создано

geo_fact_cruise = Круиз

geo_fact_departure = Отправление

geo_fact_descent = Спуск

geo_fact_description = Описание

geo_fact_destination = Место назначения

geo_fact_distance = Расстояние

geo_fact_duration = Продолжительность

geo_fact_ended = Закончено

geo_fact_flight_height = Высота полета

geo_fact_highest_point = Самая высокая точка

geo_fact_highest_waypoint = Самая высокая путевая точка

geo_fact_legs = Ноги

geo_fact_lowest_point = Самая низкая точка

geo_fact_moving_speed = Скорость движения

geo_fact_moving_time = Время переезда

geo_fact_name = Имя

geo_fact_points = Очки

geo_fact_route_distance = Расстояние маршрута

geo_fact_routes = Маршруты

geo_fact_start = Начинать

geo_fact_started = Началось

geo_fact_tracks = Треки

geo_fact_waypoints = Путевые точки

geo_fit_byte_order = сообщение имеет неизвестный порядок байтов

geo_fit_checksum_mismatch = контрольная сумма файла не соответствует его содержимому

geo_fit_ends_in_record = файл заканчивается внутри записи

geo_fit_no_checksum = файл заканчивается до его контрольной суммы

geo_fit_not_fit = это не FIT-файл

geo_fit_record_past_end = запись проходит за конец данных

geo_fit_trailing = за данными следует что-то кроме файла FIT

geo_fit_undefined_message = тип сообщения никогда не был определен

geo_fit_unfinished = запись не была закончена

geo_flight_distance = { $distance } · { $nautical } NM

geo_fms_fewer_waypoints = {
    $expected ->
    [one] в плане указана путевая точка { $expected } и { $read }.
    [few] в плане указаны { $expected } путевые точки и содержится { $read }
    [many] в плане указано { $expected } путевых точек и содержится { $read }
   *[other] в плане перечислены путевые точки { $expected } и сохранены { $read }.
    }

geo_fms_not_plan = не план полета X-Plane

geo_fms_version = план полета X-Plane версии { $version }, который не читается

geo_format_garmin_plan = План полета Гармин

geo_format_litchi_mission = Миссия Личи

geo_format_little_navmap_plan = Маленький план навигационной карты

geo_format_mavlink_mission = Миссия МАВЛинк

geo_format_qgc_plan = План QGroundControl

geo_format_sim_plan = План симулятора полета

geo_format_xplane_plan = План X-Plane

geo_fpl_not_plan = не план полета Garmin

geo_geojson_invalid = Недействительный GeoJSON: { $error }

geo_geojson_too_large = Этот файл GeoJSON превышает ограничение предварительного просмотра { $size }

geo_geotag = Геотегирование изображений с трека

geo_geotag_description = Разместите выбранные изображения на одной выбранной дорожке (GPX, FIT, любая прочитанная дорожка): каждое изображение, сделанное во время записи, получает свою позицию в этот момент; предложено к рассмотрению. Работает на работнике: результат приходит в виде предложения или уведомления

geo_geotag_menu = Геотег из трека

geo_gone = { $name } больше не существует

geo_holds_no_track = { $name } не держит трека

geo_invalid_points = {
    $count ->
    [one] { $count } точка опущена: это не позиция
    [few] Пропущено { $count } очка: не позиция
    [many] Не учтено { $count } пунктов: не позиция
   *[other] { $count } не учитывает точки: это не позиция.
    }

geo_kilometres = { $km } km

geo_kmz_members = {
    $count ->
   *[other] В этом KMZ находится более членов { $count }.
    }

geo_kmz_no_kml = В этом KMZ нет документа KML

geo_kmz_unreadable = Этот документ КМЗ невозможно прочитать

geo_left_others = {
    $count ->
    [one] { $count } другой файл пропущен
    [few] еще { $count } файла пропущены
    [many] еще { $count } файлов пропущено
   *[other] { $count } остальные файлы исключены
    }

geo_left_out = { $what }

geo_left_outside = {
    $count ->
    [one] { $count } картинка вне времени трека
    [few] { $count } фотографии вне времени трека
    [many] { $count } фотографий вне времени трека
   *[other] Фотографии { $count } вне времени трека
    }

geo_left_placed = {
    $count ->
    [one] Изображение { $count } уже размещено, оставлено как есть
    [few] { $count } картинки уже размещены, оставляем как есть
    [many] { $count } фотографий уже размещено, оставьте как есть
   *[other] { $count } картинки уже размещены, оставлены как есть
    }

geo_left_raw = {
    $count ->
    [one] Изображение { $count } RAW опущено: их коляски еще не написаны
    [few] { $count } изображения в формате RAW исключены: их коляски еще не написаны
    [many] { $count } RAW-изображений не учтены: их коляски еще не написаны
   *[other] { $count } RAW-изображения исключены: их коляски еще не написаны
    }

geo_left_undated = {
    $count ->
    [one] { $count } фото без времени съемки
    [few] { $count } фотографии без времени съемки
    [many] { $count } фотографий без времени съемки
   *[other] { $count } фотографии без времени съемки
    }

geo_left_unreadable = {
    $count ->
    [one] { $count } картинка, которую невозможно прочитать
    [few] { $count } картинки, которые невозможно прочитать
    [many] { $count } картинок, которые невозможно было прочитать
   *[other] { $count } картинки, которые невозможно прочитать
    }

geo_left_unwritable = {
    $count ->
    [one] Изображение { $count } ExifTool не может записать
    [few] { $count } изображения ExifTool не может записать
    [many] { $count } фотографий ExifTool не может записать
   *[other] Изображения { $count } ExifTool не может записать
    }

geo_litchi_columns = Не миссия Личи: столбцы CSV не являются миссией

geo_litchi_empty = Не миссия Личи: файл пуст

geo_litchi_point_of_interest = Достопримечательность

geo_lnmpln_not_plan = не маленький план Navmap

geo_locate = Где находится место

geo_locate_description = Верните места с таким названием, которые Skwir знает в офлайне, сначала самые большие, с их позициями: для скриптов и агентов

geo_location_already_back = местоположение { $name } уже вернулось

geo_mavlink_empty = Не миссия MAVLink: файл пуст

geo_mavlink_no_header = Не миссия MAVLink: ее первая строчка не «QGC WPL 110»

geo_metres = { $metres } m

geo_mission_exclusion_zone = Зона отчуждения

geo_mission_geofence = Геозона

geo_mission_home = Дом

geo_mission_survey = Опрос

geo_no_pane = без панели { $pane }

geo_no_picture_selected = Изображение не выбрано

geo_no_picture_selected_because = Изображение не выбрано: { $why }

geo_no_position = Ничто в этом файле не имеет позиции

geo_not_a_map = Не файл карты

geo_nothing_along = Нет изображения для размещения вдоль { $track }

geo_nothing_along_because = Нет изображения для размещения вдоль { $track }: { $why }

geo_place_along = {
    $count ->
    [1] поместите { $name } вдоль { $track }
   *[other] разместить картинки { $count } вдоль { $track }
    }

geo_place_at = поместите { $name } в { $lat }, { $lon }

geo_place_label = Место

geo_place_near = { $distance } { $direction } из { $place }

geo_placed_at = разместил { $name } на { $lat }, { $lon }

geo_plan_too_large = Этот план превышает лимит предварительного просмотра { $size }

geo_pln_not_plan = это не план авиасимулятора

geo_plugin_description = Покажите GPS-треки и маршруты (GPX, KML, KMZ, GeoJSON, TCX, FIT, IGC, NMEA), планы полетов (Garmin, Flight Simulator, X-Plane, Little Navmap) и миссии дронов (QGroundControl, MAVLink, Litchi, DJI) на карте с их расстоянием, временем и набором высоты, а также изображения и видео из папки в представлении карты. Ничего, на что ссылается файл, не извлекается

geo_plugin_title = Карты

geo_points = Где находятся файлы

geo_points_description = Картинки и треки того, что указано в панели, которые были размещены на карте, после первого `since`

geo_position = { $lat }, { $lon }

geo_qgc_invalid = Недействительный план QGroundControl: { $error }

geo_qgc_structure_scan = Сканирование структуры

geo_rally_point = R{ $number }

geo_read_first = Были прочитаны только первые { $size }

geo_release = Забудьте, где находятся файлы

geo_release_description = Перестаньте искать файлы панели: представление карты закрыто

geo_remove_location = Удалить GPS-местоположения фотографий

geo_remove_location_description = Вынести локацию из выбранных картинок (плана); те, у кого его нет, остаются такими, какие они есть

geo_remove_location_menu = Удалить местоположение GPS

geo_remove_location_of = удалить местоположение { $name }

geo_remove_locations = {
    $count ->
    [1] удалить местоположение { $name }
   *[other] удалить расположение картинок { $count }
    }

geo_removed_location_of = удалено местоположение { $name }

geo_requirement = Запись и удаление локаций картинок

geo_restore_location_of = восстановить местоположение { $name }

geo_restored_location_of = восстановил местоположение { $name }

geo_scan = Найдите, где находятся файлы

geo_scan_description = найти изображения и треки того, что указано на панели, с указанием их местоположения в представлении «Карта»

geo_search_area = Искать в этой области

geo_search_area_description = Показать изображения и видео папки и ее подпапок, созданные внутри определенной области

geo_search_subfolders = Поиск мест в подпапках

geo_search_subfolders_description = Показать изображения и треки папки и всех ее подпапок

geo_select_one_track = Выберите один трек: {
    $count ->
   *[other] { $count } выбраны
    }

geo_select_pictures = Выберите фотографии, местоположение которых нужно удалить

geo_select_track = Выберите трек и фотографии, которые нужно разместить вдоль него

geo_speed = { $speed } км/ч

geo_stop_named = { $ident } ({ $name })

geo_summary_flight = План полета

geo_summary_flight_route = План полета · { $from } → { $to }

geo_summary_mission = Миссия дрона

geo_summary_mission_waypoints = Миссия дрона · {
    $count ->
    [one] { $count } путевая точка
    [few] { $count } путевые точки
    [many] { $count } путевых точек
   *[other] { $count } путевые точки
    }

geo_text_line_not_text = строка { $line } не является текстом

geo_text_line_too_long = строка { $line } длиннее, чем { $size }

geo_thinned = На карте показана одна точка в { $stride }

geo_title = { $format } · { $contents }

geo_track_no_times = У { $name } нет времен: только записанный трек может размещать картинки

geo_unreadable = { $name } не удалось прочитать: { $error }

geo_view = Карта

geo_wpml_first_waypoint = Первая путевая точка

geo_wpml_takeoff = Снимать

geo_wpml_unreadable = Эту миссию невозможно прочитать

geo_xml_end_closes_nothing = закрывающий тег ничего не закрывает

geo_xml_error_at = { $error } (байт { $byte })

geo_xml_text_too_long = элемент содержит более { $size } текста

geo_xml_too_deep = элементы вложены глубже, чем { $depth }
