# Russian catalog of skwir-plugin-models, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
models_bgcode_title = Двоичный G-code

# draft
models_blend_ends_early = Файл Blender обрывается

# draft
models_blend_newer = Сохранено в более новой версии Blender, чем поддерживается

# draft
models_blend_picture_damaged = Изображение в файле Blender повреждено

# draft
models_blend_title = Файл Blender

# draft
models_blend_unknown_header = Неизвестный заголовок Blender

# draft
models_detail_blocks = Блоки

# draft
models_detail_entities = Объекты чертежа

# draft
models_detail_faces = Грани

# draft
models_detail_filament = Филамент

# draft
models_detail_filament_length = Длина филамента

# draft
models_detail_format = Формат

# draft
models_detail_frames = Кадры

# draft
models_detail_layer_height = Высота слоя

# draft
models_detail_layers = Слои

# draft
models_detail_made_with = Создано в

# draft
models_detail_material = Материал

# draft
models_detail_objects = Объекты

# draft
models_detail_pages = Страницы

# draft
models_detail_plates = Печатные столы

# draft
models_detail_print_time = Время печати

# draft
models_detail_printer = Принтер

# draft
models_detail_saved_by = Сохранено в

# draft
models_detail_scenes = Сцены

# draft
models_detail_scenes_named = { $count ->
        [1] Сцена
       *[other] Сцены
    }

# draft
models_detail_size = Размеры

# draft
models_detail_sliced_with = Слайсер

# draft
models_detail_title = Название

# draft
models_detail_triangles = Треугольники

# draft
models_detail_unit = Единица

# draft
models_detail_volume = Объём

# draft
models_detail_watertight = Замкнутая сетка

# draft
models_document_title = Документ { $program }

# draft
models_drawing_exceeds = Чертёж больше, чем допускает предпросмотр ({ $size })

# draft
models_drawing_title = Чертёж { $format }

# draft
models_duration_hours = { $h } ч { $m } мин { $s } с

# draft
models_duration_minutes = { $m } мин { $s } с

# draft
models_duration_seconds = { $s } с

# draft
models_dxf_drawn_in_part = Показано не всё: в чертеже больше элементов, чем нарисовано

# draft
models_faces_missing = { $missing ->
        [one] Не удалось показать { $missing } грань из { $count }
        [few] Не удалось показать { $missing } грани из { $count }
        [many] Не удалось показать { $missing } граней из { $count }
       *[other] Не удалось показать { $missing } грани из { $count }
    }

# draft
models_filament_metres = { $metres } м

# draft
models_frames = { $first }–{ $last }

# draft
models_grams = { $grams } г

# draft
models_install_worker = Чтобы показывать модели без сохранённого изображения, установите { $program }

# draft
models_layer_height_mm = { $mm } мм

# draft
models_member_missing = Часть { $member } отсутствует

# draft
models_member_too_large = Часть { $member } больше, чем допускает предпросмотр ({ $size })

# draft
models_model_title = Модель { $format }

# draft
models_no_picture = В этом файле нет сохранённого изображения

# draft
models_not_bgcode = Это не двоичный файл G-code

# draft
models_not_blend = Это не файл Blender

# draft
models_not_dwg = Это не чертёж DWG

# draft
models_not_obj = Это не модель Wavefront OBJ

# draft
models_not_rhino = Это не модель Rhino

# draft
models_not_sketchup = Это не модель SketchUp

# draft
models_object_file = Объектный файл

# draft
models_objects_unmeshed = { $count ->
        [one] { $count } объект не показан: сетка не сохранена
        [few] { $count } объекта не показаны: сетка не сохранена
        [many] { $count } объектов не показаны: сетка не сохранена
       *[other] { $count } объекта не показаны: сетка не сохранена
    }

# draft
models_package_members = { $count ->
        [one] В пакете более { $count } части
        [few] В пакете более { $count } частей
        [many] В пакете более { $count } частей
       *[other] В пакете более { $count } части
    }

# draft
models_plugin_description = Показывать файлы Blender, пакеты 3MF, документы FreeCAD, модели SketchUp и Rhino, чертежи DWG и задания печати G-code по сохранённому в них изображению, а также рисовать чертежи DXF, траектории G-code, сетки моделей Rhino и модели STL, OBJ, PLY, OFF, glTF, STEP и IGES; время печати, филамент, размеры, объём и версия — в Свойствах

# draft
models_plugin_title = 3D-модели и 3D-печать

# draft
models_rhino_damaged = Модель Rhino повреждена

# draft
models_rhino_format = 3dm, версия { $version }

# draft
models_rhino_properties_too_large = Свойства модели занимают больше { $size }

# draft
models_shown_as_picture = Показано изображение: в модели { $millions } млн треугольников. Кнопка «3D» всё равно позволит её вращать

# draft
models_size = { $unit ->
        [mm] { $x } × { $y } × { $z } мм
        [cm] { $x } × { $y } × { $z } см
        [m] { $x } × { $y } × { $z } м
        [in] { $x } × { $y } × { $z } дюймов
        [ft] { $x } × { $y } × { $z } футов
       *[other] { $x } × { $y } × { $z } { $unit }
    }

# draft
models_size_2d = { $unit ->
        [in] { $width } × { $height } дюймов
        [ft] { $width } × { $height } футов
        [mi] { $width } × { $height } миль
        [mm] { $width } × { $height } мм
        [cm] { $width } × { $height } см
        [m] { $width } × { $height } м
        [km] { $width } × { $height } км
        [mil] { $width } × { $height } мил
        [yd] { $width } × { $height } ярдов
        [dm] { $width } × { $height } дм
       *[other] { $width } × { $height } { $unit }
    }

# draft
models_size_2d_unitless = { $width } × { $height }

# draft
models_size_unitless = { $x } × { $y } × { $z }

# draft
models_too_large = Слишком большой файл для показа (более { $size })

# draft
models_toolpath_no_size = Изображение получилось бы пустым

# draft
models_volume_cm3 = { $volume } см³

# draft
models_volume_ft3 = { $volume } фут³

# draft
models_volume_in3 = { $volume } дюйм³

# draft
models_volume_m3 = { $volume } м³

# draft
models_volume_mm3 = { $volume } мм³

# draft
models_watertight_no = Нет

# draft
models_watertight_yes = Да

# draft
models_worker_purpose = Показ и измерение 3D-моделей без сохранённого изображения
