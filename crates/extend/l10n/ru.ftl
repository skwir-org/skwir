# Russian catalog of skwir-extend, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
extend_answer_cut = { $start }…

# draft
extend_answered = { $command }: { $value }

# draft
extend_arguments_object = аргументы должны быть объектом

# draft
extend_command_failed = { $command }: { $error }

# draft
extend_converted_gone = преобразованного файла больше нет

# draft
extend_copy_answer = Копировать

# draft
extend_did_not_start = плагин не запустился

# draft
extend_ending = плагин завершает работу

# draft
extend_failed_before = плагин только что не смог запуститься

# draft
extend_file_not_base64 = файл, полученный от плагина, не в формате base64

# draft
extend_install_module_worker = Чтобы запускать плагины в виде модулей WebAssembly, установите { $program }

# draft
extend_may_not_write = этому плагину не разрешено изменять файлы

# draft
extend_no_answer = плагин не ответил вовремя

# draft
extend_no_page = Страницы { $page } нет: всего страниц — { $pages }

# draft
extend_no_such_file = в этом вызове нет файла { $handle }

# draft
extend_not_reading = плагин не читает обращённые к нему запросы

# draft
extend_page_not_base64 = страница, полученная от плагина, не в формате base64

# draft
extend_pages_links_closed = На страницах, нарисованных плагином { $plugin }, ссылки не открываются: ему не разрешено использовать сеть

# draft
extend_plugin_off = плагин выключен

# draft
extend_preview_links_closed = В предпросмотре, созданном плагином { $plugin }, ссылки не открываются: ему не разрешено использовать сеть

# draft
extend_private_file = это личный файл: сторонний плагин его не видит (Настройки › Конфиденциальность)

# draft
extend_private_folder = это личная папка: у плагина нет к ней доступа

# draft
extend_private_preview = Это личный файл: сторонний плагин его не читает (Настройки › Конфиденциальность)

# draft
extend_protocol_version = плагин использует версию протокола { $version }, а Skwir поддерживает версии от { $oldest } до { $newest }

# draft
extend_requirement_module = Запуск модуля WebAssembly этого плагина

# draft
extend_shows_nothing = { $plugin }: для этого файла показать нечего

# draft
extend_stopped = плагин остановился

# draft
extend_thumbnail_not_base64 = миниатюра не в формате base64

# draft
extend_turned_off = { $count ->
        [1] Плагин { $plugin } выключен: он перестал отвечать
        [one] Плагин { $plugin } выключен: он не ответил { $count } раз подряд
        [few] Плагин { $plugin } выключен: он не ответил { $count } раза подряд
        [many] Плагин { $plugin } выключен: он не ответил { $count } раз подряд
       *[other] Плагин { $plugin } выключен: он не ответил { $count } раза подряд
    }

# draft
extend_turned_off_action = Плагины

# draft
extend_turned_off_meanwhile = плагин был выключен
