# Russian catalog of skwir-plugin-control, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
control_agents_off = `{ $command }` доступна только пользователю: он может разрешить агентам запрашивать её параметром { $setting } в настройках Skwir

# draft
control_another_listens = запросы принимает другое окно Skwir

# draft
control_ask = Агент хочет выполнить команду { $command }

# draft
control_ask_detail = { $command }: { $description }

# draft
control_ask_detail_arguments = { $command }: { $description }
    { $arguments }

# draft
control_ask_form = Агент хочет выполнить команду { $command }: { $form }

# draft
control_cannot_listen = Агенты и скрипты не могут подключиться: { $error }

# draft
control_channel_folder = папка канала

# draft
control_closed_unasked = Skwir закрылся до того, как пользователь ответил

# draft
control_closed_unreviewed = Skwir закрылся до ответа на предложенный план

# draft
control_closing = Skwir закрывается

# draft
control_elsewhere = при обращении к { $path } система свяжется с другим компьютером, чего агент не может делать без спроса: сначала пользователь должен открыть этот путь в Skwir

# draft
control_instructions = Skwir — файловый менеджер. Каждый инструмент — это одна из его команд, точки в имени которой записаны двумя знаками подчёркивания. Указывайте файлы, с которыми работает команда, в её аргументе `entries` полными путями: выделение принадлежит пользователю и может измениться между двумя вызовами (инструмент `entries` перечисляет то, что показывает панель, а с `location` — содержимое папки, не меняя того, что видит пользователь). Команда, которая изменила бы файлы, предлагает план, и пользователь просматривает его в окне Skwir; в ответе сказано, применил ли он план и как или отклонил его. Команда, которая действует иначе, сначала спрашивает пользователя. Личные папки вам никогда не показываются.

# draft
control_names_dialog = `{ $command }` относится к окну, которое отвечает на диалог открытия или сохранения другой программы, а отвечать в нём может только пользователь

# draft
control_no_script_endpoint = окно не принимает команды скриптов: перезапустите Skwir, прежде чем выполнять эту команду

# draft
control_not_allowed = пользователь не разрешил выполнить эту команду

# draft
control_not_answering = канал для агентов и скриптов не отвечает

# draft
control_not_listening = Skwir не открыт, или плагин «Агенты и скрипты» выключен: откройте Skwir и включите его в разделе «Настройки › Плагины»

# draft
control_not_the_users = канал для агентов и скриптов занят другой учётной записью

# draft
control_nothing_selected = ничего не выбрано: укажите файлы в `entries` полными путями

# draft
control_nothing_to_paste = вставлять нечего: укажите файлы в `clipboard.entries` полными путями, а также были ли они вырезаны

# draft
control_plan_waits = план ждёт просмотра пользователем в Skwir

# draft
control_plugin_description = Позволить агентам ИИ (через MCP: skwir mcp) и скриптам (skwir cmd) управлять этим окном. Изменения, которые они хотят внести, предлагаются вам для просмотра. Этим сможет пользоваться любая программа, запущенная от вашего имени.

# draft
control_plugin_title = Агенты и скрипты

# draft
control_private = здесь указана личная папка, которую Skwir не показывает агентам (Настройки › Конфиденциальность)

# draft
control_proposer = Агент

# draft
control_reads_elsewhere = при обращении к пути, который читает этот вызов, система свяжется с другим компьютером, чего агент не может делать без спроса: сначала пользователь должен открыть этот путь в Skwir

# draft
control_reads_private = путь, который читает этот вызов, личный: Skwir не показывает его агентам (Настройки › Конфиденциальность)

# draft
control_review_without_window = перед применением план нужно просмотреть в окне Skwir, а ни одно окно не открыто: откройте skwir и повторите запрос (план: { $plan })

# draft
control_script_proposer = Скрипт

# draft
control_status = Агенты и скрипты

# draft
control_status_agent = сервер MCP, запускаемый командой: skwir mcp

# draft
control_status_description = Принимает ли это окно запросы агентов и скриптов, где именно и как агенту к нему подключиться

# draft
control_status_script = skwir cmd [--apply] <команда> [<аргументы, объект JSON>]

# draft
control_tool_asks = { $description } (сначала спрашивает пользователя в окне Skwir)

# draft
control_unanswered = пользователь не ответил: повторите запрос, когда он будет на месте

# draft
control_unknown_command = неизвестная команда `{ $command }`

# draft
control_user_only = `{ $command }` отвечает пользователю в окне Skwir: выполнить её может только он сам
