# Russian catalog of skwir-plugin-git, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
git_column_author = Автор

# draft
git_column_commit = Коммит

# draft
git_column_date = Дата

# draft
git_column_hash = Хеш

# draft
git_column_names = Ветки и теги

# draft
git_commits = { $count }

# draft
git_commits_shown = { $count ->
        [one] Показан { $count } коммит
        [few] Показаны { $count } коммита
        [many] Показано { $count } коммитов
       *[other] Показано { $count } коммита
    }

# draft
git_detail_branch = Ветка

# draft
git_detail_commits = Коммиты

# draft
git_history = История Git

# draft
git_history_on = История Git · { $branch }

# draft
git_names_cut = У некоторых коммитов больше веток и тегов, чем показано

# draft
git_newest = { $count ->
        [1] Только последний коммит
        [one] Последние { $count } коммит
        [few] Последние { $count } коммита
        [many] Последние { $count } коммитов
       *[other] Последние { $count } коммита
    }

# draft
git_newest_names_cut = { $count ->
        [1] Только последний коммит.
        [one] Последние { $count } коммит.
        [few] Последние { $count } коммита.
        [many] Последние { $count } коммитов.
       *[other] Последние { $count } коммита.
    } У некоторых коммитов больше веток и тегов, чем показано

# draft
git_no_commit = Коммитов пока нет

# draft
git_no_commit_changed = Ни один коммит этого не изменял

# draft
git_not_in_repository = Вне репозитория Git

# draft
git_plugin_description = История коммитов папки или файла в репозитории Git, граф слияний и изменения каждого коммита; состояние файлов отмечается в списках

# draft
git_plugin_title = Git

# draft
git_requirement = История коммитов

# draft
git_states_setting = Показывать состояние файлов в Git

# draft
git_states_setting_description = Отмечать в папках репозитория Git изменённые, добавленные в индекс, новые и конфликтующие файлы, а также папки, в которых они лежат.

# draft
git_states_setting_description_more = То же самое показывает столбец Git в списке.

# draft
git_stopped = { $count ->
        [1] Только последний коммит
        [one] Последние { $count } коммит
        [few] Последние { $count } коммита
        [many] Последние { $count } коммитов
       *[other] Последние { $count } коммита
    }: чтение остановлено раньше, чем дошло до самого старого

# draft
git_stopped_names_cut = { $count ->
        [1] Только последний коммит
        [one] Последние { $count } коммит
        [few] Последние { $count } коммита
        [many] Последние { $count } коммитов
       *[other] Последние { $count } коммита
    }: чтение остановлено раньше, чем дошло до самого старого. У некоторых коммитов больше веток и тегов, чем показано

# draft
git_way = История

# draft
git_way_tip = История коммитов из Git
