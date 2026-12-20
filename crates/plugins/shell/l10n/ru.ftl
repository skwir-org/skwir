# Russian catalog of skwir-plugin-shell, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
shell_ask_accept = Выполнить

# draft
shell_ask_run = Выполнить команду для выделенного

# draft
shell_ask_run_here = Выполнить команду в этой папке

# draft
shell_ask_run_here_placeholder = Команда; выполняется в этой папке

# draft
shell_ask_run_placeholder = Команда; её аргументы — выделенные пути

# draft
shell_copied_paths = { $count ->
        [one] Скопирован { $count } путь
        [few] Скопировано { $count } пути
        [many] Скопировано { $count } путей
       *[other] Скопировано { $count } пути
    }

# draft
shell_copy_paths = Копировать пути для оболочки

# draft
shell_copy_paths_description = Выделенные пути или пути переданных элементов, экранированные для оболочки, в буфер обмена

# draft
shell_example_df = Насколько заполнен диск

# draft
shell_example_du = Сколько места занимает каждый

# draft
shell_example_du_here = Сколько места занимает папка

# draft
shell_example_file = Что представляет собой каждый

# draft
shell_example_git = Что говорит об этом Git

# draft
shell_example_ls = Содержимое, включая скрытые файлы

# draft
shell_example_ls_ld = Подробности о них

# draft
shell_example_sha = Их контрольные суммы

# draft
shell_example_wc = Сколько строк в каждом

# draft
shell_examples = Например

# draft
shell_line_more = { $line } … и { $more ->
        [one] ещё { $more } путь
        [few] ещё { $more } пути
        [many] ещё { $more } путей
       *[other] ещё { $more } пути
    }

# draft
shell_line_named = { $command }  с путями там, где команда их указывает: { $paths }

# draft
shell_line_no_paths = { $command }  без путей

# draft
shell_no_folder = элементы не находятся ни в какой папке

# draft
shell_plugin_description = Копировать выделенные пути для оболочки; выполнять команду для выделенного в терминале

# draft
shell_plugin_title = Командная оболочка

# draft
shell_program = Программа для команд

# draft
shell_program_description = Оболочка, которая выполняет команду для выделенного: оболочка POSIX или fish.

# draft
shell_program_description_more = Оставьте пустым, чтобы использовать вашу ($SHELL), если она из их числа, иначе sh.

# draft
shell_reference_title = Команда

# draft
shell_run = Выполнить команду для выделенного…

# draft
shell_run_describe = Сообщить, что выполнит команда

# draft
shell_run_describe_description = Сообщить, что `shell.run` выполнит с `command` для выделенных путей или путей переданных элементов: строку с первыми путями в том виде, в каком их получит оболочка (после команды или там, где она указывает свои аргументы), сколько ещё путей и папку; ошибка, если команда пуста или выполнять нечего

# draft
shell_run_description = Выполнить команду оболочки в терминале с выделенными путями или путями переданных элементов в качестве аргументов

# draft
shell_run_here = Выполнить команду здесь…

# draft
shell_run_here_describe = Сообщить, что команда выполнит здесь

# draft
shell_run_here_describe_description = Сообщить, что `shell.run_here` выполнит с `command`: строку и папку; ошибка, если команда пуста или выполнять нечего

# draft
shell_run_here_description = Выполнить команду оболочки в терминале в папке (`in`, иначе в той, что показывает панель), без путей

# draft
shell_run_menu = Выполнить команду…

# draft
shell_run_not_yet = Выполнение команды в терминале пока недоступно в { $system }

# draft
shell_runs = Будет выполнено { $line } в { $folder }

# draft
shell_runs_here_note = Команда выполняется в терминале, в этой папке, без путей после неё, в оболочке, указанной в «Настройки › Терминал»; после выполнения терминал остаётся открытым.

# draft
shell_runs_note = Выделенные пути добавляются после команды, каждый — отдельным аргументом, если она не указывает их сама ("$@" или $1… в sh, bash или zsh, $argv в fish): тогда они подставляются только туда. Команда выполняется в терминале, в папке, где они находятся, в оболочке, указанной в «Настройки › Терминал»; после выполнения терминал остаётся открытым.

# draft
shell_write_command = Введите команду: выделенные пути станут её аргументами

# draft
shell_write_command_here = Введите команду для выполнения в этой папке
