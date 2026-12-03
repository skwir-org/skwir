# Catálogo de português (Brasil) de playlists, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
playlists_column_artist = Artista

# draft
playlists_column_length = Duração

# draft
playlists_column_number = #

# draft
playlists_column_title = Título

# draft
playlists_detail_length = Duração total

# draft
playlists_detail_missing = Ausentes

# draft
playlists_detail_remote = Remotas

# draft
playlists_detail_tracks = Faixas

# draft
playlists_first_tracks = { $count ->
        [1] Só a primeira faixa é mostrada · Fonte mostra o resto
       *[other] Só as primeiras { $count } faixas são mostradas · Fonte mostra o resto
    }

# draft
playlists_no_such_track = Faixa inexistente

# draft
playlists_plugin_description = Listar as faixas de arquivos M3U, PLS, XSPF e CUE, e reproduzir as que estão nesta máquina. Entradas remotas são nomeadas, nunca buscadas

# draft
playlists_plugin_title = Listas de reprodução

# draft
playlists_remote_named = Entradas remotas são nomeadas, nunca buscadas

# draft
playlists_row_missing = ausente

# draft
playlists_row_remote = remota

# draft
playlists_title = { $count ->
        [one] Lista de reprodução · { $count } faixa
       *[other] Lista de reprodução · { $count } faixas
    }

# draft
playlists_track_missing = { $path } está ausente

# draft
playlists_track_remote = Esta faixa não está nesta máquina; as pré-visualizações não buscam nada

# draft
playlists_tracks_more = { $count ->
       *[other] mais de { $count }
    }
