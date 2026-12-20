# Russian catalog of skwir-plugin-print, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
print_alone = Отдельный PDF с именем каждого файла, в этой папке

# draft
print_already_saved = { $what ->
        [file] уже было сохранено: { $name } как { $pdf } в { $folder }
        [files] уже было сохранено: { $name } и ещё { $more } как { $pdf } в { $folder }
        [sheet] { $count ->
            [one] уже было сохранено: контактный лист из { $count } файла как { $pdf } в { $folder }
            [few] уже было сохранено: контактный лист из { $count } файлов как { $pdf } в { $folder }
            [many] уже было сохранено: контактный лист из { $count } файлов как { $pdf } в { $folder }
           *[other] уже было сохранено: контактный лист из { $count } файлов как { $pdf } в { $folder }
        }
       *[listing] уже было сохранено: список файлов { $name } как { $pdf } в { $folder }
    }

# draft
print_already_there = { $name } уже существует

# draft
print_as_shown = Как показано

# draft
print_as_shown_detail = Каждая страница на отдельном листе

# draft
print_beside = { $count ->
        [1] Рядом с файлом
       *[other] Рядом с файлами
    }

# draft
print_beside_each = Рядом с каждым файлом; один PDF для всех — рядом с первым

# draft
print_booklet = Брошюра

# draft
print_booklet_detail = Страницы на обеих сторонах, листы сгибаются

# draft
print_booklet_needs_pdfium = Чтобы составить брошюру, нужна библиотека PDFium, а её нет

# draft
print_booklet_one_side = Брошюра печатается с двух сторон: если принтер печатает только с одной, напечатайте нечётные стороны, переверните листы и напечатайте чётные

# draft
print_bound_right = Переплёт справа

# draft
print_bound_right_help = Для книги, которую читают справа налево

# draft
print_cancelled = Печать отменена

# draft
print_cancelled_save = Отменено: в PDF ничего не сохранено

# draft
print_chosen_before = Выбранные ранее

# draft
print_closing = Skwir завершает работу

# draft
print_column_deleted = Удалён

# draft
print_column_folder = Папка

# draft
print_column_modified = Изменён

# draft
print_column_name = Имя

# draft
print_column_size = Размер

# draft
print_column_type = Тип

# draft
print_contact_sheet = Контактный лист

# draft
print_contact_sheet_detail = Изображения, по нескольку на странице

# draft
print_contact_sheet_title = Контактный лист

# draft
print_copies_only = { $name } принимает только копии: создать там PDF нельзя

# draft
print_count_needs_reader = Чтобы сосчитать страницы PDF, нужна программа чтения документов, а её нет

# draft
print_dialog_accept = Печать…

# draft
print_eight_sheets = По 8 листов в тетради

# draft
print_every_sheet = Все листы в одной тетради

# draft
print_filtered = { $named }, фильтр: { $filter }

# draft
print_fold_three_times = Сложите каждый лист пополам три раза так, чтобы страница 1 была снаружи и не вверх ногами, разрежьте закрытые сгибы и сложите листы один за другим

# draft
print_fold_twice = Сложите каждый лист пополам два раза так, чтобы страница 1 была снаружи и не вверх ногами, разрежьте верхний сгиб и сложите листы один за другим

# draft
print_folded_as = Складывание

# draft
print_folded_once = Один сгиб

# draft
print_folded_three_times = Три сгиба, с разрезом

# draft
print_folded_twice = Два сгиба, верхний разрезается

# draft
print_folder_listed = Папка, для которой составлен список

# draft
print_folder_of = Папка, к которой относится список

# draft
print_font_sample = Съешь же ещё этих мягких французских булок да выпей чаю 0123456789

# draft
print_four_sheets = По 4 листа в тетради

# draft
print_handed = Передано системе печати рабочей среды для вывода { $to ->
        [file] в файл { $target }
        [printer] на принтер { $printer }
       *[system] на принтер
    }: { $what ->
        [file] { $name }
        [files] { $count ->
            [one] { $count } файл
            [few] { $count } файла
            [many] { $count } файлов
           *[other] { $count } файла
        }
        [sheet] контактный лист
       *[listing] список файлов { $name }
    }{ $pages ->
        [0] {""}
        [one] {" "}({ $pages } страница)
        [few] {" "}({ $pages } страницы)
        [many] {" "}({ $pages } страниц)
       *[other] {" "}({ $pages } страницы)
    }. Подтверждения, что задание принято, не получено

# draft
print_in_folder = В { $folder }

# draft
print_in_folder_listed = В папке, для которой составлен список

# draft
print_in_no_folder = Файл не находится ни в какой папке

# draft
print_job_files = { $first } и ещё { $more }

# draft
print_joined_needs_pdfium = Чтобы напечатать несколько файлов как один, нужна библиотека PDFium, а её нет

# draft
print_keeping = Не удалось сохранить копию { $name } для печати

# draft
print_keeping_document = Не удалось сохранить PDF документа для печати

# draft
print_kind_folder = Папка

# draft
print_kind_place = Место

# draft
print_layout = Макет

# draft
print_left_out = Пропущено: { $name } ({ $error })

# draft
print_name_of_one = Имя задаётся одному PDF, а здесь для каждого файла создаётся свой (`together` объединяет их в один)

# draft
print_no_folder_of_its_own = У этого места нет своей папки

# draft
print_no_home = Сохранить как: нет домашней папки, которую обозначает «~»

# draft
print_no_listing_folder = Нет папки, в которую можно сохранить список: выберите её

# draft
print_no_longer_shown = Панель больше не показывает { $name }, поэтому список файлов неизвестен

# draft
print_no_page_asked = Ни одной из запрошенных страниц в документе нет

# draft
print_no_page_dialog = Ни одной из страниц, выбранных в диалоге печати, в документе нет

# draft
print_no_page_shown = Ни одна страница документа сейчас не показана

# draft
print_no_paper = { $paper } — неизвестный формат бумаги: укажите a4, letter, a5, a3 или legal

# draft
print_no_picture = Среди них нет изображений

# draft
print_no_such_folder = Сохранить как: папки { $path } нет

# draft
print_no_such_pane = Такой панели нет

# draft
print_no_whole_path = Сохранить как: { $typed } — неполный путь: введите его от корня или от ~

# draft
print_none_printable = Ни один из этих файлов нельзя напечатать

# draft
print_not_a_folder = { $name } — не папка

# draft
print_not_own_file = Созданный PDF — ссылка или канал, а не обычный файл

# draft
print_not_pictures = { $count ->
        [1] Пропущено: { $name } — не изображение
        [one] Пропущен { $count } файл: это не изображение
        [few] Пропущено { $count } файла: это не изображения
        [many] Пропущено { $count } файлов: это не изображения
       *[other] Пропущено { $count } файла: это не изображения
    }

# draft
print_not_placed = Не удалось поместить { $name } в { $folder }

# draft
print_not_printed = { $what ->
        [file] Не напечатано: { $name }
        [files] { $count ->
            [one] Не напечатан { $count } файл
            [few] Не напечатано { $count } файла
            [many] Не напечатано { $count } файлов
           *[other] Не напечатано { $count } файла
        }
        [sheet] Контактный лист не напечатан
       *[listing] Не напечатано: список файлов { $name }
    }

# draft
print_not_smaller = Не удалось уменьшить PDF

# draft
print_not_there = Не найдено: { $name }

# draft
print_nothing_printable = В { $name } нет ничего, что можно напечатать

# draft
print_nothing_saved = В PDF ничего не сохраняется, пока вы не сделаете выбор.

# draft
print_nothing_selected = В документе ничего не выделено

# draft
print_nothing_there = Здесь нечего печатать

# draft
print_nothing_to_print = Нечего печатать

# draft
print_notice_of = { $name }: { $notice }

# draft
print_notice_of_file = { $name }: { $notice }

# draft
print_one_booklet = Одна брошюра

# draft
print_other_pane = Другая панель

# draft
print_page_alt = Страница { $page }

# draft
print_page_count = { $count ->
        [one] { $count } страница
        [few] { $count } страницы
        [many] { $count } страниц
       *[other] { $count } страницы
    }

# draft
print_pages = Страницы

# draft
print_pages_all = Все

# draft
print_pages_current = Страница { $page }

# draft
print_pages_need_pdfium = Чтобы напечатать страницы, нужна библиотека PDFium, а её нет

# draft
print_pages_ranges = Страницы…

# draft
print_pages_refused = Печатать страницы: { $why }

# draft
print_pages_selection = Выделенное

# draft
print_pages_to_print = Печатать страницы

# draft
print_paper = Бумага

# draft
print_past = { $count ->
        [one] В документе { $count } страница; запрошенные сверх этого пропущены
        [few] В документе { $count } страницы; запрошенные сверх этого пропущены
        [many] В документе { $count } страниц; запрошенные сверх этого пропущены
       *[other] В документе { $count } страницы; запрошенные сверх этого пропущены
    }

# draft
print_pdf_each = Отдельный PDF для каждого

# draft
print_pdf_one = Один PDF для всех

# draft
print_pdfs = Файлы PDF

# draft
print_per_side = { $count ->
        [one] { $count } страница на стороне: в брошюре их может быть 2, 4 или 8
        [few] { $count } страницы на стороне: в брошюре их может быть 2, 4 или 8
        [many] { $count } страниц на стороне: в брошюре их может быть 2, 4 или 8
       *[other] { $count } страницы на стороне: в брошюре их может быть 2, 4 или 8
    }

# draft
print_per_side_choice = По { $count } на стороне

# draft
print_per_side_field = Страниц на стороне

# draft
print_place_files = { $count ->
        [one] { $count } файл
        [few] { $count } файла
        [many] { $count } файлов
       *[other] { $count } файла
    }

# draft
print_places = Места

# draft
print_plugin_description = Напечатать то, что показывает предпросмотр: как есть, брошюрой или контактным листом, — или сохранить это как PDF

# draft
print_plugin_off = Чтобы сохранять как PDF, нужен включённый плагин «Печать»

# draft
print_plugin_title = Печать

# draft
print_print = Печать…

# draft
print_print_description = Напечатать файлы так, как их показывает предпросмотр, одним заданием в их порядке (`layout`: как показано, брошюра, сложенная тетрадями по `signature` страниц, с `trim`, контактный лист из изображений, список файлов панели), только выбранные страницы `pages`; без `asked` окно сначала спрашивает в диалоге Skwir, затем в системном диалоге выбираются принтер, бумага и стороны

# draft
print_print_listing = Напечатать список файлов…

# draft
print_ranges_placeholder = Начиная с 1: 1-3, 7, 10- (до конца)

# draft
print_save = Сохранить

# draft
print_save_as = Сохранить как

# draft
print_save_as_help = Папка от ~ или от корня, затем имя: Tab дополняет имя папки

# draft
print_save_as_refused = Сохранить как: { $why }

# draft
print_save_each = { $count ->
        [one] { $form ->
            [booklet] сохранить { $count } файл отдельными брошюрами
           *[pdf] сохранить { $count } файл в отдельные PDF
        }
        [few] { $form ->
            [booklet] сохранить { $count } файла отдельными брошюрами
           *[pdf] сохранить { $count } файла в отдельные PDF
        }
        [many] { $form ->
            [booklet] сохранить { $count } файлов отдельными брошюрами
           *[pdf] сохранить { $count } файлов в отдельные PDF
        }
       *[other] { $form ->
            [booklet] сохранить { $count } файла отдельными брошюрами
           *[pdf] сохранить { $count } файла в отдельные PDF
        }
    }

# draft
print_save_listing = сохранить список файлов { $name } как PDF

# draft
print_save_one = { $form ->
        [booklet] сохранить { $name } как брошюру
       *[pdf] сохранить { $name } как PDF
    }

# draft
print_save_pdf = Сохранить как PDF

# draft
print_save_pdf_description = Создать PDF каждого файла таким, каким его показывает предпросмотр, рядом с файлом или в `dest` (один для всех с `together`), на бумаге, принятой в регионе системы, с макетом и страницами, которые принимает команда «Печать…» (план)

# draft
print_save_sheet = { $count ->
        [one] сохранить контактный лист из { $count } файла как PDF
        [few] сохранить контактный лист из { $count } файлов как PDF
        [many] сохранить контактный лист из { $count } файлов как PDF
       *[other] сохранить контактный лист из { $count } файлов как PDF
    }

# draft
print_save_step = { $what ->
        [file] сохранить { $name } как { $pdf } в { $folder }
        [files] сохранить { $name } и ещё { $more } как { $pdf } в { $folder }
        [sheet] { $count ->
            [one] сохранить контактный лист из { $count } файла как { $pdf } в { $folder }
            [few] сохранить контактный лист из { $count } файлов как { $pdf } в { $folder }
            [many] сохранить контактный лист из { $count } файлов как { $pdf } в { $folder }
           *[other] сохранить контактный лист из { $count } файлов как { $pdf } в { $folder }
        }
       *[listing] сохранить список файлов { $name } как { $pdf } в { $folder }
    }

# draft
print_save_together = { $count ->
        [one] { $form ->
            [booklet] сохранить { $count } файл одной брошюрой
           *[pdf] сохранить { $count } файл в один PDF
        }
        [few] { $form ->
            [booklet] сохранить { $count } файла одной брошюрой
           *[pdf] сохранить { $count } файла в один PDF
        }
        [many] { $form ->
            [booklet] сохранить { $count } файлов одной брошюрой
           *[pdf] сохранить { $count } файлов в один PDF
        }
       *[other] { $form ->
            [booklet] сохранить { $count } файла одной брошюрой
           *[pdf] сохранить { $count } файла в один PDF
        }
    }

# draft
print_save_verb = Сохранить как PDF

# draft
print_saved_step = { $what ->
        [file] сохранено: { $name } как { $pdf } в { $folder }
        [files] сохранено: { $name } и ещё { $more } как { $pdf } в { $folder }
        [sheet] { $count ->
            [one] сохранено: контактный лист из { $count } файла как { $pdf } в { $folder }
            [few] сохранено: контактный лист из { $count } файлов как { $pdf } в { $folder }
            [many] сохранено: контактный лист из { $count } файлов как { $pdf } в { $folder }
           *[other] сохранено: контактный лист из { $count } файлов как { $pdf } в { $folder }
        }
       *[listing] сохранено: список файлов { $name } как { $pdf } в { $folder }
    }

# draft
print_sent = Отправлено { $to ->
        [file] в файл { $target }
        [printer] на принтер { $printer }
       *[system] на принтер
    }: { $what ->
        [file] { $name }
        [files] { $count ->
            [one] { $count } файл
            [few] { $count } файла
            [many] { $count } файлов
           *[other] { $count } файла
        }
        [sheet] контактный лист
       *[listing] список файлов { $name }
    }{ $pages ->
        [0] {""}
        [one] {" "}({ $pages } страница)
        [few] {" "}({ $pages } страницы)
        [many] {" "}({ $pages } страниц)
       *[other] {" "}({ $pages } страницы)
    }

# draft
print_sets_of_16 = Тетради по 16 страниц

# draft
print_sets_of_32 = Тетради по 32 страницы

# draft
print_sheets_in_fold = { $count ->
        [one] { $count } лист в одной тетради
        [few] { $count } листа в одной тетради
        [many] { $count } листов в одной тетради
       *[other] { $count } листа в одной тетради
    }

# draft
print_shows_nothing = Панель ничего не показывает

# draft
print_smaller = Уменьшить размер файла

# draft
print_smaller_folder = Не удалось создать папку для уменьшения PDF

# draft
print_smaller_help = Изображения в нём — не более 150 dpi, как у варианта «Для экрана» команды «Уменьшить размер»

# draft
print_then = { $said }. { $then }

# draft
print_title = { $what ->
        [file] Печать: { $name }
        [files] { $count ->
            [one] Печать: { $count } файл
            [few] Печать: { $count } файла
            [many] Печать: { $count } файлов
           *[other] Печать: { $count } файла
        }
        [sheet] Печать контактного листа
       *[listing] Печать списка файлов { $name }
    }

# draft
print_to = Куда

# draft
print_to_pdf = PDF

# draft
print_to_printer = Принтер

# draft
print_trim = Обрезать белые поля

# draft
print_trim_help = Страницы подгоняются по напечатанному, все в одном масштабе

# draft
print_went_missing = { $name }: файл исчез, пока создавался

# draft
print_work_folder = Не удалось создать папку для подготовки документа

# draft
print_wrong_size = изображение неверного размера
