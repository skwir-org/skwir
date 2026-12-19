print_alone = Каждый PDF-файл назван в честь своего файла в этой папке

print_already_saved = {
    $what ->
    [file] { $name } уже был сохранен как { $pdf } в { $folder }.
    [files] Еще { $name } и { $more } уже были сохранены как { $pdf } в { $folder }.
    [sheet] {
                    $count ->
                    [one] контактный лист файла { $count } уже был сохранен как { $pdf } в { $folder }
                    [few] контактный лист из { $count } файлов уже был сохранен как { $pdf } в { $folder }
                    [many] контактный лист из { $count } файлов уже был сохранен как { $pdf } в { $folder }
                   *[other] контактный лист файлов { $count } уже был сохранен как { $pdf } в { $folder }
                    }
   *[listing] листинг { $name } уже был сохранен как { $pdf } в { $folder }
    }

print_already_there = { $name } уже есть

print_as_shown = Как показано

print_as_shown_detail = Каждая страница на листе

print_beside = {
    $count ->
    [1] Рядом с этим
   *[other] Рядом с ними
    }

print_beside_each = Рядом с каждым файлом; один PDF-файл из всех, кроме первого

print_booklet = Буклет

print_booklet_detail = Страницы с обеих сторон, сложенные

print_booklet_needs_pdfium = Для складывания буклета нужен PDFium, которого там нет

print_booklet_one_side = Буклет печатается с двух сторон: с одной стороны распечатываете нечетные стороны, листы переворачиваете, затем четные

print_bound_right = Связанный справа

print_bound_right_help = Для книги, читаемой справа налево

print_cancelled = Печать отменена

print_cancelled_save = Отменено: ничего не было сохранено в формате PDF

print_chosen_before = Выбрано ранее

print_closing = Skwir закрывается

print_column_deleted = Удалено

print_column_folder = Папка

print_column_modified = Модифицированный

print_column_name = Имя

print_column_size = Размер

print_column_type = Тип

print_contact_sheet = Контактный лист

print_contact_sheet_detail = Фотографии, несколько на странице

print_contact_sheet_title = Контактный лист

print_copies_only = { $name } принимает только копии: там не создается PDF-файл

print_count_needs_reader = Для подсчета страниц PDF-файла требуется программа чтения документов, которой нет

print_dialog_accept = Распечатать…

print_eight_sheets = 8 листов в сгибе

print_every_sheet = Каждый лист в один сгиб

print_filtered = { $named }, отфильтровано { $filter }

print_fold_three_times = Сложите каждый лист пополам три раза, страницу 1 наружу и вертикально, разрежьте закрытые сгибы и сложите листы один за другим

print_fold_twice = Сложите каждый лист пополам дважды, страницу 1 наружу и вертикально, разрежьте верхний сгиб и положите листы один за другим

print_folded_as = Сложенный как

print_folded_once = Сложен один раз

print_folded_three_times = Сложить втрое, разрезать

print_folded_twice = Сложенный вдвое, верхний срез

print_folder_listed = Папка указана

print_folder_of = Папка, в которой он находится

print_font_sample = Быстрая коричневая лиса прыгает через ленивую собаку 0123456789

print_four_sheets = 4 листа в сгибе

print_handed = Вручил {
    $pages ->
    [0] {""}
    [one] { $pages } страница {" "}
    [few] { $pages } страницы {" "}
    [many] { $pages } страниц {" "}
   *[other] { $pages } страницы {" "}
    }{
    $what ->
    [file] { $name }
    [files] {
                    $count ->
                    [one] Файл { $count }
                    [few] { $count } файла
                    [many] { $count } файлов
                   *[other] { $count } файлы
                    }
    [sheet] контактный лист
   *[listing] листинг { $name }
    } на настольную печать для {
    $to ->
    [file] { $target }
    [printer] { $printer }
   *[system] принтер
    }, который не подтвердил, что взял его

print_in_folder = В { $folder }

print_in_folder_listed = В указанной папке

print_in_no_folder = Файл находится не в папке

print_job_files = { $first } и { $more } подробнее

print_joined_needs_pdfium = Печать нескольких файлов, так как нужен PDFium, которого нет

print_keeping = Сохраните { $name }, чтобы распечатать его

print_keeping_document = Сохранение PDF-файла документа для его печати

print_kind_folder = Папка

print_kind_place = Место

print_layout = Макет

print_left_out = { $name } был исключен: { $error }

print_name_of_one = Имя — это PDF-файл: каждый из этих файлов составляет по одному (`together` создает один из них)

print_no_folder_of_its_own = У него нет своей папки

print_no_home = Сохранить как: для «~» нет домашней папки

print_no_listing_folder = Нет папки для сохранения объявления: выберите одну

print_no_longer_shown = { $name } больше не отображается, поэтому его список неизвестен

print_no_page_asked = Ни одной страницы нет среди задаваемых

print_no_page_dialog = Ни одна страница не входит в число тех, которые запрашивал диалог печати

print_no_page_shown = Ни одна страница не отображается

print_no_paper = { $paper } — это не бумага: A4, Letter, A5, A3 или Legal

print_no_picture = Ни одно из них не является картинкой

print_no_such_folder = Сохранить как: папки { $path } нет

print_no_such_pane = Нет такой панели

print_no_whole_path = Сохранить как: { $typed } — это не полный путь: введите его сверху или из ~

print_none_printable = Ни одно из них не может быть распечатано

print_not_a_folder = { $name } — это не папка

print_not_own_file = Созданный PDF-файл не является отдельным файлом

print_not_pictures = {
    $count ->
    [1] { $name } не является картинкой и был исключен
   *[other] Файлы { $count } не являются изображениями и были исключены.
    }

print_not_placed = { $name } не удалось поместить в { $folder }

print_not_printed = {
    $what ->
    [file] { $name } не был напечатан
    [files] {
                    $count ->
                    [one] Файл { $count } не был напечатан.
                    [few] { $count } файла не распечатались
                    [many] { $count } файлов не распечатались
                   *[other] Файлы { $count } не печатались
                    }
    [sheet] Контактный лист не был напечатан
   *[listing] Листинг { $name } не был напечатан.
    }

print_not_smaller = PDF-файл нельзя уменьшить

print_not_there = { $name } там нет

print_nothing_printable = { $name } не показывает ничего, что можно было бы распечатать

print_nothing_saved = Ничто не сохраняется в формате PDF, пока вы не выберете.

print_nothing_selected = Ничего из этого не выбрано

print_nothing_there = Нечего печатать

print_nothing_to_print = Нечего печатать

print_notice_of = { $name }: { $notice }

print_notice_of_file = { $name }: { $notice }

print_one_booklet = Один буклет

print_other_pane = Другая панель

print_page_alt = Страница { $page }

print_page_count = {
    $count ->
    [one] Страница { $count }
    [few] { $count } страницы
    [many] { $count } страниц
   *[other] Страницы { $count }
    }

print_pages = Страницы

print_pages_all = Все

print_pages_current = Страница { $page }

print_pages_need_pdfium = Для печати его страниц нужен PDFium, которого там нет

print_pages_ranges = Страницы…

print_pages_refused = Страницы для печати: { $why }

print_pages_selection = Выбор

print_pages_to_print = Страницы для печати

print_paper = Бумага

print_past = {
    $count ->
    [one] У него есть страница { $count }; те, кто прошел мимо, остались в стороне
    [few] В нем { $count } страницы; те, кто прошел мимо них, остались в стороне
    [many] В нем { $count } страниц; те, кто прошел мимо них, остались в стороне
   *[other] У него есть страницы { $count }; те, кто прошел мимо них, остались в стороне
    }

print_pdf_each = PDF-файл каждый

print_pdf_one = Один PDF-файл из всех

print_pdfs = PDF-файлы

print_per_side = {
    $count ->
    [one] { $count } страница на стороне: в буклете 2, 4 или 8
    [few] { $count } страницы на стороне: в буклете их 2, 4 или 8.
    [many] { $count } страниц на стороне: в буклете их 2, 4 или 8.
   *[other] { $count } страниц на стороне: в буклете их 2, 4 или 8.
    }

print_per_side_choice = { $count } сторона

print_per_side_field = Страницы на стороне

print_place_files = {
    $count ->
    [one] Файл { $count }
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файлы
    }

print_places = Места

print_plugin_description = Распечатайте то, что отображается при предварительном просмотре, как есть, в виде буклета или контрольного листа, или сохраните в формате PDF

print_plugin_off = Для сохранения в формате PDF необходимо включить плагин печати

print_plugin_title = Печать

print_print = Распечатать…

print_print_description = Печатайте файлы так, как их показывает предварительный просмотр, одно задание в их порядке (`layout`: как показано, буклет, сложенный с подписями страниц `signature` с `trim`, контрольный лист с изображениями, список панелей), выбранный `pages`; окно спрашивает сначала в диалоге Skwir без `asked`, потом диалог системы выбирает принтер, бумагу и стороны

print_print_listing = Распечатать список…

print_ranges_placeholder = С 1:1-3,7,10- (до конца)

print_save = Сохранять

print_save_as = Сохранить как

print_save_as_help = Папка из ~ или сверху, затем имя: Tab завершает папку

print_save_as_refused = Сохранить как: { $why }

print_save_each = {
    $count ->
    [one] {
                  $form ->
                  [booklet] сохранить файл { $count } в виде буклетов
                 *[pdf] сохранить файл { $count } в формате PDF
                  }
    [few] {
                  $form ->
                  [booklet] сохранять файлы { $count } в виде буклетов
                 *[pdf] сохранять файлы { $count } в формате PDF
                  }
    [many] {
                   $form ->
                   [booklet] сохранять файлы { $count } в виде буклетов
                  *[pdf] сохранять файлы { $count } в формате PDF
                   }
   *[other] {
                    $form ->
                    [booklet] сохранять файлы { $count } в виде буклетов
                   *[pdf] сохранять файлы { $count } в формате PDF
                    }
    }

print_save_listing = сохранить список { $name } в формате PDF

print_save_one = {
    $form ->
    [booklet] сохранить { $name } как буклет
   *[pdf] сохранить { $name } в формате PDF
    }

print_save_pdf = Сохранить как PDF

print_save_pdf_description = создать PDF-файл каждого файла так, как его показывает предварительный просмотр, рядом с ним или в `dest` (один из них все с `together`), на бумаге локали системы, выложенной и на страницах Печать… занимает (план)

print_save_sheet = {
    $count ->
    [one] сохранить контактный лист файла { $count } в формате PDF
    [few] сохранить контрольный лист из { $count } файлов в формате PDF
    [many] сохранить контрольный лист из { $count } файлов в формате PDF
   *[other] сохранить контактный лист файлов { $count } в формате PDF
    }

print_save_step = {
    $what ->
    [file] сохраните { $name } как { $pdf } в { $folder }
    [files] сохраните { $name } и { $more } как { $pdf } в { $folder }
    [sheet] {
                    $count ->
                    [one] сохраните контактный лист файла { $count } как { $pdf } в { $folder }
                    [few] сохраните контактный лист из { $count } файлов как { $pdf } в { $folder }
                    [many] сохраните контактный лист из { $count } файлов как { $pdf } в { $folder }
                   *[other] сохраните контактный лист файлов { $count } как { $pdf } в { $folder }
                    }
   *[listing] сохраните листинг { $name } как { $pdf } в { $folder }
    }

print_save_together = {
    $count ->
    [one] {
                  $form ->
                  [booklet] сохранить файл { $count } как один буклет
                 *[pdf] сохранить файл { $count } как один PDF-файл
                  }
    [few] {
                  $form ->
                  [booklet] сохранить файлы { $count } как один буклет
                 *[pdf] сохранить файлы { $count } как один PDF-файл
                  }
    [many] {
                   $form ->
                   [booklet] сохранить файлы { $count } как один буклет
                  *[pdf] сохранить файлы { $count } как один PDF-файл
                   }
   *[other] {
                    $form ->
                    [booklet] сохранить файлы { $count } как один буклет
                   *[pdf] сохранить файлы { $count } как один PDF-файл
                    }
    }

print_save_verb = Сохранить как PDF

print_saved_step = {
    $what ->
    [file] сохранил { $name } как { $pdf } в { $folder }
    [files] сохранил { $name } и { $more } как { $pdf } в { $folder }
    [sheet] {
                    $count ->
                    [one] сохранил контактный лист файла { $count } как { $pdf } в { $folder }
                    [few] сохранил контактный лист из { $count } файлов как { $pdf } в { $folder }
                    [many] сохранил контактный лист из { $count } файлов как { $pdf } в { $folder }
                   *[other] сохранил контактный лист файлов { $count } как { $pdf } в { $folder }
                    }
   *[listing] сохранил листинг { $name } как { $pdf } в { $folder }
    }

print_sent = Отправил {
    $pages ->
    [0] {""}
    [one] { $pages } страница {" "}
    [few] { $pages } страницы {" "}
    [many] { $pages } страниц {" "}
   *[other] { $pages } страницы {" "}
    }{
    $what ->
    [file] { $name }
    [files] {
                    $count ->
                    [one] Файл { $count }
                    [few] { $count } файла
                    [many] { $count } файлов
                   *[other] { $count } файлы
                    }
    [sheet] контактный лист
   *[listing] листинг { $name }
    } {
    $to ->
    [file] в { $target }
    [printer] в { $printer }
   *[system] к принтеру
    }

print_sets_of_16 = Наборы по 16 страниц

print_sets_of_32 = Наборы по 32 страницы

print_sheets_in_fold = {
    $count ->
    [one] Лист { $count }, один сгиб
    [few] { $count } листа в один сгиб
    [many] { $count } листов в один сгиб
   *[other] Листы { $count } в один сгиб
    }

print_shows_nothing = Панель ничего не показывает

print_smaller = Меньший файл

print_smaller_folder = Папка, в которой можно уменьшить PDF-файл

print_smaller_help = Изображения в нем не более 150 dpi, как на экране уменьшения размера

print_then = { $said }. { $then }

print_title = {
    $what ->
    [file] Распечатать { $name }
    [files] {
                    $count ->
                    [one] Распечатать файл { $count }
                    [few] Распечатать { $count } файла
                    [many] Распечатать { $count } файлов
                   *[other] Распечатать файлы { $count }
                    }
    [sheet] Распечатать контактный лист
   *[listing] Распечатать список { $name }
    }

print_to = К

print_to_pdf = PDF

print_to_printer = Принтер

print_trim = Обрезать белые поля

print_trim_help = Страницы соответствуют своим чернилам, все одинаковы

print_went_missing = { $name } пропал при создании

print_work_folder = Папка, в которую будет помещен документ

print_wrong_size = картинка не того размера
