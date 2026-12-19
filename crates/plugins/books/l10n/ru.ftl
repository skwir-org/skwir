books_chapter = Глава { $number }

books_chapter_cut = Глава вырезана: в ней помещается больше, чем читается в режиме чтения

books_detail_author = Автор

books_detail_chapters = Главы

books_detail_genre = Жанр

books_detail_isbn = ISBN

books_detail_language = Язык

books_detail_published = Опубликовано

books_detail_publisher = Издатель

books_detail_series = Ряд

books_detail_subject = Предмет

books_detail_title = Заголовок

books_detail_year = Год

books_engine = Забронировать двигатель

books_engine_auto = Автоматический

books_engine_builtin = Встроенный

books_engine_description = Автоматически читает книги с помощью встроенного движка, который перекомпоновывает текст в теме и рисует страницы с фиксированным макетом по мере их расположения в книге.

books_engine_description_more = MuPDF раскладывает книги по страницам со своими собственными стилями: каждую книгу в форматах EPUB, FB2 и MOBI он читает хорошо; встроенный движок читает остальные.

books_epub_members = {
    $count ->
   *[other] Этот EPUB содержит более участников { $count }.
    }

books_epub_missing = Отсутствует ресурс EPUB { $href }

books_epub_no_package = Имена контейнеров EPUB отсутствуют в пакете

books_epub_no_pages = В EPUB нет страниц

books_epub_protected_chapter = Этот EPUB защищен: глава зашифрована

books_epub_protected_container = Этот EPUB защищен: его контейнер зашифрован

books_epub_protected_contents = Этот EPUB защищен: его содержание зашифровано

books_epub_protected_encryption = Этот EPUB защищен: даже список зашифрованных частей зашифрован

books_epub_protected_package = Этот EPUB защищен: его пакет зашифрован

books_epub_protected_page = Этот EPUB защищен: страница зашифрована

books_epub_protected_picture = Этот EPUB защищен: встроенное изображение зашифровано

books_epub_protected_resource = Этот EPUB защищен: ресурс, используемый в главе, зашифрован

books_epub_protected_stylesheet = Этот EPUB защищен: таблица стилей зашифрована

books_epub_too_large_chapter = Глава превышает лимит предварительного просмотра { $size }

books_epub_too_large_container = Контейнер EPUB превышает ограничение предварительного просмотра { $size }

books_epub_too_large_contents = Оглавление EPUB превышает ограничение предварительного просмотра { $size }

books_epub_too_large_encryption = Список зашифрованных частей EPUB превышает лимит предварительного просмотра { $size }

books_epub_too_large_package = Пакет EPUB превышает лимит предварительного просмотра { $size }

books_epub_too_large_page = Страница превышает лимит предварительного просмотра { $size }

books_epub_too_large_picture = Встроенное изображение превышает лимит предварительного просмотра { $size }

books_epub_too_large_resource = Ресурс EPUB превышает лимит предварительного просмотра { $size }

books_epub_too_large_stylesheet = Таблица стилей превышает ограничение предварительного просмотра { $size }

books_epub_too_many_pages = В EPUB слишком много страниц

books_fb2_damaged_picture = Изображение { $id } этого FB2 повреждено

books_fb2_document_missing = Документ FB2 отсутствует

books_fb2_document_too_large = Документ FB2 превышает лимит предварительного просмотра { $size }

books_fb2_missing_chapter = Отсутствует глава FB2 { $href }

books_fb2_missing_picture = Отсутствует изображение FB2 { $id }

books_fb2_no_body = У этого FB2 нет тела

books_fb2_not_fb2 = Это не документ FB2

books_fb2_notes = Примечания

books_fb2_too_large = Этот FB2 слишком велик для чтения

books_fb2_too_many_chapters = {
    $count ->
   *[other] В этой книге FB2 больше глав, чем { $count }.
    }

books_fb2_zip_empty = В этом заархивированном FB2 нет FB2

books_fb2_zip_members = {
    $count ->
   *[other] Этот заархивированный FB2 вмещает более участников { $count }.
    }

books_kf8_no_fragments = В этой книге KF8 нет фрагментного указателя

books_kf8_no_skeletons = В этой книге KF8 нет скелетного указателя

books_kf8_text_damaged = Текст KF8 этой книги поврежден

books_mobi_dictionary_too_large = Словарь этой книги слишком велик, чтобы его можно было читать

books_mobi_huffman_damaged = Таблицы Хаффмана в этой книге повреждены

books_mobi_index_damaged = Указатель этой книги поврежден

books_mobi_kfx = Это книга KFX, собственный формат Amazon, которую не читают

books_mobi_missing_chapter = Отсутствует глава { $href }

books_mobi_missing_picture = Отсутствует изображение { $key }

books_mobi_no_huffman = В этой книге не упоминаются таблицы Хаффмана

books_mobi_not_mobi = Это не книга о Mobipocket

books_mobi_protected = Эта книга защищена: ее текст зашифрован (DRM)

books_mobi_text_damaged = Текст этой книги поврежден

books_mupdf_missing = Для чтения книг с помощью MuPDF требуется { $program }; установите его или выберите встроенный книжный движок

books_mupdf_missing_nix = Для чтения книг с помощью MuPDF требуется { $flag } в пакете Skwir Nix; включите его или выберите встроенный книжный движок

books_needs_math = Формулы, которые книга пишет в наборе MathML

books_needs_mupdf = Книги, разложенные по страницам MuPDF

books_no_chapters = В { $format } нет читаемых глав

books_page_not_drawn = Страница не может быть нарисована

books_palm_compression = Текст этой книги сжат так, что его невозможно прочитать ({ $code })

books_palm_cut_short = Эта книга сокращена

books_palm_first_record_short = Первая запись этой книги прервана

books_palm_no_record = В этой книге нет записи { $index }

books_palm_no_records = В этой книге нет записей

books_palm_out_of_order = Записи в этой книге вышли из строя

books_palm_record_too_large = Запись этой книги слишком велика для чтения

books_plugin_description = Читайте книги в форматах EPUB, FB2 и MOBI с их содержанием

books_plugin_title = Книги

books_read_as = Читать как { $encoding }

books_reading_mode = Режим чтения · шрифты, цвета и макет страницы книги не применяются

books_search_found = Найдите совпадение в этой главе

books_search_none = Нет подходящей главы

books_search_too_long = Искомый текст слишком длинный

books_series_number = { $series }, { $number }

books_title = { $format } · глава { $chapter } / { $count }
