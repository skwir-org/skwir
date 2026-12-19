extend_answer_cut = { $start }…

extend_answered = { $command }: { $value }

extend_arguments_object = аргументы являются объектом

extend_command_failed = { $command }: { $error }

extend_converted_gone = конвертированный файл исчез

extend_copy_answer = Копировать

extend_did_not_start = плагин не запустился

extend_ending = плагин заканчивается

extend_failed_before = плагин не мог запуститься минуту назад

extend_file_not_base64 = файл плагина не имеет формата base64

extend_install_module_worker = Установите { $program } для запуска плагинов, которые являются модулями WebAssembly

extend_may_not_write = этот плагин не может изменять файлы

extend_no_answer = плагин не ответил вовремя

extend_no_page = Страницы { $page } нет: есть { $pages }

extend_no_such_file = в этом вызове нет файла { $handle }

extend_not_reading = плагин не читает то, что его просят

extend_page_not_base64 = страница плагина не имеет формата base64

extend_pages_links_closed = На страницах не переходят по ссылкам. { $plugin } нарисовал: возможно, он не использует сеть

extend_plugin_off = плагин выключен

extend_preview_links_closed = Ссылки не переходят в предварительном просмотре, сделанном { $plugin }: он может не использовать сеть

extend_private_file = приватный файл: плагин снаружи Skwir его не видит (Настройки, Конфиденциальность)

extend_private_folder = личная папка: плагин не достигает ее

extend_private_preview = Этот файл является приватным: плагин снаружи Skwir его не читает (Настройки, Конфиденциальность)

extend_protocol_version = плагин говорит версию протокола { $version }; Skwir говорит на { $oldest } с { $newest }

extend_requirement_module = Запуск модуля WebAssembly этого плагина

extend_shows_nothing = { $plugin } ничего не показывает в этом файле

extend_stopped = плагин остановлен

extend_thumbnail_not_base64 = миниатюра без формата base64

extend_turned_off = {
    $count ->
    [one] Плагин { $plugin } был отключен: он перестал отвечать
    [few] Плагин { $plugin } был отключен: перестал отвечать { $count } раза подряд
    [many] Плагин { $plugin } был отключен: перестал отвечать { $count } раз подряд
   *[other] Плагин { $plugin } был отключен: он перестал отвечать на { $count } несколько раз подряд.
    }

extend_turned_off_action = Плагины

extend_turned_off_meanwhile = плагин был отключен
