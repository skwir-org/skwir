# Catálogo de português (Brasil) de index, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
index_background = Indexar em segundo plano

# draft
index_background_always = Sempre enquanto aberto

# draft
index_background_description = Lê as pastas indexadas enquanto você deixa o Skwir em paz, para que uma pesquisa por conteúdo responda a partir do índice.

# draft
index_background_description_more = Desligado, os arquivos só são lidos quando uma pesquisa pede, ou quando você pede para indexar agora.

# draft
index_background_idle = Enquanto ocioso

# draft
index_background_off = Desligado

# draft
index_build = Indexar agora

# draft
index_build_description = Ler as pastas indexadas agora, ou a nomeada, seja o que a configuração de segundo plano disser; em segundo plano, terminando quando acabar

# draft
index_build_not_indexed = { $folder } não está entre as pastas indexadas

# draft
index_folder_as_of = { $folder } · em { $when }: { $read ->
        [one] { $read } arquivo lido
       *[other] { $read } arquivos lidos
    }, { $unread } não

# draft
index_folder_checked = { $folder } · verificada em { $when }: { $read ->
        [one] { $read } arquivo lido
       *[other] { $read } arquivos lidos
    }, { $unread } não

# draft
index_folder_excluded = { $folder } · não indexada: mantida fora do índice por uma exclusão, ou por um arquivo marcador dentro dela

# draft
index_folder_full = { $folder } · não aprende mais, o índice está cheio: { $read ->
        [one] { $read } arquivo lido
       *[other] { $read } arquivos lidos
    }, { $unread } não

# draft
index_folder_gone = { $folder } · não encontrada

# draft
index_folder_private = { $folder } · não indexada: é privada

# draft
index_folder_reading = { $folder } · sendo lida, { $read ->
        [one] { $read } arquivo até agora
       *[other] { $read } arquivos até agora
    }

# draft
index_folder_remote = { $folder } · não indexada: em um servidor, cujos arquivos só são lidos quando pedido

# draft
index_folder_unread = { $folder } · ainda não lida

# draft
index_folder_waits = { $folder } · espera: { $why }

# draft
index_folders = Pastas indexadas

# draft
index_folders_add = Adicionar pasta…

# draft
index_folders_add_command = Indexar uma pasta

# draft
index_folders_add_command_description = Adicionar uma pasta às lidas para pesquisas por conteúdo

# draft
index_folders_add_home = Sua pasta pessoal em si não é indexada: adicione as pastas dentro dela cujos arquivos você pesquisa pelo conteúdo

# draft
index_folders_add_not_text = { $folder } não pode ser indexada: as configurações não conseguem guardar o nome dela, que não é texto

# draft
index_folders_add_within = { $folder } já está indexada, com { $root }

# draft
index_folders_description_first = Seus arquivos são lidos uma vez, para pesquisas pelo que contêm.

# draft
index_folders_description_more = O que as exclusões impedem de entrar no índice fica de fora.

# draft
index_folders_list = Pastas indexadas

# draft
index_folders_list_description = As pastas indexadas, como a página Índice as lista: o estado de cada uma, e o que a indexação em segundo plano faz

# draft
index_folders_name = Pasta

# draft
index_folders_note_off = A indexação em segundo plano está desligada: os arquivos são lidos quando uma pesquisa pede, ou com Indexar agora na paleta.

# draft
index_folders_note_on = Lidas em segundo plano enquanto você deixa o Skwir em paz. Uma pesquisa por conteúdo nessas pastas responde a partir do índice.

# draft
index_folders_remove = Parar de indexar uma pasta

# draft
index_folders_remove_description = Tirar uma pasta das lidas para pesquisas por conteúdo, e liberar o que foi lido dela

# draft
index_folders_state = Estado

# draft
index_forget = Esquecer o índice

# draft
index_forget_description = Liberar o que foi lido das pastas indexadas, ou da nomeada: lido de novo na próxima execução

# draft
index_max_mb = Maior arquivo lido

# draft
index_max_mb_description_first = Em megabytes.

# draft
index_max_mb_description_more = Um arquivo maior não é lido para o índice; uma pesquisa o lê quando olha.

# draft
index_pause = Pausar a indexação

# draft
index_pause_description = Não ler mais arquivos para o índice em segundo plano até retomar

# draft
index_plugin_description = Pesquisas por conteúdo encontram palavras em PDFs e em qualquer arquivo de texto; o que os arquivos leem como texto, guardado para pesquisas

# draft
index_plugin_title = Índice

# draft
index_resume = Retomar a indexação

# draft
index_resume_description = Ler arquivos para o índice em segundo plano de novo, como sua configuração diz

# draft
index_room_mb = Espaço para o que é lido

# draft
index_room_mb_description_first = Em megabytes, no cache.

# draft
index_room_mb_description_more = Passando disso, o texto lido mais antigo é liberado, e lido de novo quando preciso.

# draft
index_roots_data = As pastas indexadas: { $shape }

# draft
index_status = Estado do índice

# draft
index_status_description = Cada pasta indexada: se seu índice está verificado ou em que data, os arquivos lidos e não lidos, as pastas deixadas de fora, e se está sendo lida

# draft
index_waits_battery = na bateria

# draft
index_waits_busy = o computador está ocupado

# draft
index_waits_input = você está usando a janela

# draft
index_waits_memory = a memória está curta

# draft
index_waits_no_idle = o ambiente não diz quando você está ausente

# draft
index_waits_off = a indexação foi desligada

# draft
index_waits_user = você pausou a indexação

# draft
index_while_closed = Também com o Skwir fechado

# draft
index_while_closed_description = Lê as pastas indexadas alguns minutos depois de você entrar, depois a cada hora, enquanto sua sessão está ociosa.

# draft
index_while_closed_description_more = Adiciona uma entrada ao gerenciador de serviços do seu sistema, retirada quando desligado. Onde o ambiente não diz quando você está ausente, nada é lido.

# draft
index_while_closed_failed = A indexação com o Skwir fechado não pôde ser ligada: { $error }
