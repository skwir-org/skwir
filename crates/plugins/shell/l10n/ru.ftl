shell_ask_accept = Бегать

shell_ask_run = Запустить команду при выборе

shell_ask_run_here = Запустить команду в этой папке

shell_ask_run_here_placeholder = Команда; он работает в этой папке

shell_ask_run_placeholder = Команда; выбранные пути являются его аргументами

shell_copied_paths = Скопировано {
    $count ->
    [one] { $count } путь
    [few] { $count } пути
    [many] { $count } путей
   *[other] { $count } пути
    }

shell_copy_paths = Копирование путей для оболочки

shell_copy_paths_description = Выбранные пути или записи в кавычках для буфера обмена

shell_example_df = Насколько заполнен его диск

shell_example_du = Сколько занимает каждый

shell_example_du_here = Сколько это займет

shell_example_file = Что каждый из себя представляет

shell_example_git = Что говорит об этом мерзавец

shell_example_ls = Что там хранится, в том числе и скрытые файлы

shell_example_ls_ld = Их детали

shell_example_sha = Их контрольные суммы

shell_example_wc = Сколько строк у каждого

shell_examples = Например

shell_line_more = { $line }… и {
    $more ->
    [one] { $more } еще путь
    [few] еще { $more } пути
    [many] еще { $more } путей
   *[other] { $more } еще пути
    }

shell_line_named = { $command } с путями, в которых он их называет: { $paths }

shell_line_no_paths = { $command } без путей

shell_no_folder = записи не находятся ни в одной папке

shell_plugin_description = Скопировать выбранные пути для оболочки; запустить команду по выбору в терминале

shell_plugin_title = Оболочка

shell_program = Программа для команд

shell_program_description = Оболочка, которая запускает команду при выборе: оболочка POSIX или рыба.

shell_program_description_more = Оставьте пустым для вашего ($SHELL), если он один из них, иначе sh.

shell_reference_title = Команда

shell_run = Выполнить команду при выборе…

shell_run_describe = Скажите, какую команду выполняет

shell_run_describe_description = Скажите, что `shell.run` будет запускать с `command` по выбранным путям или записям: им передается строка с первыми путями в качестве его оболочки (после нее или там, где она называет свои аргументы), сколько еще и папка; ошибка для пустой команды или когда ничего не запускается

shell_run_description = Запустите команду оболочки в терминале с выбранными путями или записями в качестве аргументов

shell_run_here = Запустите команду здесь…

shell_run_here_describe = Скажите, какая здесь команда выполняется

shell_run_here_describe_description = Скажите, что `shell.run_here` будет запускать с `command`: строку и папку; ошибка для пустой команды или когда ничего не запускается

shell_run_here_description = Запустите команду оболочки в терминале в папке (`in`, иначе та, которая отображается на панели) без путей

shell_run_menu = Выполнить команду…

shell_run_not_yet = Запуск команды в терминале пока недоступен на { $system }

shell_runs = Запускает { $line } в { $folder }

shell_runs_here_note = Он запускается в терминале, в этой папке, без путей после него, с настройками оболочки > Имена терминалов, после чего терминал остается открытым.

shell_runs_note = После него идут выбранные пути, каждый по одному аргументу, если только он не называет их сам («$@» или $1… в sh, bash или zsh, $argv в fish): тогда они идут только туда. Он запускается в терминале, в папке, в которой они хранятся, с оболочкой «Настройки» > «Имена терминалов», после чего терминал остается открытым.

shell_write_command = Напишите команду для запуска: выбранные пути являются ее аргументами

shell_write_command_here = Напишите команду для запуска в этой папке
