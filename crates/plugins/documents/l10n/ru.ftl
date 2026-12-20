# Russian catalog of skwir-plugin-documents, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
documents_detail_application = Приложение

# draft
documents_detail_author = Автор

# draft
documents_detail_keywords = Ключевые слова

# draft
documents_detail_pages = Страницы

# draft
documents_detail_subject = Тема

# draft
documents_detail_title = Название

# draft
documents_detail_words = Слова

# draft
documents_docx_no_body = В этом документе Word нет основного текста

# draft
documents_docx_no_text = Это не документ Word: в нём нет части с текстом

# draft
documents_engine = Движок для документов

# draft
documents_engine_auto = Автоматически

# draft
documents_engine_description = «Автоматически» выбирает PDFium, а если его нет — Poppler; MuPDF используется, только если выбрать его явно.

# draft
documents_first_blocks = { $count ->
        [1] Показан только первый блок
        [one] Показаны только первые { $count } блок
        [few] Показаны только первые { $count } блока
        [many] Показаны только первые { $count } блоков
       *[other] Показаны только первые { $count } блока
    }

# draft
documents_first_blocks_of_part = { $count ->
        [1] Показан только первый блок этой части
        [one] Показаны только первые { $count } блок этой части
        [few] Показаны только первые { $count } блока этой части
        [many] Показаны только первые { $count } блоков этой части
       *[other] Показаны только первые { $count } блока этой части
    }

# draft
documents_members = { $count ->
        [one] В документе более { $count } части
        [few] В документе более { $count } частей
        [many] В документе более { $count } частей
       *[other] В документе более { $count } части
    }

# draft
documents_missing_manifest = В документе нет манифеста

# draft
documents_missing_notes = В документе нет части со сносками

# draft
documents_missing_numbering = В документе нет описания нумерации списков

# draft
documents_missing_picture = Встроенное изображение отсутствует

# draft
documents_missing_properties = В документе нет его свойств

# draft
documents_missing_relationships = В документе нет описания связей между его частями

# draft
documents_missing_styles = В документе нет стилей

# draft
documents_missing_text = В документе нет текста

# draft
documents_missing_thumbnail = Миниатюра отсутствует

# draft
documents_no_reader = Ни одна из установленных программ не может прочитать этот документ как текст

# draft
documents_not_its_picture = такого изображения в этом документе нет

# draft
documents_odt_no_content = Это не текст OpenDocument: в нём нет содержимого

# draft
documents_odt_not_text = Этот файл OpenDocument — не текстовый документ

# draft
documents_odt_password = Этот документ защищён паролем

# draft
documents_part_of = Часть { $part } из { $parts }

# draft
documents_parts_keys = [ и ] — переход между частями

# draft
documents_pdfium_library = Библиотека PDFium

# draft
documents_pdfium_library_description = Путь к разделяемой библиотеке PDFium.

# draft
documents_pdfium_library_description_more = Оставьте пустым, чтобы искать её в обычных местах.

# draft
documents_plugin_description = Читать PDF и офисные документы: непрерывная прокрутка, поиск, выделение текста, ссылки и оглавление; документы Word и OpenDocument — также как текст по ширине области

# draft
documents_plugin_title = Документы

# draft
documents_read_by_pandoc = Прочитано с помощью Pandoc · макет, колонтитулы и комментарии не показаны

# draft
documents_reading_mode = Режим чтения · макет, колонтитулы и комментарии не показаны

# draft
documents_requirement_libreoffice = Показ офисных документов постранично

# draft
documents_requirement_mupdf = Чтение PDF с помощью MuPDF

# draft
documents_requirement_pandoc = Чтение текстовых документов с помощью Pandoc и файлов RTF как текста

# draft
documents_requirement_pdfium = Чтение PDF с помощью PDFium

# draft
documents_requirement_poppler = Чтение PDF с помощью Poppler

# draft
documents_requirement_sandbox = Изоляция LibreOffice, который без неё не запускается, и Pandoc

# draft
documents_start_only = Показано только начало

# draft
documents_text_documents = Текстовые документы

# draft
documents_text_documents_description = Как показывать документы Word, OpenDocument и RTF.

# draft
documents_text_documents_description_more = «Чтение» сразу показывает текст, заголовки, списки, таблицы, сноски и изображения по ширине области: файлы Word и OpenDocument читает Skwir, RTF — Pandoc. «Страницы» показывает их так, как их печатает LibreOffice; на каждый документ уходит несколько секунд. «Pandoc» читает их все с помощью Pandoc. Если нужная для выбранного способа программа не установлена, используется другой.

# draft
documents_text_documents_pages = Страницы

# draft
documents_text_documents_reading = Чтение

# draft
documents_too_large_manifest = Манифест документа больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_notes = Часть документа со сносками больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_numbering = Описание нумерации документа больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_picture = Встроенное изображение больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_properties = Свойства документа больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_relationships = Описание связей документа больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_styles = Стили документа больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_text = Текст документа больше, чем допускает предпросмотр ({ $size })

# draft
documents_too_large_thumbnail = Миниатюра больше, чем допускает предпросмотр ({ $size })
