# Catálogo de português (Portugal) de index, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
index_background_description = Lê as pastas indexadas enquanto deixa o Skwir em paz, para que uma pesquisa por conteúdo responda a partir do índice.

# draft
index_background_description_more = Desligado, os ficheiros só são lidos quando uma pesquisa o pede, ou quando pede para indexar agora.

# draft
index_build_description = Ler agora as pastas indexadas, ou a nomeada, diga o que disser a definição de segundo plano; em segundo plano, terminando quando acabar

# draft
index_folder_as_of = { $folder } · em { $when }: { $read ->
        [one] { $read } ficheiro lido
       *[other] { $read } ficheiros lidos
    }, { $unread } não

# draft
index_folder_checked = { $folder } · verificada em { $when }: { $read ->
        [one] { $read } ficheiro lido
       *[other] { $read } ficheiros lidos
    }, { $unread } não

# draft
index_folder_excluded = { $folder } · não indexada: mantida fora do índice por uma exclusão, ou por um ficheiro marcador dentro dela

# draft
index_folder_full = { $folder } · já não aprende, o índice está cheio: { $read ->
        [one] { $read } ficheiro lido
       *[other] { $read } ficheiros lidos
    }, { $unread } não

# draft
index_folder_reading = { $folder } · a ser lida, { $read ->
        [one] { $read } ficheiro até agora
       *[other] { $read } ficheiros até agora
    }

# draft
index_folder_remote = { $folder } · não indexada: num servidor, cujos ficheiros só são lidos quando pedido

# draft
index_folders_add_home = A sua pasta pessoal em si não é indexada: adicione as pastas dentro dela cujos ficheiros pesquisa pelo conteúdo

# draft
index_folders_add_not_text = { $folder } não pode ser indexada: as definições não conseguem guardar o nome dela, que não é texto

# draft
index_folders_description_first = Os seus ficheiros são lidos uma vez, para pesquisas pelo que contêm.

# draft
index_folders_note_off = A indexação em segundo plano está desligada: os ficheiros são lidos quando uma pesquisa o pede, ou com Indexar agora na paleta.

# draft
index_folders_note_on = Lidas em segundo plano enquanto deixa o Skwir em paz. Uma pesquisa por conteúdo nestas pastas responde a partir do índice.

# draft
index_folders_remove_description = Tirar uma pasta das lidas para pesquisas por conteúdo, e libertar o que foi lido dela

# draft
index_forget_description = Libertar o que foi lido das pastas indexadas, ou da nomeada: lido de novo na próxima execução

# draft
index_max_mb = Maior ficheiro lido

# draft
index_max_mb_description_more = Um ficheiro maior não é lido para o índice; uma pesquisa lê-o quando procura.

# draft
index_pause_description = Deixar de ler ficheiros para o índice em segundo plano até retomar

# draft
index_plugin_description = Pesquisas por conteúdo encontram palavras em PDFs e em qualquer ficheiro de texto; o que os ficheiros dizem como texto, guardado para pesquisas

# draft
index_resume_description = Voltar a ler ficheiros para o índice em segundo plano, como diz a sua definição

# draft
index_room_mb_description_first = Em megabytes, na cache.

# draft
index_room_mb_description_more = Passado esse limite, o texto lido mais antigo é libertado, e lido de novo quando necessário.

# draft
index_status_description = Cada pasta indexada: se o seu índice está verificado ou de quando é, os ficheiros lidos e não lidos, as pastas deixadas de fora, e se está a ser lida

# draft
index_waits_input = está a usar a janela

# draft
index_waits_no_idle = o ambiente de trabalho não diz quando está ausente

# draft
index_waits_user = pôs a indexação em pausa

# draft
index_while_closed_description = Lê as pastas indexadas alguns minutos depois de iniciar sessão, depois a cada hora, enquanto a sua sessão está inativa.

# draft
index_while_closed_description_more = Adiciona uma entrada ao gestor de serviços do seu sistema, retirada quando desligado. Onde o ambiente de trabalho não diz quando está ausente, nada é lido.
