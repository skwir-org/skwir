# Russian catalog of skwir-plugin-books, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
books_chapter = Глава { $number }

# draft
books_chapter_cut = Глава показана не полностью: она длиннее, чем помещается в режиме чтения

# draft
books_detail_author = Автор

# draft
books_detail_chapters = Главы

# draft
books_detail_genre = Жанр

# draft
books_detail_isbn = ISBN

# draft
books_detail_language = Язык

# draft
books_detail_published = Дата издания

# draft
books_detail_publisher = Издательство

# draft
books_detail_series = Серия

# draft
books_detail_subject = Тема

# draft
books_detail_title = Название

# draft
books_detail_year = Год

# draft
books_engine = Движок для книг

# draft
books_engine_auto = Автоматически

# draft
books_engine_builtin = Встроенный

# draft
books_engine_description = «Автоматически» открывает книги встроенным движком: он верстает текст заново в оформлении темы, а страницы с фиксированным макетом показывает так, как задано в книге.

# draft
books_engine_description_more = MuPDF разбивает книги на страницы с их собственными стилями: так открываются все книги EPUB, FB2 и MOBI, которые он хорошо читает; остальные открывает встроенный движок.

# draft
books_epub_members = { $count ->
        [one] В этой книге EPUB более { $count } файла
        [few] В этой книге EPUB более { $count } файлов
        [many] В этой книге EPUB более { $count } файлов
       *[other] В этой книге EPUB более { $count } файла
    }

# draft
books_epub_missing = В книге EPUB нет ресурса { $href }

# draft
books_epub_no_package = В контейнере EPUB не указан пакет

# draft
books_epub_no_pages = В книге EPUB нет страниц

# draft
books_epub_protected_chapter = Эта книга EPUB защищена: глава зашифрована

# draft
books_epub_protected_container = Эта книга EPUB защищена: её контейнер зашифрован

# draft
books_epub_protected_contents = Эта книга EPUB защищена: её оглавление зашифровано

# draft
books_epub_protected_encryption = Эта книга EPUB защищена: зашифрован даже список зашифрованных частей

# draft
books_epub_protected_package = Эта книга EPUB защищена: её пакет зашифрован

# draft
books_epub_protected_page = Эта книга EPUB защищена: страница зашифрована

# draft
books_epub_protected_picture = Эта книга EPUB защищена: встроенное изображение зашифровано

# draft
books_epub_protected_resource = Эта книга EPUB защищена: ресурс, нужный главе, зашифрован

# draft
books_epub_protected_stylesheet = Эта книга EPUB защищена: таблица стилей зашифрована

# draft
books_epub_too_large_chapter = Глава больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_container = Контейнер EPUB больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_contents = Оглавление EPUB больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_encryption = Список зашифрованных частей EPUB больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_package = Пакет EPUB больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_page = Страница больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_picture = Встроенное изображение больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_resource = Ресурс EPUB больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_large_stylesheet = Таблица стилей больше, чем допускает предпросмотр ({ $size })

# draft
books_epub_too_many_pages = В книге EPUB слишком много страниц

# draft
books_fb2_damaged_picture = Изображение { $id } в этой книге FB2 повреждено

# draft
books_fb2_document_missing = Документ FB2 отсутствует

# draft
books_fb2_document_too_large = Документ FB2 больше, чем допускает предпросмотр ({ $size })

# draft
books_fb2_missing_chapter = В книге FB2 нет главы { $href }

# draft
books_fb2_missing_picture = В книге FB2 нет изображения { $id }

# draft
books_fb2_no_body = В этой книге FB2 нет текста

# draft
books_fb2_not_fb2 = Это не документ FB2

# draft
books_fb2_notes = Примечания

# draft
books_fb2_too_large = Эта книга FB2 слишком велика для чтения

# draft
books_fb2_too_many_chapters = { $count ->
        [one] В этой книге FB2 более { $count } главы
        [few] В этой книге FB2 более { $count } глав
        [many] В этой книге FB2 более { $count } глав
       *[other] В этой книге FB2 более { $count } главы
    }

# draft
books_fb2_zip_empty = В этом архиве ZIP нет книги FB2

# draft
books_fb2_zip_members = { $count ->
        [one] В этом архиве с книгой FB2 более { $count } файла
        [few] В этом архиве с книгой FB2 более { $count } файлов
        [many] В этом архиве с книгой FB2 более { $count } файлов
       *[other] В этом архиве с книгой FB2 более { $count } файла
    }

# draft
books_kf8_no_fragments = В этой книге KF8 нет индекса фрагментов

# draft
books_kf8_no_skeletons = В этой книге KF8 нет индекса структуры

# draft
books_kf8_text_damaged = Текст KF8 этой книги повреждён

# draft
books_mobi_dictionary_too_large = Словарь сжатия этой книги слишком велик для чтения

# draft
books_mobi_huffman_damaged = Таблицы Хаффмана этой книги повреждены

# draft
books_mobi_index_damaged = Индекс этой книги повреждён

# draft
books_mobi_kfx = Это книга KFX — в собственном формате Amazon, который не поддерживается

# draft
books_mobi_missing_chapter = Нет главы { $href }

# draft
books_mobi_missing_picture = Нет изображения { $key }

# draft
books_mobi_no_huffman = В этой книге не указаны таблицы Хаффмана

# draft
books_mobi_not_mobi = Это не книга Mobipocket

# draft
books_mobi_protected = Эта книга защищена: её текст зашифрован (DRM)

# draft
books_mobi_text_damaged = Текст этой книги повреждён

# draft
books_mupdf_missing = Для чтения книг с помощью MuPDF нужно установить { $program }; иначе выберите встроенный движок для книг

# draft
books_mupdf_missing_nix = Для чтения книг с помощью MuPDF нужно включить { $flag } в пакете Skwir для Nix; иначе выберите встроенный движок для книг

# draft
books_needs_math = Вёрстка формул MathML в книгах

# draft
books_needs_mupdf = Разбивка книг на страницы с помощью MuPDF

# draft
books_no_chapters = В книге { $format } нет глав, которые можно прочитать

# draft
books_page_not_drawn = Не удалось показать страницу

# draft
books_palm_compression = Текст этой книги сжат неподдерживаемым способом ({ $code })

# draft
books_palm_cut_short = Файл этой книги обрывается

# draft
books_palm_first_record_short = Первая запись этой книги обрывается

# draft
books_palm_no_record = В этой книге нет записи { $index }

# draft
books_palm_no_records = В этой книге нет записей

# draft
books_palm_out_of_order = Записи этой книги идут не по порядку

# draft
books_palm_record_too_large = Запись этой книги слишком велика для чтения

# draft
books_plugin_description = Читать книги EPUB, FB2 и MOBI с их оглавлением

# draft
books_plugin_title = Книги

# draft
books_read_as = Прочитано в кодировке { $encoding }

# draft
books_reading_mode = Режим чтения · шрифты, цвета и макет страниц книги не применяются

# draft
books_search_found = В этой главе найдено совпадение

# draft
books_search_none = Ни в одной главе совпадений нет

# draft
books_search_too_long = Искомый текст слишком длинный

# draft
books_series_number = { $series }, { $number }

# draft
books_title = { $format } · глава { $chapter } / { $count }
