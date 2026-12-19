shrink_already = { $copy } уже был уменьшенной копией { $file }

shrink_already_there = { $name } уже есть

shrink_as_small = { $name } настолько мал, насколько это возможно: копия не была сделана

shrink_at_most = Максимум

shrink_at_most_placeholder = Без ограничений или размер: 2 MB, 500 KB

shrink_at_most_refused = Максимум: { $why }

shrink_both = {
    $pixels ->
    [one] Изображения не более { $dpi } dpi; картинки { $pixels } пиксель
    [few] Изображения не более { $dpi } dpi; картинки { $pixels } пикселя
    [many] Изображения не более { $dpi } dpi; картинки { $pixels } пикселей
   *[other] Изображения не более { $dpi } dpi; картинки { $pixels } пикселей
    }

shrink_cancelled = Создание копии отменено

shrink_clash_cancelled = Отменено: ничто не было уменьшено

shrink_closing = Skwir закрывается

shrink_dialog_accept = {
    $count ->
    [1] Сделать копию
   *[other] Делайте копии
    }

shrink_dialog_intro = {
    $count ->
    [1] Рядом сделана уменьшенная копия; файл остается как есть.
   *[other] Рядом с каждым файлом создается уменьшенная копия; файлы остаются такими, какие они есть.
    }

shrink_dialog_title = {
    $count ->
    [1] Уменьшить размер { $name }
   *[other] Уменьшить размер файлов { $count }
    }

shrink_gray = В сером цвете

shrink_gray_help = В оттенках серого

shrink_gray_help_pdfs = Картинки и изображения в формате PDF в оттенках серого

shrink_in_place_only = { $name } принимает только копии, записанные на месте: уменьшенная копия не создается

shrink_lossless = без потерь

shrink_lossless_at_most = Качество `lossless` ничего не перекодирует, поэтому оно не может сохранить копию меньшего размера: дайте `at_most` с качеством `print`, `screen` или `small`

shrink_lossless_jpeg = Без потерь формат JPEG остается таким, какой он есть: выберите «Печать», «Экран» или «Маленький» или удалите его местоположение и сведения о камере

shrink_made = сделал { $copy }, уменьшенную копию { $file }

shrink_make = сделать { $copy }, уменьшенную копию { $file }

shrink_make_verb = Сделать копию меньшего размера

shrink_no_folder = Файл находится не в папке

shrink_no_size = { $typed } не имеет размера

shrink_no_unit = { $unit } не является единицей измерения: напишите КБ или МБ

shrink_none_made_note = Уменьшенной копии { $name } не было: { $said }

shrink_none_made_strip = Уменьшенная копия { $name } не была создана, поэтому ее местоположение и сведения о камере также не были удалены

shrink_not_a_folder = { $name } — это не папка

shrink_not_a_picture = { $name } не является ни изображением JPEG или PNG, ни PDF-файлом

shrink_not_placed = { $name } не удалось поместить в { $folder }

shrink_not_under = { $name } не удалось подогнать под заданный размер: его самая маленькая копия - { $size }

shrink_note = { $name }: { $said }

shrink_nothing = Нечего делать меньше

shrink_nothing_made = Ничто не становится меньше, пока вы не выберете.

shrink_nothing_re_encoded = Ничего не перекодировано

shrink_pdf_dpi = Изображения не более { $dpi } dpi

shrink_picture_pixels = {
    $pixels ->
    [one] Максимум { $pixels } пикселей в поперечнике.
    [few] Максимум { $pixels } пикселя в поперечнике
    [many] Не более { $pixels } пикселей в поперечнике
   *[other] Не более { $pixels } пикселей поперек.
    }

shrink_plan = {
    $count ->
    [1] сделать уменьшенную копию { $name }
   *[other] делать уменьшенные копии файлов { $count }
    }

shrink_plugin_description = Уменьшите копии изображений и PDF-файлов рядом с ними: «Уменьшить размер…», «Сжать» и в меню предварительного просмотра

shrink_plugin_off = Меньшие копии нуждаются в плагине

shrink_plugin_title = Уменьшенные копии

shrink_print = Распечатать

shrink_quality = Качество

shrink_reduce = Делайте копии меньшего размера

shrink_reduce_ask_description = Спросите, насколько маленький, а затем сделайте уменьшенную копию каждого изображения и PDF-файл рядом с ним, как это делает `shrink.reduce`

shrink_reduce_description = Сделайте уменьшенную копию каждого изображения (JPEG, PNG) и PDF-файл рядом с ним или в `dest` с именем `name (reduced).ext`: `quality` без потерь, распечатайте (изображения размером 3840 пикселей в поперечнике, изображения PDF-файла 300 dpi), экран (1920, 150 dpi) или уменьшенный размер. (1280, 96 dpi); `gray`; `strip`, местоположение изображения и сведения о камере не указаны; `at_most` размер каждой копии подходит, пробовали меньшие шаги. Копия, которая бы не была меньшего размера, не делается (план)

shrink_reduce_size = Уменьшить размер…

shrink_requirement = Изготовление уменьшенных копий

shrink_same_pixels = Те же пиксели, ничего не потеряно

shrink_screen = Экран

shrink_small = Маленький

shrink_strip = Удалить местоположение и сведения о камере

shrink_strip_help = Дата съемки остается

shrink_went_missing = { $name } пропал при создании

shrink_work_folder = Папка, в которую нужно сделать копию
