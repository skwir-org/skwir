# Catálogo de português (Brasil) de semantic, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
semantic_contents = Indexar também o que os textos dizem

# draft
semantic_contents_all = Tudo, até { $size }

# draft
semantic_contents_description_first = As pesquisas semânticas também encontram documentos pelo que o texto deles diz.

# draft
semantic_contents_description_more = Ativá-lo lê de novo todos os documentos. O que cada um diz fica guardado no cache, no espaço reservado ao índice semântico.

# draft
semantic_contents_first = Os primeiros { $size }

# draft
semantic_contents_kib = Texto lido de cada documento

# draft
semantic_contents_kib_description_first = Quanto do texto de cada documento as pesquisas semânticas leem.

# draft
semantic_contents_kib_description_more = Ler mais encontra o que um documento longo diz mais adiante, e ocupa mais espaço. Uma mudança lê de novo todos os documentos.

# draft
semantic_fell_back = Não foi possível obter a cópia do Skwir ({ $error }): o original do modelo está sendo baixado de { $server }

# draft
semantic_fetch = Baixar o modelo das pesquisas semânticas

# draft
semantic_fetch_button = Baixar

# draft
semantic_fetch_description = Baixar o modelo de que as pesquisas semânticas (about:) precisam para a pasta de dados do Skwir, do servidor que `semantic.source` indica: a cópia do Skwir em { $offered } (`skwir`, o padrão; o original em { $original } onde ela não puder ser obtida), ou só o original, reduzido aqui (`original`). Cada arquivo é conferido com o tamanho e o hash registrados; nada mais é enviado nem baixado. Mostrado na Atividade, com Cancelar, até o modelo estar no lugar; as pesquisas semânticas respondem a partir da próxima leitura das pastas indexadas (`index.build` as lê agora).

# draft
semantic_fetch_now = Baixar

# draft
semantic_fetch_removing = O modelo das pesquisas semânticas está sendo removido: baixe-o quando a remoção terminar

# draft
semantic_fetch_stopped = O download do modelo das pesquisas semânticas foi interrompido

# draft
semantic_fetched = O modelo está no lugar: as pesquisas semânticas respondem assim que as pastas indexadas forem lidas

# draft
semantic_fetching = Download do modelo das pesquisas semânticas de { $server }

# draft
semantic_fetching_already = O modelo das pesquisas semânticas já está sendo baixado

# draft
semantic_fetching_original = Download do original do modelo das pesquisas semânticas de { $server }

# draft
semantic_making = Redução do modelo das pesquisas semânticas

# draft
semantic_model_absent = Não está neste computador: { $size } de { $server } ou, onde a cópia do Skwir não puder ser obtida, o original, { $original_size } de { $original }

# draft
semantic_model_absent_alone = Não está neste computador: { $size } de { $server }

# draft
semantic_model_absent_original = Não está neste computador: { $size } de { $server }, reduzido aqui

# draft
semantic_model_fetching = Sendo baixado: a Atividade mostra o andamento

# draft
semantic_model_in_place = Neste computador

# draft
semantic_model_removing = Sendo removido

# draft
semantic_model_replaced = { $path } não contém mais o modelo que o Skwir encontrou

# draft
semantic_model_rows_unread = não foi possível ler suas linhas

# draft
semantic_model_unread = Não foi possível ler o modelo: { $error }

# draft
semantic_models = Modelo

# draft
semantic_models_description_first = As pesquisas semânticas precisam deste modelo neste computador.

# draft
semantic_models_description_more = Ele é baixado uma vez, quando você pede, do servidor escolhido abaixo: nada mais é enviado nem baixado.

# draft
semantic_models_list = Modelo das pesquisas semânticas

# draft
semantic_models_list_description = O modelo de que as pesquisas semânticas (about:) precisam, como a página Índice o lista: seu id, nome, estado (neste computador, sendo baixado, ausente, ou por que não pôde ser lido) e se Baixar é oferecido, de memória

# draft
semantic_models_name = Modelo

# draft
semantic_models_state = Estado

# draft
semantic_no_data_folder = Não há pasta de dados onde colocar o modelo

# draft
semantic_no_model = Nenhum modelo para achar arquivos pelo significado: baixe-o

# draft
semantic_packs = Modelo do índice semântico

# draft
semantic_packs_description_first = As pesquisas semânticas precisam dele neste computador, onde ele lê o significado dos nomes e dos textos dos arquivos.

# draft
semantic_packs_description_more = Ele é baixado uma vez, quando você pede, para a sua pasta de dados: nada mais é enviado nem baixado.

# draft
semantic_packs_list = Modelo das pesquisas semânticas neste computador

# draft
semantic_packs_list_description = O modelo de que as pesquisas semânticas (about:) precisam, como Configurações › IA o lista, de memória: seu id e nome; se estiver neste computador, o que faz, seu tamanho em bytes e de quem é a pasta em que está (`place`: own, system ou package); senão, seu estado, e se Baixar é oferecido

# draft
semantic_packs_name = Modelo

# draft
semantic_packs_state = Onde está

# draft
semantic_plugin_description = Pesquisas semânticas (about:) acham arquivos pelo que seus nomes dizem, em muitas línguas: um índice do significado dos nomes, feito por um modelo baixado uma vez

# draft
semantic_plugin_title = Índice semântico

# draft
semantic_question = As pesquisas semânticas precisam de um modelo, { $size } de { $server } ou, onde a cópia do Skwir não puder ser obtida, o original, { $original_size } de { $original }: baixar agora?

# draft
semantic_question_alone = As pesquisas semânticas precisam de um modelo, { $size } de { $server }: baixar agora?

# draft
semantic_question_original = As pesquisas semânticas precisam de um modelo, { $size } de { $server }, reduzido aqui: baixar agora?

# draft
semantic_read_now = Ler agora

# draft
semantic_remove = Remover o modelo das pesquisas semânticas

# draft
semantic_remove_asks = Remover { $model } libera { $size } na sua pasta de dados: as pesquisas semânticas não acham nada até ele ser baixado de novo.

# draft
semantic_remove_description = Excluir da pasta de dados do Skwir o modelo de que as pesquisas semânticas (about:) precisam, pelo id como `semantic.packs` o lista: ele é liberado primeiro, e as pesquisas semânticas não acham nada até ele ser baixado de novo (`semantic.fetch`). Os vetores feitos com ele ficam no cache, guardados para ele: usados de novo, e contados no espaço do índice semântico (`semantic.mb`), quando ele for baixado de novo; a primeira execução de outro modelo os remove. Nunca um modelo que o sistema ou um pacote instalou, nem um que esteja sendo baixado

# draft
semantic_remove_fetching = O modelo das pesquisas semânticas está sendo baixado: remova-o quando o download terminar

# draft
semantic_remove_unknown = { $id } não é o modelo que as pesquisas semânticas encontraram

# draft
semantic_room_full = Espaço esgotado: os arquivos ainda não indexados ficam de fora, e as pesquisas semânticas percorrem as pastas deles; aumente o espaço para indexá-los.

# draft
semantic_room_mb = Espaço para o índice semântico

# draft
semantic_room_mb_description_first = Em megabytes, no cache.

# draft
semantic_room_mb_description_more = Passando disso, nada mais é lido para ele até que se abra espaço.

# draft
semantic_section = Índice semântico

# draft
semantic_similar_meaning = Por significado

# draft
semantic_source = De onde vem o modelo

# draft
semantic_source_description_first = De qualquer forma, o modelo é o mesmo, conferido arquivo por arquivo.

# draft
semantic_source_description_more = Onde a cópia do Skwir não puder ser obtida, o original é baixado e reduzido aqui.

# draft
semantic_source_original = O original, { $size } de { $server }, reduzido aqui

# draft
semantic_source_skwir = A cópia do Skwir, { $size } de { $server }
