# Russian catalog of skwir-plugin-convert, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
convert_already = { $name } уже в формате { $format }

# draft
convert_already_there = { $name } уже существует

# draft
convert_cancelled = Преобразование отменено

# draft
convert_clash_cancelled = Отменено: ничего не преобразовано

# draft
convert_closing = Skwir закрывается

# draft
convert_dialog_accept = Преобразовать

# draft
convert_dialog_intro = { $count ->
        [1] Рядом создаётся копия; сам файл не меняется. JPEG не хранит прозрачность (она заливается белым), а от анимации — только первый кадр.
       *[other] Рядом с каждым файлом создаётся копия; сами файлы не меняются. JPEG не хранит прозрачность (она заливается белым), а от анимации — только первый кадр.
    }

# draft
convert_dialog_title = { $count ->
        [1] Преобразовать { $name } в JPEG
        [one] Преобразовать { $count } файл в JPEG
        [few] Преобразовать { $count } файла в JPEG
        [many] Преобразовать { $count } файлов в JPEG
       *[other] Преобразовать { $count } файла в JPEG
    }

# draft
convert_in_place_only = { $name } принимает только копии, записываемые сразу на место: преобразованную копию там создать нельзя

# draft
convert_install_program = Чтобы преобразовать { $name }, установите { $program }

# draft
convert_loss_note = { $name }: { $said }

# draft
convert_made = создан { $copy } — { $file } в формате { $format }

# draft
convert_made_already = { $copy } уже был { $file } в формате { $format }

# draft
convert_make = создать { $copy } — { $file } в формате { $format }

# draft
convert_make_verb = Преобразовать

# draft
convert_no_folder = Файл не находится ни в какой папке

# draft
convert_not_a_folder = { $name } — не папка

# draft
convert_not_converted = Skwir не преобразует { $name }

# draft
convert_not_placed = Не удалось поместить { $name } в { $folder }

# draft
convert_not_to = { $name } нельзя преобразовать в { $format }

# draft
convert_nothing = Нечего преобразовывать

# draft
convert_nothing_made = Ничего не преобразуется, пока вы не выберете.

# draft
convert_plan = { $count ->
        [1] преобразовать { $name } в { $format }
        [one] преобразовать { $count } файл в { $format }
        [few] преобразовать { $count } файла в { $format }
        [many] преобразовать { $count } файлов в { $format }
       *[other] преобразовать { $count } файла в { $format }
    }

# draft
convert_plugin_description = Создавать рядом с файлом его копию в другом формате: изображения, документы, книги, звук и видео

# draft
convert_plugin_off = Для преобразования нужно включить плагин «Преобразовать в»

# draft
convert_plugin_title = Преобразовать в

# draft
convert_quality = Качество

# draft
convert_quality_best = Наилучшее

# draft
convert_quality_best_detail = Почти не отличить от оригинала; самый большой файл

# draft
convert_quality_high = Высокое

# draft
convert_quality_high_detail = Как пишет фотокамера

# draft
convert_quality_medium = Среднее

# draft
convert_quality_medium_detail = Меньше, для интернета и сообщений

# draft
convert_quality_range = `quality` JPEG — от 1 до 100

# draft
convert_requirement = Преобразование файлов

# draft
convert_section = Преобразованные копии

# draft
convert_setting_location = Не сохранять место съёмки фото и видео

# draft
convert_setting_location_description = Копия в другом формате сохраняет дату и камеру, но не место съёмки.

# draft
convert_to = Преобразовать в формат

# draft
convert_to_ask = Преобразовать в…

# draft
convert_to_ask_description = Создать копию каждого файла в другом формате рядом с ним, как `convert.to`, сначала спросив качество JPEG

# draft
convert_to_description = Создать копию каждого файла в формате `to` (png, jpeg, webp, tiff, bmp, pdf, avif, heic, jxl, docx, odt, xlsx, ods, pptx, odp, html, markdown, epub, azw3, mp3, opus, flac, wav, m4a, mp4, webm) рядом с ним или в `dest`, с расширением формата, тем, что установлено: изображение — через Skwir (и то, что читает ImageMagick) — в формат изображения или PDF, AVIF, HEIC и JPEG XL — там, где их пишет ImageMagick или система; офисный документ через LibreOffice — в PDF или форматы его семейства; разметку и текстовый документ через Pandoc — в DOCX, ODT, HTML, Markdown или EPUB; книгу через calibre — в EPUB, AZW3, PDF или DOCX; звук и фильмы через ffmpeg: фильм — в MP4 или WebM, и то и другое — в звуковой формат; страницы PDF или DjVu через Poppler или DjVuLibre — в папку изображений, по одному на страницу. `quality` — качество изображения с потерями (JPEG, AVIF, HEIC, JPEG XL), от 1 до 100; `location` со значением false убирает место съёмки изображения, фильма или записи звука (иначе решает настройка). О том, что формат не может сохранить, сообщается (план)

# draft
convert_went_missing = { $name } исчез во время создания

# draft
convert_work_folder = Папка для создания копии
