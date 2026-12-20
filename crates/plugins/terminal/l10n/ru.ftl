# Russian catalog of skwir-plugin-terminal, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
terminal_follow = Следовать за показанной папкой

# draft
terminal_follow_description = Терминал переходит в папку, которую показывает панель, а панель — туда, куда вы переходите командой cd.

# draft
terminal_follow_description_more = Пока в терминале работает программа, в него ничего не вводится.

# draft
terminal_plugin_description = Терминал под панелями (F4), который переходит вслед за панелью и ведёт панель туда, куда вы переходите командой cd

# draft
terminal_plugin_title = Терминал

# draft
terminal_program = Оболочка

# draft
terminal_program_description = Программа, которая работает в терминале.

# draft
terminal_program_description_more = Оставьте пустым, чтобы использовать вашу оболочку входа.

# draft
terminal_scrollback = История

# draft
terminal_scrollback_description = На сколько строк можно прокрутить назад в терминалах, открытых после изменения; не более { $most }.

# draft
terminal_scrollback_description_more = Когда история заполнена, каждые { $lines } строк широкого терминала занимают около 30 МБ.

# draft
terminal_scrollback_lines = { $n ->
        [one] { $n } строка
        [few] { $n } строки
        [many] { $n } строк
       *[other] { $n } строки
    }

# draft
terminal_unknown_quoting = Skwir не знает, как { $shell } экранирует пути, и не вводит их

# draft
terminal_unknown_quoting_unnamed = Skwir не знает, как эта оболочка экранирует пути, и не вводит их

# draft
terminal_untypable = { $name } нельзя ввести в командной строке
