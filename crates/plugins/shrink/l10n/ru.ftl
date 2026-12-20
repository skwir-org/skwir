# Russian catalog of skwir-plugin-shrink, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
shrink_already = { $copy }: уменьшенная копия { $file } уже была создана

# draft
shrink_already_there = Имя { $name } уже занято

# draft
shrink_as_small = Уменьшить { $name } ещё сильнее нельзя: копия не создана

# draft
shrink_at_most = Не больше

# draft
shrink_at_most_placeholder = Без ограничения или размер: 2 MB, 500 KB

# draft
shrink_at_most_refused = Не больше: { $why }

# draft
shrink_both = { $pixels ->
        [one] В PDF — до { $dpi } dpi; изображения — до { $pixels } пикселя
        [few] В PDF — до { $dpi } dpi; изображения — до { $pixels } пикселей
        [many] В PDF — до { $dpi } dpi; изображения — до { $pixels } пикселей
       *[other] В PDF — до { $dpi } dpi; изображения — до { $pixels } пикселя
    }

# draft
shrink_cancelled = Создание копии отменено

# draft
shrink_clash_cancelled = Отменено: ничего не уменьшено

# draft
shrink_closing = Skwir закрывается

# draft
shrink_dialog_accept = { $count ->
        [1] Создать копию
       *[other] Создать копии
    }

# draft
shrink_dialog_intro = { $count ->
        [1] Уменьшенная копия создаётся рядом; сам файл не меняется.
       *[other] Рядом с каждым файлом создаётся уменьшенная копия; сами файлы не меняются.
    }

# draft
shrink_dialog_title = { $count ->
        [1] Уменьшить размер { $name }
        [one] Уменьшить размер { $count } файла
        [few] Уменьшить размер { $count } файлов
        [many] Уменьшить размер { $count } файлов
       *[other] Уменьшить размер { $count } файла
    }

# draft
shrink_gray = В оттенках серого

# draft
shrink_gray_help = Без цвета, только оттенки серого

# draft
shrink_gray_help_pdfs = Изображения, в том числе внутри PDF, — в оттенках серого

# draft
shrink_in_place_only = { $name } принимает только копии, записываемые сразу на место: уменьшенную копию там создать нельзя

# draft
shrink_lossless = Без потерь

# draft
shrink_lossless_at_most = Качество `lossless` ничего не сжимает заново, поэтому не может уложить копию в заданный размер: указывайте `at_most` с качеством `print`, `screen` или `small`

# draft
shrink_lossless_jpeg = «Без потерь» оставляет JPEG как есть: выберите «Для печати», «Для экрана» или «Минимальный размер» либо удалите место съёмки и данные камеры

# draft
shrink_made = создано: { $copy }, уменьшенная копия { $file }

# draft
shrink_make = создать { $copy }, уменьшенную копию { $file }

# draft
shrink_make_verb = Создать уменьшенную копию

# draft
shrink_no_folder = Файл не лежит ни в какой папке

# draft
shrink_no_size = { $typed } — не размер

# draft
shrink_no_unit = { $unit } — не единица размера: пишите KB или MB

# draft
shrink_none_made_note = Уменьшенная копия { $name } не создана: { $said }

# draft
shrink_none_made_strip = Уменьшенная копия { $name } не создана, поэтому место съёмки и данные камеры тоже не удалены

# draft
shrink_not_a_folder = { $name } — не папка

# draft
shrink_not_a_picture = { $name } — не изображение JPEG или PNG и не PDF

# draft
shrink_not_placed = Не удалось поместить { $name } в { $folder }

# draft
shrink_not_under = Не удалось уменьшить { $name } до заданного размера: самая маленькая копия занимает { $size }

# draft
shrink_note = { $name }: { $said }

# draft
shrink_nothing = Уменьшать нечего

# draft
shrink_nothing_made = Пока вы не выберете, ничего не уменьшается.

# draft
shrink_nothing_re_encoded = Ничего не сжимается заново

# draft
shrink_pdf_dpi = Изображения до { $dpi } dpi

# draft
shrink_picture_pixels = { $pixels ->
        [one] Не более { $pixels } пикселя по длинной стороне
        [few] Не более { $pixels } пикселей по длинной стороне
        [many] Не более { $pixels } пикселей по длинной стороне
       *[other] Не более { $pixels } пикселя по длинной стороне
    }

# draft
shrink_plan = { $count ->
        [1] создать уменьшенную копию { $name }
        [one] создать уменьшенные копии { $count } файла
        [few] создать уменьшенные копии { $count } файлов
        [many] создать уменьшенные копии { $count } файлов
       *[other] создать уменьшенные копии { $count } файла
    }

# draft
shrink_plugin_description = Создавать рядом с изображениями и PDF их уменьшенные копии: «Уменьшить размер…» в подменю «Сжать» и в меню предпросмотра

# draft
shrink_plugin_off = Для уменьшенных копий нужно включить плагин

# draft
shrink_plugin_title = Уменьшенные копии

# draft
shrink_print = Для печати

# draft
shrink_quality = Качество

# draft
shrink_reduce = Создать уменьшенные копии

# draft
shrink_reduce_ask_description = Спросить, насколько уменьшить, и создать рядом с каждым изображением и PDF уменьшенную копию, как это делает `shrink.reduce`

# draft
shrink_reduce_description = Создать уменьшенную копию каждого изображения (JPEG, PNG) и PDF рядом с ним или в `dest` под именем `name (reduced).ext`: `quality` — lossless, print (изображения до 3840 пикселей по длинной стороне, изображения в PDF — 300 dpi), screen (1920, 150 dpi) или small (1280, 96 dpi); `gray` — в оттенках серого; `strip` — без места съёмки и данных камеры; `at_most` — размер, в который должна уложиться каждая копия, для этого пробуются меньшие ступени. Копия, которая не была бы меньше, не создаётся (план)

# draft
shrink_reduce_size = Уменьшить размер…

# draft
shrink_requirement = Создание уменьшенных копий

# draft
shrink_same_pixels = Те же пиксели, без потерь

# draft
shrink_screen = Для экрана

# draft
shrink_small = Минимальный размер

# draft
shrink_strip = Удалить место съёмки и данные камеры

# draft
shrink_strip_help = Дата съёмки сохраняется

# draft
shrink_went_missing = { $name }: файл исчез, пока создавалась копия

# draft
shrink_work_folder = Папка для создания копии
