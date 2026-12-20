# Russian catalog of skwir-plugin-jump, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
jump_candidates = Варианты для перехода

# draft
jump_candidates_description = Упорядочить места для перехода по запросу, исходя из последних данных zoxide и списка недавних файлов

# draft
jump_no_folder = { $path } не находится ни в одной папке

# draft
jump_no_pane = такой панели нет

# draft
jump_not_absolute = { $path } — не абсолютный путь

# draft
jump_plugin_description = Переход к часто и недавно посещаемым папкам по данным zoxide и недавно использованных файлов; расположение recent:

# draft
jump_plugin_title = Переход

# draft
jump_recent = Недавние
    .gender = masculine
    .genitive = Недавних
    .accusative = Недавние
    .in = в Недавних

# draft
jump_recent_empty = Нет недавних файлов

# draft
jump_recent_empty_detail = Здесь перечислены файлы, которые вы открываете в приложениях, по записям рабочей среды.

# draft
jump_recent_empty_detail_macos = { $days ->
        [1] Здесь перечислены документы, изображения и медиафайлы, открытые за последний день, по записям Spotlight на дисках, которые он индексирует.
        [one] Здесь перечислены документы, изображения и медиафайлы, открытые за последние { $days } день, по записям Spotlight на дисках, которые он индексирует.
        [few] Здесь перечислены документы, изображения и медиафайлы, открытые за последние { $days } дня, по записям Spotlight на дисках, которые он индексирует.
        [many] Здесь перечислены документы, изображения и медиафайлы, открытые за последние { $days } дней, по записям Spotlight на дисках, которые он индексирует.
       *[other] Здесь перечислены документы, изображения и медиафайлы, открытые за последние { $days } дня, по записям Spotlight на дисках, которые он индексирует.
    }

# draft
jump_recent_empty_detail_windows = Здесь перечислены файлы, которые вы открываете, по записям Windows для Проводника. Windows ничего не записывает, если в параметрах меню «Пуск» отключён показ недавних файлов.

# draft
jump_scores = Оценки посещаемости в папке

# draft
jump_scores_description = Насколько часто пользователь обращается к каждому имени в папке, по последним данным zoxide и списка недавних файлов: для папки учитываются и вложенные в неё

# draft
jump_to = Перейти

# draft
jump_to_description = Перейти в папку или в папку файла, выделив его
