# Russian catalog of skwir-plugin-playlists, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
playlists_column_artist = Исполнитель

# draft
playlists_column_length = Длительность

# draft
playlists_column_number = №

# draft
playlists_column_title = Название

# draft
playlists_detail_length = Общая длительность

# draft
playlists_detail_missing = Не найдено

# draft
playlists_detail_remote = В сети

# draft
playlists_detail_tracks = Дорожки

# draft
playlists_first_tracks = { $count ->
        [1] Показана только первая дорожка
        [one] Показаны только первые { $count } дорожка
        [few] Показаны только первые { $count } дорожки
        [many] Показаны только первые { $count } дорожек
       *[other] Показаны только первые { $count } дорожки
    } · остальное — по кнопке «Исходный текст»

# draft
playlists_no_such_track = Такой дорожки нет

# draft
playlists_plugin_description = Показывать дорожки из файлов M3U, PLS, XSPF и CUE и воспроизводить те, что есть на этом компьютере. Дорожки из сети только перечисляются и никогда не загружаются

# draft
playlists_plugin_title = Плейлисты

# draft
playlists_remote_named = Дорожки из сети только перечисляются и никогда не загружаются

# draft
playlists_row_missing = не найдено

# draft
playlists_row_remote = в сети

# draft
playlists_title = { $count ->
        [one] Плейлист · { $count } дорожка
        [few] Плейлист · { $count } дорожки
        [many] Плейлист · { $count } дорожек
       *[other] Плейлист · { $count } дорожки
    }

# draft
playlists_track_missing = Файл { $path } не найден

# draft
playlists_track_remote = Этой дорожки нет на этом компьютере, а предпросмотр ничего не загружает

# draft
playlists_tracks_more = более { $count }
