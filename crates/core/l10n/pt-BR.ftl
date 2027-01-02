# Catálogo de português (Brasil) de core, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
access_another_file = { $name } agora é outro arquivo

# draft
access_both_already = { $inside ->
        [yes] o acesso e o grupo de { $name } e de tudo dentro já estavam como pedido
       *[no] o acesso e o grupo de { $name } já estavam como pedido
    }

# draft
access_change_both = { $inside ->
        [yes] mudar o acesso e o grupo de { $name } e de tudo dentro
       *[no] mudar o acesso e o grupo de { $name }
    }

# draft
access_change_group = { $inside ->
        [yes] mudar o grupo de { $name } e de tudo dentro
       *[no] mudar o grupo de { $name }
    }

# draft
access_change_mode = { $inside ->
        [yes] mudar quem pode usar { $name } e tudo dentro ({ $mode })
       *[no] mudar quem pode usar { $name } ({ $mode })
    }

# draft
access_changed_both = { $inside ->
        [yes] mudou o acesso e o grupo de { $name } e de tudo dentro
       *[no] mudou o acesso e o grupo de { $name }
    }

# draft
access_changed_group = { $inside ->
        [yes] mudou o grupo de { $name } e de tudo dentro
       *[no] mudou o grupo de { $name }
    }

# draft
access_changed_mode = { $inside ->
        [yes] mudou quem pode usar { $name } e tudo dentro
       *[no] mudou quem pode usar { $name }
    }

# draft
access_clause_also = { $who ->
        [u] o dono
        [g] o grupo
        [o] outros
        [ug] o dono e o grupo
        [uo] o dono e outros
        [go] o grupo e outros
        [umask] todos, menos o que a umask ({ $umask }) deixa de fora
       *[all] todos
    } também pode { $does }

# draft
access_clause_no_longer = { $who ->
        [u] o dono
        [g] o grupo
        [o] outros
        [ug] o dono e o grupo
        [uo] o dono e outros
        [go] o grupo e outros
        [umask] todos, menos o que a umask ({ $umask }) deixa de fora
       *[all] todos
    } não pode mais { $does }

# draft
access_clause_none = { $who ->
        [u] o dono
        [g] o grupo
        [o] outros
        [ug] o dono e o grupo
        [uo] o dono e outros
        [go] o grupo e outros
        [umask] todos, menos o que a umask ({ $umask }) deixa de fora
       *[all] todos
    } não pode usá-lo

# draft
access_clause_nothing = nada muda para { $who ->
        [u] o dono
        [g] o grupo
        [o] outros
        [ug] o dono e o grupo
        [uo] o dono e outros
        [go] o grupo e outros
        [umask] todos, menos o que a umask ({ $umask }) deixa de fora
       *[all] todos
    }

# draft
access_clause_only = { $who ->
        [u] o dono
        [g] o grupo
        [o] outros
        [ug] o dono e o grupo
        [uo] o dono e outros
        [go] o grupo e outros
        [umask] todos, menos o que a umask ({ $umask }) deixa de fora
       *[all] todos
    } só pode { $does }

# draft
access_does_both = { $letters ->
        [r] ler
        [w] escrever
        [x] executá-lo
        [rw] ler e escrever
        [rx] ler e executá-lo
        [wx] escrever e executá-lo
        [X] abri-lo, ou executá-lo onde alguém já pode
        [rX] ler e abri-lo, ou executá-lo onde alguém já pode
        [wX] escrever e abri-lo, ou executá-lo onde alguém já pode
        [rwX] ler, escrever e abri-lo, ou executá-lo onde alguém já pode
       *[rwx] ler, escrever e executá-lo
    }

# draft
access_does_copy = o que { $class ->
        [u] o dono
        [g] o grupo
       *[o] outros
    } pode

# draft
access_does_file = { $letters ->
        [r] ler
        [w] escrever
        [x] executá-lo
        [rw] ler e escrever
        [rx] ler e executá-lo
        [wx] escrever e executá-lo
        [X] executá-lo onde alguém já pode
        [rX] ler e executá-lo onde alguém já pode
        [wX] escrever e executá-lo onde alguém já pode
        [rwX] ler, escrever e executá-lo onde alguém já pode
       *[rwx] ler, escrever e executá-lo
    }

# draft
access_does_folder = { $letters ->
        [r] listá-la
        [w] mudar o que ela contém
        [x] abri-la
        [rw] listá-la e mudar o que ela contém
        [rx] listá-la e abri-la
        [wx] mudar o que ela contém e abri-la
       *[rwx] listá-la, mudar o que ela contém e abri-la
    }

# draft
access_drive_read_only = a unidade é somente leitura

# draft
access_each_class = o dono { $owner ->
        [none] não pode usá-lo
       *[some] pode { $owner_does }
    }, o grupo { $group ->
        [none] não pode usá-lo
       *[some] pode { $group_does }
    }, outros { $others ->
        [none] não pode usá-lo
       *[some] pode { $others_does }
    }

# draft
access_everyone_may = todos { $all ->
        [none] não podem usá-lo
       *[some] podem { $all_does }
    }

# draft
access_failed_not_put_back = { $error }, e { $not_put_back }

# draft
access_files_and_folders = arquivos { $files }; pastas { $folders }

# draft
access_folder_keeps_set_id = { $said }; uma pasta mantém os bits de set-ID que tem ({ $clears } os limpa)

# draft
access_gone = { $name } não está mais lá

# draft
access_group_already = { $inside ->
        [yes] o grupo de { $name } e de tudo dentro já estava como pedido
       *[no] o grupo de { $name } já estava como pedido
    }

# draft
access_in_trash = { $name } está na Lixeira: restaure-o primeiro

# draft
access_inside_not_yours = { $path } lá dentro não é seu: só o dono pode mudar quem pode usá-lo

# draft
access_mode_already = { $inside ->
        [yes] quem pode usar { $name } e tudo dentro já estava como pedido
       *[no] quem pode usar { $name } já estava como pedido
    }

# draft
access_mode_comes_to = { $mode }: { $who }

# draft
access_no_class = { $part } não nomeia nenhuma classe, e este sistema não diz o que sua umask deixa de fora, como o chmod faria: nomeie as classes, como u{ $clause } para o dono ou a{ $clause } para todos

# draft
access_not_a_mode = { $text } não é um modo: escreva-o como o chmod faz, como 644, u+x ou go-w

# draft
access_not_changed = não foi possível mudar quem pode usar { $path }

# draft
access_not_given_back = não foi possível devolvê-lo ao grupo { $group }

# draft
access_not_given_group = não foi possível dar { $path } ao grupo { $group }

# draft
access_not_in_group = você não está no grupo { $group }

# draft
access_not_kept = a unidade que contém { $name } não manteve a mudança: seu sistema de arquivos não guarda permissões

# draft
access_not_owner = só o dono pode mudar quem pode usá-lo

# draft
access_not_put_back = { $more ->
        [0] não foi possível restaurar quem pode usar { $path }: { $error }
       *[other] não foi possível restaurar quem pode usar { $path } (e mais { $more }): { $error }
    }

# draft
access_not_read_only = Não é somente leitura

# draft
access_not_yours = { $path } não é seu

# draft
access_nothing_asked = nada para mudar: dê um modo ou um grupo

# draft
access_owner_group_then_others = o dono e o grupo { $both ->
        [none] não podem usá-lo
       *[some] podem { $both_does }
    }, outros { $others ->
        [none] não podem usá-lo
       *[some] podem { $others_does }
    }

# draft
access_owner_then_rest = o dono { $owner ->
        [none] não pode usá-lo
       *[some] pode { $owner_does }
    }, o grupo e outros { $rest ->
        [none] não podem usá-lo
       *[some] podem { $rest_does }
    }

# draft
access_put_back = { $more ->
        [0] restaurar quem pode usar { $name }
       *[other] restaurar quem pode usar { $name } e mais { $more }
    }

# draft
access_put_back_already = { $more ->
        [0] quem pode usar { $name } já estava como antes
       *[other] quem pode usar { $name } e mais { $more } já estava como antes
    }

# draft
access_put_back_done = { $more ->
        [0] restaurar quem pode usar { $name }
       *[other] restaurar quem pode usar { $name } e mais { $more }
    }

# draft
access_read_only = Somente leitura

# draft
access_reference = Acesso

# draft
access_reference_600 = Só o dono lê e escreve

# draft
access_reference_644 = O dono lê e escreve; o grupo e outros leem

# draft
access_reference_700 = Só o dono lê, escreve e executa

# draft
access_reference_755 = Todos leem e executam; o dono também escreve

# draft
access_reference_also = Também pode

# draft
access_reference_big_x = Abrir pastas, e executar o que alguém já pode executar

# draft
access_reference_clauses_note = As cláusulas vão uma após outra, separadas por vírgulas: u+x,go-w.

# draft
access_reference_digits = Dígitos: dono, grupo, outros

# draft
access_reference_digits_note = Cada dígito soma 4 para ler, 2 para escrever e 1 para executar (para abrir uma pasta).

# draft
access_reference_everyone = Todos

# draft
access_reference_group = O grupo

# draft
access_reference_no_longer = Não pode mais

# draft
access_reference_only = Só pode

# draft
access_reference_others = Outros

# draft
access_reference_owner = O dono

# draft
access_reference_r = Ler (listar, para uma pasta)

# draft
access_reference_s = Executar como seu dono ou grupo; o grupo de uma pasta passa adiante

# draft
access_reference_t = Só os donos removem o que uma pasta contém

# draft
access_reference_then = Depois

# draft
access_reference_w = Escrever (mudar o que uma pasta contém)

# draft
access_reference_what = O quê

# draft
access_reference_who = Quem

# draft
access_reference_x = Executar (abrir, para uma pasta)

# draft
access_refused = { $name }: { $why }

# draft
access_set_gid_cleared = o sistema limpou o bit de set-group-ID de { $name }: só um membro de seu grupo pode defini-lo

# draft
access_sgid_both_file = um arquivo executa como seu grupo

# draft
access_sgid_both_file_gone = um arquivo não executa mais como seu grupo

# draft
access_sgid_both_folder = o que é criado em uma pasta assume seu grupo

# draft
access_sgid_both_folder_gone = o que é criado em uma pasta não assume mais seu grupo

# draft
access_sgid_file = ele executa como seu grupo

# draft
access_sgid_file_gone = ele não executa mais como seu grupo

# draft
access_sgid_folder = o que é criado nela assume seu grupo

# draft
access_sgid_folder_gone = o que é criado nela não assume mais seu grupo

# draft
access_sticky_both = só os donos podem remover o que uma pasta contém

# draft
access_sticky_both_gone = quem pode mudar uma pasta pode remover o que ela contém

# draft
access_sticky_file = ele mantém um sticky bit, que um arquivo ignora

# draft
access_sticky_file_gone = seu sticky bit, que um arquivo ignora, some

# draft
access_sticky_folder = só os donos podem remover o que ela contém

# draft
access_sticky_folder_gone = quem pode mudá-la pode remover o que ela contém

# draft
access_stopped_not_put_back = parou, e { $not_put_back }

# draft
access_suid_both = um arquivo executa como seu dono

# draft
access_suid_both_gone = um arquivo não executa mais como seu dono

# draft
access_suid_file = ele executa como seu dono

# draft
access_suid_file_gone = ele não executa mais como seu dono

# draft
access_suid_folder = ela mantém um bit de set-user-ID, que uma pasta ignora

# draft
access_suid_folder_gone = seu bit de set-user-ID, que uma pasta ignora, some

# draft
access_then = { $said }; { $then }

# draft
access_unreadable = não foi possível ler { $path }

# draft
access_windows_each_stays = Cada um fica como está: aqui só o w do dono é mantido

# draft
app_access_group_title = mudar acesso e grupo

# draft
app_access_nothing = diga um modo, um grupo ou ambos

# draft
app_access_title = mudar acesso ({ $mode })

# draft
app_apply_plan = Aplicar plano

# draft
app_apply_plan_description = Aplicar um plano dado como dados (plan): como o de qualquer comando, quem chama o aplica, na hora para o gesto do próprio usuário, após revisão para um agente

# draft
app_arriving = Chegando a uma pasta

# draft
app_arriving_description = Devolver o que as operações em espera e em andamento trazem para uma pasta (a do painel quando nenhuma é dada) e ainda não chegaram (ADR-135): o nome de cada item lá, o plano que o traz, seu estado (em espera, começando, copiando com outras na fração do lote, movendo na própria fração de 0 a 1, chegado: no lugar enquanto sua operação continua), se sua operação está pausada, de onde é copiado ou movido, e se é uma pasta ou um arquivo de que tamanho

# draft
app_back = Voltar

# draft
app_back_description = Ir para o local anterior

# draft
app_cache_key_written = O Skwir gravou um pequeno arquivo oculto em { $drive }: a chave que protege as pré-visualizações que ele guarda dela

# draft
app_cancel_in = Cancelar o que roda em uma pasta

# draft
app_cancel_in_description = Cancelar as operações em andamento ou em espera que tocam uma pasta ou o que ela contém; o que fizeram permanece feito, e pode ser desfeito

# draft
app_commands = Listar comandos

# draft
app_commands_description = Devolver cada comando registrado com seu esquema de argumentos

# draft
app_copy = Copiar para…

# draft
app_copy_description = Copiar a seleção, ou os itens dados, para uma pasta (plano); on_conflict diz o que acontece com um nome em uso lá

# draft
app_delete = Excluir definitivamente

# draft
app_delete_description = Excluir a seleção, ou os itens dados, sem a Lixeira (plano, irreversível)

# draft
app_delete_title = excluir definitivamente

# draft
app_destination_path = o destino deve ser um caminho

# draft
app_entries = Listar itens

# draft
app_entries_description = O que um painel mostra, em sua ordem (ordenado, filtrado, com as pastas abertas no lugar), ou com `location` o que uma pasta contém, listado sem mostrá-la: o id, o nome, o caminho, o tipo, o tamanho e o horário de modificação de cada item (segundos desde 1970), e se está selecionado; a partir de `offset`, no máximo `limit`. `complete: false`: a listagem ainda estava chegando, pergunte de novo. `index`, quando presente: um índice deu a resposta (`by` diz qual; `proof` até onde está provado: `live`, os arquivos como estão, `checked`, comparado com suas pastas em `at`, ou `as_of`, a partir de `at`, então um arquivo criado, renomeado ou removido desde então não está nele; `at` em segundos desde 1970; `nearest`, quando presente: uma pesquisa semântica examinou só essa quantidade dos arquivos que seu índice classifica como mais próximos, e outros além deles podem corresponder, que uma pesquisa em uma pasta menor ou com outras palavras encontra; com `gone: true`, seu índice desapareceu enquanto mais arquivos lhe eram pedidos (desativado, ou a pasta deixou de ser indexada), e uma pesquisa os encontra quando ele voltar a responder). `as_of`, quando presente: a resposta é de um índice a partir de sua última atualização (`by` diz qual, `updated` quando, em segundos desde 1970). `excluded`, quando presente: quantos arquivos e pastas abaixo da raiz a pesquisa deixou de fora (as pastas omitidas em Configurações › Exclusões, caches, lixeira, pastas de rede); `excluded:yes` na pesquisa também percorre essas pastas

# draft
app_expand = Expandir pasta

# draft
app_expand_description = Abrir pastas no lugar sob a mostrada, como a visualização em árvore as desenha, ou fechá-las

# draft
app_filter = Filtrar

# draft
app_filter_description = Mostrar só os itens que `text` mantém: como o leitor do filtro o lê (o plugin de consulta: palavras encontram nomes, termos que a listagem consegue decidir como kind:image, ext:pdf ou size>1M valem para arquivos, uma pasta aparecendo quando uma pesquisa nela encontra um), senão os cujo nome o contém (maiúsculas ignoradas a menos que tenha uma); sem `text`, todos. Seus termos que valem para arquivos são a lente do painel, mantida enquanto ele mostra outros locais até ser tirada; suas palavras acompanham o local

# draft
app_folders_choose = Mostrar em Pastas

# draft
app_folders_choose_description = Mostrar ou ocultar uma raiz do painel Pastas: o Início, uma unidade ou um servidor

# draft
app_folders_hide = Ocultar de Pastas

# draft
app_folders_hide_description = Parar de mostrar as raízes selecionadas no painel Pastas

# draft
app_folders_reveal = Mostrar no painel Pastas

# draft
app_folders_reveal_description = Abrir a árvore do painel Pastas até uma pasta e selecioná-la

# draft
app_folders_shows_roots = o painel Pastas mostra só suas raízes

# draft
app_forward = Avançar

# draft
app_forward_description = Voltar ao local de onde Voltar veio

# draft
app_group = Agrupar

# draft
app_group_as_sorted = Agrupar como a ordenação

# draft
app_group_by = Agrupar por { $key }

# draft
app_group_by_way = Agrupar por { $key }, { $way }

# draft
app_group_description = Agrupar os itens de um painel sob cabeçalhos (ADR-130): por `by` (none, same_as_sort: pela chave da ordenação em sua direção, ou uma chave como `sort` aceita: name, kind, type, extension, size, modified, created, accessed, deleted, rating, tags, owner, folder; taken, dimensions, duration, lidos dos arquivos sob demanda), na direção `ascending` (uma chave começa na sua própria: palavras de A a Z, o maior, o mais novo, o mais bem avaliado primeiro; a mesma chave de novo a inverte). Dentro de cada grupo, as pastas vêm primeiro enquanto vêm em todo lugar, depois a ordenação decide

# draft
app_group_fold = Recolher o grupo

# draft
app_group_fold_description = Recolher ou abrir os grupos de um painel (ADR-131): o grupo `group` (contado a partir do primeiro cabeçalho, de 0; o do cursor quando omitido) como `mode` diz: toggle, fold, unfold, fold_others (todos os grupos menos ele), unfold_all. Os itens de um grupo recolhido saem do que o painel mostra (não desenhados, pulados pelas teclas, fora de Selecionar tudo e do que os comandos atingem), seu cabeçalho mantido com sua contagem; os recolhimentos são mantidos enquanto o painel agrupa pelo mesmo critério, e só valem sob uma visualização que desenha os cabeçalhos dos grupos (a lista, a árvore, a grade): sob qualquer outra, todo arquivo continua mostrado

# draft
app_group_fold_others = Recolher os outros grupos

# draft
app_group_fold_toggle = Recolher ou desdobrar o grupo

# draft
app_group_none = Não agrupar

# draft
app_group_title = mudar grupo ({ $group })

# draft
app_group_unfold_all = Desdobrar todos os grupos

# draft
app_history = Histórico de desfazer

# draft
app_history_description = Devolver as ações que Desfazer pode desfazer, das mais novas primeiro (ADR-079, 13). Cada uma dá seu `entry` (o que desfazer e refazer recebem como `entry`), seu `title`, `at`: quando foi aplicada (segundos desde 1970, UTC), seu `state` (running, waiting, done ou undone), `can`: o que seu Desfazer, ou o Refazer de uma ação desfeita, pode fazer agora (`now`; `once_ended`, enquanto roda ou espera; `after`, depois que a ação que ele nomeia for desfeita ou refeita primeiro; `going`, enquanto está sendo desfeita ou refeita; `never`), e `with`: os itens que um desfazer dado `with_after` leva consigo

# draft
app_hydrate = Carregar metadados

# draft
app_hydrate_description = Pedir metadados para itens (as visualizações chamam isto para as linhas visíveis)

# draft
app_in_no_folder = { $path } não está em nenhuma pasta

# draft
app_keep = Adicionar à barra lateral

# draft
app_keep_cannot = este local não pode ser mantido na barra lateral

# draft
app_keep_description = Manter o que o painel mostra na barra lateral, como ele mostra (ADR-109): uma pasta como marcador, uma pesquisa como pesquisa salva, qualquer coisa mostrada filtrada como local salvo com seu filtro

# draft
app_keep_nothing = o painel não mostra nada para manter

# draft
app_link = Criar link para…

# draft
app_link_description = Criar um link em uma pasta para cada um da seleção, ou dos itens dados, sob seu nome (plano); on_conflict diz o que acontece com um nome em uso lá

# draft
app_mkdir = Nova pasta

# draft
app_mkdir_description = Criar uma pasta na pasta dada em `in`, ou na que o painel mostra (plano)

# draft
app_move = Mover para…

# draft
app_move_description = Mover a seleção, ou os itens dados, para uma pasta (plano); on_conflict diz o que acontece com um nome em uso lá

# draft
app_navigate = Ir para o local

# draft
app_navigate_description = Abrir um caminho ou local em um painel, um item dele selecionado depois de listado quando `select` nomeia um, senão, subido até ele, o por onde a volta desce passa; `in_place` o coloca no lugar da etapa que o painel mostra, sem etapa própria; `as_kept` o mostra como um local salvo é mantido, filtrado só por `filter`, a lente do painel de fora (ADR-109)

# draft
app_new_file = Novo arquivo

# draft
app_new_file_description = Criar um arquivo vazio na pasta dada em `in`, ou na que o painel mostra (plano); um nome terminado em / cria uma pasta

# draft
app_new_file_title = novo arquivo { $name }

# draft
app_new_folder_title = nova pasta { $name }

# draft
app_no_directory = o painel não está mostrando uma pasta

# draft
app_no_pane = não existe esse painel

# draft
app_no_pane_numbered = não existe o painel { $pane }

# draft
app_no_provider = nenhum provedor para o esquema `{ $scheme }`

# draft
app_no_work_dir = selecione algo, ou abra uma pasta

# draft
app_notes_read = Ler

# draft
app_notes_read_all = Ele guarda todas as anotações de um arquivo.

# draft
app_notes_read_limits = O que ele não consegue guardar: { $limits }.

# draft
app_notes_read_merged = Ler, o que ele guarda é mostrado mesclado com as anotações dos outros lugares.

# draft
app_notes_write = Escrever

# draft
app_notes_write_attributes = Nunca; só onde um arquivo já tem anotações aqui; ou para todo arquivo editado.

# draft
app_notes_write_renames = Nunca; ou, onde o nome de um arquivo já contém etiquetas, renomear o arquivo conforme uma edição as muda.

# draft
app_notes_write_when = Nunca; só onde um arquivo já tem anotações aqui; também onde o volume dele não guarda atributos; ou ao lado de todo arquivo editado, em um arquivo que as ferramentas de sincronização levam junto.

# draft
app_nothing_taken_out = nada é tirado daqui: Mover para a Lixeira exclui

# draft
app_nothing_to_redo = nada para refazer

# draft
app_nothing_to_retry = nada para tentar de novo

# draft
app_nothing_to_undo = nada para desfazer

# draft
app_orders_unreadable = { $key } no arquivo de dados não contém uma lista: conserte-o, ou retire-o, para lembrar uma ordem

# draft
app_pane_went_elsewhere = o painel foi para outro lugar

# draft
app_passphrase = Frase secreta

# draft
app_password = Senha

# draft
app_plan_agents_off = uma etapa `{ $kind }` é só do usuário: ele pode deixar que agentes a peçam com { $setting }, nas Configurações do Skwir

# draft
app_plan_diff = Pré-visualizar plano

# draft
app_plan_diff_description = Simular um plano e devolver o que cada etapa faria

# draft
app_redo = Refazer

# draft
app_redo_description = Refazer o plano desfeito mais recentemente, ou a entrada do histórico desfeita nomeada quando nada desfeito depois dela tocou o que ela fez; perguntado de fora da janela, diz o que aplicou de novo; da janela, responde o id pelo qual sua execução corre (runs), como Desfazer faz

# draft
app_refresh = Atualizar

# draft
app_refresh_description = Listar de novo o local do painel

# draft
app_relative_nowhere = { $path } é relativo, e nenhuma pasta é mostrada para ele estar nela

# draft
app_remember_order = Lembrar a ordem desta pasta

# draft
app_remember_order_description = Lembrar como a pasta que um painel mostra é ordenada, agrupada e disposta (pastas primeiro, onde ficam os arquivos ocultos; ADR-132), e a visualização em que é mostrada (`view`: list ou grid), ou esquecê-lo (`on`; alternado quando omitido): uma pasta que lembra é mostrada assim em todo painel das janelas do usuário (lembrada em uma janela que responde ao diálogo de outro programa, ela é mostrada assim em todo painel dessas janelas: o que os diálogos lembram é mantido à parte, ADR-145), uma mudança de sua ordenação, grupos, disposição ou visualização feita lá muda o que ela lembra, a ordem e a visualização próprias do painel postas de lado enquanto ele a mostra e de volta assim que mostra outra; esquecida, as próprias do painel voltam. Sua visualização é mostrada só enquanto o painel mostra uma visualização que uma pasta pode lembrar, nunca no lugar das colunas ou da árvore; cada coluna das colunas está na ordem de sua própria pasta. Qualquer local menos uma pesquisa, cujos termos são o que ela é (a Lixeira, o local de uma etiqueta); se os arquivos ocultos são mostrados continua sendo do painel; uma pasta lembrada antes de guardar sua disposição toma as configurações do usuário (as próprias dos diálogos nas deles)

# draft
app_rename = Renomear

# draft
app_rename_description = Renomear o item selecionado, ou o dado (plano)

# draft
app_rename_fixed = { $name } não pode ser renomeado

# draft
app_rename_one = renomear precisa de exatamente um item

# draft
app_rename_title = renomear para { $name }

# draft
app_retry = Tentar de novo

# draft
app_retry_description = Executar de novo o que um plano parado por um erro deixou, o último parado a menos que se diga qual; o que ele aplica é desfeito com esse plano; perguntado de fora da janela, diz o que aplicou

# draft
app_room_detail = { $title }: uma unidade, sobretudo um compartilhamento de rede, pode dizer que tem menos espaço do que tem. Copiar mesmo assim, ou cancelar e liberar espaço.

# draft
app_running = Operações em andamento

# draft
app_running_description = Devolver as operações em andamento, na ordem em que começaram: o título, as etapas concluídas, os bytes feitos e o total quando conhecido (planned), a velocidade em bytes por segundo e o tempo restante em segundos enquanto podem ser ditos, e os arquivos que um servidor ainda recebe (ADR-113)

# draft
app_search_order = a ordem de uma pesquisa não é lembrada: seus termos são o que ela é

# draft
app_select = Selecionar

# draft
app_select_all = Selecionar tudo

# draft
app_select_all_description = Selecionar cada item

# draft
app_select_description = Selecionar itens por id ou nome

# draft
app_select_invert = Inverter seleção

# draft
app_select_invert_description = Selecionar o que é mostrado e não está selecionado, e desselecionar o resto

# draft
app_select_no_entry = nenhum item chamado `{ $name }`

# draft
app_select_none = Limpar seleção

# draft
app_select_none_description = Desselecionar tudo

# draft
app_select_not_shown = `{ $name }` não é mostrado: oculto, ou omitido pelo filtro

# draft
app_select_range_target = um intervalo precisa de um id de destino

# draft
app_select_sweep = Selecionar conforme o cursor se move

# draft
app_select_sweep_description = Manter um intervalo a partir do cursor: mover seleciona, ou com `unset` desseleciona, o que está entre

# draft
app_select_sweep_end = Parar de selecionar conforme o cursor se move

# draft
app_select_sweep_end_description = Encerrar o intervalo mantido a partir do cursor, mantendo o que ele cobre

# draft
app_select_sweep_unset = Desselecionar conforme o cursor se move

# draft
app_set_access = Mudar acesso

# draft
app_set_access_describe = Dizer o que um modo faz

# draft
app_set_access_describe_description = Dizer em palavras o que `mode` (como o chmod aceita) faz de itens cujo modo é `current` (todos compartilhando-o, um número; senão o que cada cláusula faz a cada um), `folders` ou `files` quando todos são um (senão ambos, ditos à parte onde diferem); um erro para o que não é um modo, como `set_access` o recusa

# draft
app_set_access_description = Mudar quem pode ler, escrever e executar a seleção, ou os itens dados: `mode` como o chmod aceita, `group` por número, `inside` para o que as pastas contêm (plano). O que um link leva muda; o dono nunca

# draft
app_show_companions = Mostrar arquivos ocultos e companheiros

# draft
app_show_companions_description = Mostrar arquivos ocultos no painel, e ativar Mostrar arquivos companheiros (`core.show_companions`): os arquivos que guardam as anotações de outro arquivo ao lado dele, em toda pasta

# draft
app_show_in_folder = Mostrar na pasta

# draft
app_show_in_folder_description = Abrir a pasta em que o arquivo selecionado está, o arquivo selecionado: de uma pesquisa, de uma etiqueta, da Prateleira, onde arquivos de muitas pastas são listados

# draft
app_show_in_folder_one = selecione um arquivo para mostrar em sua pasta

# draft
app_shows_nothing = o painel não mostra nada

# draft
app_sort = Ordenar

# draft
app_sort_ascending = Ordenar em ordem crescente

# draft
app_sort_by = Ordenar por { $key }

# draft
app_sort_by_way = Ordenar por { $key }, { $way }

# draft
app_sort_descending = Ordenar em ordem decrescente

# draft
app_sort_description = Definir a chave de ordenação, a direção e a visibilidade de arquivos ocultos de um painel, se as pastas vêm primeiro (`folders_first`) e onde ficam os itens ocultos (`hidden_place`: entre os demais, primeiro ou por último, entre as pastas e entre os arquivos enquanto as pastas vêm primeiro). Essas duas são o que a pasta mostrada lembra, se ela lembra sua ordem (ADR-132); senão as próprias de um diálogo em uma janela que responde ao diálogo de outro programa, senão as configurações do usuário em todas as suas janelas, que uma chamada de agente pede ao usuário primeiro

# draft
app_take_out = Tirar daqui

# draft
app_take_out_description = Tirar a seleção de um local que lista arquivos guardados em outro lugar, como ele diz (o de uma etiqueta tira a etiqueta deles, o da Prateleira os desabriga dela): os arquivos ficam onde estão. O que a tecla Delete faz lá

# draft
app_take_out_not_in_dialogs = { $action } não é feito em uma janela que responde ao diálogo de outro programa

# draft
app_toast_redo = Refazer

# draft
app_toast_undo = Desfazer

# draft
app_toggle_hidden = Alternar arquivos ocultos

# draft
app_toggle_hidden_description = Mostrar ou ocultar itens com ponto no início

# draft
app_trash = Mover para a Lixeira

# draft
app_trash_description = Mover a seleção, ou os itens dados, para a Lixeira (plano)

# draft
app_trash_none_kept = { $count ->
        [1] Está em uma pasta de rede, que não tem Lixeira
       *[other] Estão em pastas de rede, que não têm Lixeira
    }

# draft
app_trash_others_kept = { $count ->
        [1] Está em uma pasta de rede, que não tem Lixeira
       *[other] Estão em pastas de rede, que não têm Lixeira
    }; { $kept ->
        [1] o outro item vai para a Lixeira
       *[other] os outros { $kept } itens vão para a Lixeira
    }

# draft
app_trash_title = mover para a Lixeira

# draft
app_undo = Desfazer

# draft
app_undo_description = Desfazer o plano mais recente, ou o plano ou a entrada do histórico nomeada quando nada pedido depois dela tocou o que ela fez (with_after, com uma entrada: com as entradas depois dela que tocaram, das mais novas primeiro); perguntado de fora da janela, diz o que desfez, pelos títulos das entradas do histórico; da janela, responde os ids pelos quais suas execuções correm (runs), para a janela seguir só as próprias execuções

# draft
app_undo_plan_or_entry = nomeie um plano ou uma entrada, não ambos

# draft
app_undo_with_after = with_after desfaz uma entrada com o que veio depois dela: nomeie a entrada

# draft
app_up = Pasta superior

# draft
app_up_description = Ir para a pasta que contém a mostrada, ou para o local antes dela em sua trilha (a categoria de uma etiqueta, a pasta em que uma pesquisa olha), e selecionar lá a que acabou de ser deixada

# draft
clash_taken = { $name } já está lá

# draft
command_from_elsewhere = `{ $command }` só é pedido ao Skwir pelo sistema: nenhum agente ou script o executa

# draft
command_invalid_args = argumentos inválidos para `{ $command }`: { $reason }

# draft
command_nothing_selected = nada selecionado

# draft
command_nothing_to_paste = nada para colar

# draft
command_panicked = { $command } parou por uma falha própria (o log diz onde)

# draft
command_unknown = comando desconhecido `{ $command }`

# draft
command_with_args = { $title } ({ $args })

# draft
convert_loss_cover = A imagem de capa foi omitida: o formato não guarda nenhuma.

# draft
convert_loss_depth = Suas cores foram reduzidas a 8 bits por amostra: o formato não guarda mais que isso.

# draft
convert_loss_exif = A data, a câmera e outros detalhes foram deixados de fora: o formato não guarda nenhum.

# draft
convert_loss_frames = Só o primeiro quadro foi mantido: a cópia não é animada.

# draft
convert_loss_profile = O perfil de cor foi deixado de fora: o formato não guarda nenhum.

# draft
convert_loss_profile_unfit = O perfil de cor foi deixado de fora: ele não servia para as cores em que a cópia é gravada.

# draft
convert_loss_subtitles = As legendas foram omitidas.

# draft
convert_loss_tracks = Só a primeira faixa de som foi mantida: o formato guarda uma.

# draft
convert_loss_transparency = As partes transparentes foram postas sobre branco: o formato não guarda transparência.

# draft
convert_loss_xmp = Os detalhes XMP foram deixados de fora: o formato não guarda nenhum.

# draft
convert_loss_xmp_location = Os detalhes XMP foram deixados de fora com a localização, que eles também continham.

# draft
encrypted_forget_previews = Esquecer as pré-visualizações de uma unidade criptografada

# draft
encrypted_forget_previews_description = Excluir as miniaturas e pré-visualizações que o Skwir guarda de uma unidade ou cofre criptografado que esteja aberto, e a chave que as protege, na unidade ou no chaveiro

# draft
encrypted_forget_previews_locked = Esta unidade está bloqueada ou não conectada

# draft
encrypted_forget_previews_menu = Esquecer pré-visualizações em cache

# draft
encrypted_previews_as_in_settings = Como nas configurações

# draft
encrypted_previews_choice = Pré-visualizações em cache

# draft
encrypted_previews_command = Escolher como as pré-visualizações de uma unidade criptografada são guardadas

# draft
encrypted_previews_command_description = Guardar as miniaturas e pré-visualizações de uma unidade ou cofre criptografado de forma diferente do que a configuração diz, ou de novo como ela diz

# draft
encrypted_previews_drive = Chave na unidade

# draft
encrypted_previews_forgotten = As pré-visualizações guardadas de { $drive } foram esquecidas

# draft
encrypted_previews_keyring = Chave no meu chaveiro

# draft
encrypted_previews_left_readable = As miniaturas de { $drive } e os nomes dos seus arquivos agora podem ser lidos neste computador enquanto a unidade estiver bloqueada

# draft
encrypted_previews_left_readable_unnamed = As miniaturas desta unidade e os nomes dos seus arquivos agora podem ser lidos neste computador enquanto ela estiver bloqueada

# draft
encrypted_previews_memory = Não guardadas

# draft
encrypted_previews_not_forgotten = As pré-visualizações guardadas de { $drive } não foram esquecidas: { $error }

# draft
encrypted_previews_not_saved = A forma de guardar as pré-visualizações desta unidade não foi salva: { $error }

# draft
encrypted_previews_not_yet = Proteger as pré-visualizações de unidades criptografadas ainda não está disponível em { $system }

# draft
encrypted_previews_open = Não protegidas

# draft
encrypted_previews_submenu = Pré-visualizações em cache

# draft
entry_kept_elsewhere = { $count ->
        [one] { $count } arquivo tem nomes em outro lugar: o disco mantém seus { $size }
       *[other] { $count } arquivos têm nomes em outro lugar: o disco mantém seus { $size }
    }

# draft
exclusions_agent_exposes = um agente não pode tornar pastas privadas legíveis ({ $folders }): só você pode, em Configurações, Exclusões

# draft
exclusions_agent_shell = um agente não pode mudar se as variáveis do shell de login são lidas: uma pasta privada que só elas nomeiam deixaria de ser privada. Só você pode, em Configurações, Privacidade

# draft
exclusions_bad_glob = { $pattern }: { $error }

# draft
exclusions_bad_names = names é files, folders ou both, não { $names }

# draft
exclusions_bad_regex = regex: { $error }

# draft
exclusions_bad_variable = { $pattern }: uma variável é $NAME, ${"{"}NAME{"}"} ou ${"{"}NAME:-o que a substitui quando não definida{"}"}

# draft
exclusions_beside_files = { $pattern }: beside junto a um arquivo vai com pastas, não com arquivos

# draft
exclusions_beside_name = { $sibling }: beside nomeia um arquivo ou uma pasta, não um caminho

# draft
exclusions_beside_path = { $pattern }: junto a um arquivo, a pasta é um nome (target), não um caminho

# draft
exclusions_builtin_id = skwir. nomeia as pastas do próprio Skwir; dê à sua um nome sem ponto

# draft
exclusions_categories = Categorias de exclusão

# draft
exclusions_categories_description = O que mudou das categorias de exclusão do Skwir (um papel desmarcado: searches, agents, index), e das suas (um nome)

# draft
exclusions_categories_table = as categorias de pastas são uma tabela, por id

# draft
exclusions_category_name = uma categoria sua precisa de um nome

# draft
exclusions_category_not_table = uma categoria é uma tabela

# draft
exclusions_empty = uma pasta precisa de um nome ou um caminho

# draft
exclusions_entries = Exclusões

# draft
exclusions_entries_description = O que mudou das exclusões do Skwir (um papel desmarcado, uma categoria), e das suas: um padrão (um nome, um caminho, um glob ou regex:…, de arquivos, pastas ou ambos, com beside), ou holding (um arquivo que uma pasta contém), o que é, sua categoria, e os papéis dos quais é excluída

# draft
exclusions_entries_table = as exclusões são uma tabela, por id

# draft
exclusions_entry_not_table = uma entrada é uma tabela

# draft
exclusions_holding_alone = beside e names vão com um padrão, não com holding

# draft
exclusions_holding_name = holding é o nome de um arquivo que uma pasta contém

# draft
exclusions_id_dot = um id seu não tem ponto: esses são do Skwir e de seus plugins

# draft
exclusions_legacy_folders = Pastas privadas (antes das exclusões)

# draft
exclusions_legacy_folders_description = as pastas privadas da 0.3.1, lidas como exclusões mantidas longe de agentes

# draft
exclusions_legacy_marker = Pastas marcadas como privadas (antes das exclusões)

# draft
exclusions_legacy_marker_description = o interruptor da 0.3.1 para .private, lido como a exclusão que contém um .private

# draft
exclusions_names_nothing = pattern ou holding diz o que nomeia

# draft
exclusions_no_category = nenhuma categoria { $category }

# draft
exclusions_no_field = nenhum campo { $key }

# draft
exclusions_no_id = um id é necessário

# draft
exclusions_not_switch = { $key }: true ou false

# draft
exclusions_path_starts = { $pattern }: um caminho começa com ~, uma variável ($CARGO_HOME) ou é inteiro ({ $whole })

# draft
exclusions_pattern_or_holding = um padrão ou um arquivo que ela contém, não ambos

# draft
exclusions_ref_any_depth = Em qualquer profundidade abaixo de

# draft
exclusions_ref_beside = Só ao lado de

# draft
exclusions_ref_beside_note = Um nome ou o padrão de um nome, nunca um caminho.

# draft
exclusions_ref_by_name = Por nome, em qualquer lugar

# draft
exclusions_ref_by_path = Por caminho

# draft
exclusions_ref_cache_mark = A marca própria de um cache (assinada)

# draft
exclusions_ref_either = Qualquer um

# draft
exclusions_ref_file_held = Um arquivo que ela contém

# draft
exclusions_ref_from_home = Uma, a partir da sua pasta pessoal

# draft
exclusions_ref_from_root = Uma, a partir da raiz

# draft
exclusions_ref_from_variable = A partir de uma variável

# draft
exclusions_ref_holding = Contendo

# draft
exclusions_ref_holding_named = Qualquer pasta que contenha um arquivo com esse nome

# draft
exclusions_ref_holding_note = O nome de um arquivo: a pasta que o contém é excluída, onde quer que esteja.

# draft
exclusions_ref_like_beside = Só ao lado de um com nome assim

# draft
exclusions_ref_name_beside = Um nome ao lado dela

# draft
exclusions_ref_named_like = Qualquer um com nome assim

# draft
exclusions_ref_one = Um caractere

# draft
exclusions_ref_one_of = Um destes

# draft
exclusions_ref_path_like = Aquelas cujo caminho é assim

# draft
exclusions_ref_path_note = Um caminho começa em ~, uma variável ou uma raiz ({ $whole }); qualquer outra coisa é um nome.

# draft
exclusions_ref_pattern = Nome ou caminho

# draft
exclusions_ref_regex = Uma expressão regular, ~ para a pasta pessoal

# draft
exclusions_ref_regex_note = Depois de regex:, sobre o caminho escrito com ~ para sua pasta pessoal.

# draft
exclusions_ref_signs = Sinais de um nome ou um caminho

# draft
exclusions_ref_so_named = Qualquer um com esse nome

# draft
exclusions_ref_so_named_beside = Só onde um arquivo ou pasta com esse nome está ao lado dela

# draft
exclusions_ref_star = Quaisquer caracteres, dentro de um nome

# draft
exclusions_ref_stars = Quaisquer pastas, em um caminho

# draft
exclusions_ref_starts_so = Qualquer um cujo nome começa assim

# draft
exclusions_ref_variable_unset = A partir de uma variável, ou o que a substitui quando não definida

# draft
exclusions_ref_whole_path = Sobre o caminho inteiro

# draft
exclusions_refused = { $at }: { $why }

# draft
exclusions_said_beside = { $what } ao lado de um { $sibling }

# draft
exclusions_said_holding = qualquer pasta que contenha um { $file }

# draft
exclusions_said_kernel = onde os sistemas de arquivos do próprio kernel são montados: proc, sysfs, cgroup e semelhantes

# draft
exclusions_said_like = { $names ->
        [files] qualquer arquivo
        [folders] qualquer pasta
       *[both] qualquer arquivo ou pasta
    } cujo nome é assim { $pattern }

# draft
exclusions_said_like_beside = { $names ->
        [files] qualquer arquivo
        [folders] qualquer pasta
       *[both] qualquer arquivo ou pasta
    } cujo nome é assim { $pattern } ao lado de um { $sibling }

# draft
exclusions_said_matching = { $names ->
        [files] os arquivos
        [folders] as pastas
       *[both] os arquivos e as pastas
    } que correspondem a { $pattern }

# draft
exclusions_said_name = { $names ->
        [files] qualquer arquivo
        [folders] qualquer pasta
       *[both] qualquer arquivo ou pasta
    } chamado { $pattern }

# draft
exclusions_said_name_beside = { $names ->
        [files] qualquer arquivo
        [folders] qualquer pasta
       *[both] qualquer arquivo ou pasta
    } chamado { $pattern } ao lado de um { $sibling }

# draft
exclusions_said_now = { $pattern }, agora { $path }

# draft
exclusions_said_path_like = { $names ->
        [files] os arquivos
        [folders] as pastas
       *[both] os arquivos e as pastas
    } como { $pattern }

# draft
exclusions_said_unset = { $pattern }, enquanto { $variables } não está definida: nenhuma

# draft
exclusions_shell_variables = Ler as variáveis do seu shell

# draft
exclusions_shell_variables_description = Ler variáveis como CARGO_HOME também do seu shell de login, onde um caminho começa por uma.

# draft
exclusions_shell_variables_description_more = Um Skwir iniciado pela sua área de trabalho não vê o que .zshrc ou config.fish exportam. O shell é consultado em segundo plano assim que seus arquivos mudam, e só as variáveis que esses caminhos nomeiam são guardadas.

# draft
exclusions_unreadable = { $count ->
        [1] Uma exclusão não pode ser lida, então ela não se aplica: { $first }
       *[other] { $count } exclusões não podem ser lidas, então elas não se aplicam. A primeira: { $first }
    }

# draft
exclusions_what_also = { $what } (outra da sua lista)

# draft
exclusions_what_before = { $what } (onde estava antes de se mudar)

# draft
exclusions_what_cache_home = Sua pasta de cache (XDG_CACHE_HOME)

# draft
exclusions_what_legacy = Privada (da lista da 0.3.1)

# draft
exec_being_redone = { $title } já está sendo refeita

# draft
exec_being_undone = { $title } já está sendo desfeita

# draft
exec_cannot_be_undone = { $title } não pode ser desfeita

# draft
exec_chain_cancelled = { $title } foi cancelada

# draft
exec_chain_did_not_run = { $title } não rodou

# draft
exec_chain_stopped = { $title } parou: { $error }

# draft
exec_gone_from_history_redo = essa ação não está mais no histórico: nada para refazer

# draft
exec_gone_from_history_undo = essa ação não está mais no histórico: nada para desfazer

# draft
exec_not_undone = { $title } não foi desfeita: { $why }

# draft
exec_not_undone_nothing = { $title } não está desfeita: nada para refazer

# draft
exec_nothing_to_redo = nada para refazer

# draft
exec_nothing_to_undo = nada para desfazer

# draft
exec_redo = refazer

# draft
exec_redo_held = { $title } não pode ser refeita sozinha: { $other }, desfeita depois dela, tocou no que ela fez; refaça aquela primeiro

# draft
exec_redo_held_for_good = { $title } não pode ser refeita: { $other }, desfeita depois dela, tocou no que ela fez e não pode ser refeita

# draft
exec_that_not_undone = essa ação não foi desfeita: { $why }

# draft
exec_under_way = { $count ->
        [1] { $actions } está em andamento lá
       *[other] { $actions } estão em andamento lá
    }

# draft
exec_under_way_title = { $title }

# draft
exec_undo = desfazer

# draft
exec_undo_held = { $title } não pode ser desfeita sozinha: { $other }, pedida depois dela, tocou no que ela fez; desfaça aquela primeiro

# draft
exec_undo_held_for_good = { $title } não pode ser desfeita: { $other }, pedida depois dela, tocou no que ela fez e não pode ser desfeita

# draft
exec_undo_held_running = { $title } não pode ser desfeita sozinha: { $other }, pedida depois dela e rodando agora, está mudando o que ela fez; desfaça aquela primeiro

# draft
exec_undo_held_waiting = { $title } não pode ser desfeita sozinha: { $other }, pedida depois dela e esperando para rodar, vai mudar o que ela fez; desfaça aquela primeiro

# draft
exec_undone_already = { $title } já está desfeita

# draft
fields_matched_at = { $kind ->
        [page] Página { $part }
        [slide] Slide { $part }
        [section] Seção { $part }
        [chapter] Capítulo { $part }
        [sheet] Planilha { $part }
       *[other] Parte { $part }
    }

# draft
fields_matched_at_more = { $kind ->
        [page] Página { $part } · mais { $more }
        [slide] Slide { $part } · mais { $more }
        [section] Seção { $part } · mais { $more }
        [chapter] Capítulo { $part } · mais { $more }
        [sheet] Planilha { $part } · mais { $more }
       *[other] Parte { $part } · mais { $more }
    }

# draft
fields_matched_in = { $name }

# draft
fields_matched_in_more = { $name } · mais { $more }

# draft
folders_not_private = { $path } não é só do usuário

# draft
form_needed = { $field } é necessário

# draft
form_one_of_choices = { $field } é uma de suas escolhas

# draft
form_whole_number = { $field } é um número inteiro de { $min } a { $max }

# draft
fs_folder_gone = Esta pasta foi excluída ou não está mais disponível.

# draft
fs_folder_trashed = Esta pasta foi movida para a Lixeira.

# draft
fs_not_a_path = não é um caminho: { $location }

# draft
fs_not_regular = não é um arquivo comum

# draft
fs_server_no_xattrs = este servidor não guarda atributos estendidos

# draft
fs_size_bytes = { $n } B

# draft
fs_size_gb = { $n } GB

# draft
fs_size_gib = { $n } GiB

# draft
fs_size_kb = { $n } kB

# draft
fs_size_kib = { $n } KiB

# draft
fs_size_mb = { $n } MB

# draft
fs_size_mib = { $n } MiB

# draft
fs_size_pb = { $n } PB

# draft
fs_size_pib = { $n } PiB

# draft
fs_size_tb = { $n } TB

# draft
fs_size_tib = { $n } TiB

# draft
fs_sync_not_yet = Gravar diretamente em uma unidade ainda não está disponível em { $system }

# draft
fs_system_no_hidden = { $system } não guarda marca de oculto

# draft
fs_system_no_xattrs = { $system } não guarda atributos estendidos

# draft
fs_taken = ele está sendo movido ou removido

# draft
fs_too_large = arquivo grande demais

# draft
fs_volume_no_hidden = seu volume não guarda marca de oculto

# draft
inspection_mesh_colours = a malha tem { $colours ->
        [one] { $colours } cor
       *[other] { $colours } cores
    } para { $positions ->
        [one] { $positions } posição
       *[other] { $positions } posições
    }

# draft
inspection_mesh_empty = a malha não tem triângulos

# draft
inspection_mesh_index = o índice { $index } da malha não nomeia nenhuma posição (ela tem { $count })

# draft
inspection_mesh_infinite = a malha tem uma posição que não é finita

# draft
inspection_mesh_partial = os índices da malha não formam triângulos inteiros

# draft
inspection_notices = { $before } · { $after }

# draft
io_bad_name = o nome é longo demais, ou não é permitido lá

# draft
io_busy = está em uso

# draft
io_denied = permissão negada

# draft
io_full = a unidade está cheia

# draft
io_gone = não está mais lá

# draft
io_is_folder = é uma pasta

# draft
io_not_empty = a pasta não está vazia

# draft
io_not_folder = uma parte de seu caminho não é uma pasta

# draft
io_quota = a cota do disco acabou

# draft
io_read_only = a unidade é somente leitura

# draft
io_share_gone = o compartilhamento de rede sumiu

# draft
io_taken = algo com esse nome já está lá

# draft
io_timed_out = a unidade não respondeu a tempo

# draft
io_too_large = o arquivo é grande demais para essa unidade

# draft
keymap_add_shortcut = Adicionar atalho

# draft
keymap_args = Argumentos

# draft
keymap_args_description = Os argumentos do comando, como um objeto JSON

# draft
keymap_args_not_json = os argumentos de { $keys } não são JSON: { $error }

# draft
keymap_args_object = os argumentos de { $keys } são um objeto: { $example }

# draft
keymap_command = Comando

# draft
keymap_command_description = O que as teclas rodam, pelo nome como os comandos da paleta são registrados: mkdir, ui.jump, tab.new. Vazio libera as teclas

# draft
keymap_keys = Teclas

# draft
keymap_keys_description = Uma tecla com seus modificadores, ou várias uma após outra: ctrl-shift-n, g h, shift-g

# draft
keymap_needs_keys = um atalho precisa de suas teclas

# draft
keymap_no_key = { $stroke } não nomeia nenhuma tecla: escreva ctrl-- para Ctrl e a tecla de menos

# draft
keymap_no_modifier = { $modifier } em { $stroke } não é um modificador: use ctrl, alt, shift ou super

# draft
keymap_refused = { $keys }: { $error }

# draft
keymap_shortcuts = Seus atalhos

# draft
keymap_shortcuts_description = Teclas que você define, sobre as que o Skwir e seus plugins definem.

# draft
keymap_shortcuts_description_more = Deixe o comando vazio para liberar uma tecla.

# draft
keymap_unknown_command = { $keys } roda { $command }, que não é o nome de nenhum comando (o plugin dele está ativado?)

# draft
keymap_where = Onde

# draft
keymap_where_description = Onde as teclas funcionam: vazio para qualquer lugar, pane para a lista de arquivos, com condições como selection, single, dir, file, folder

# draft
locked_place_locked = { $volume } está bloqueado ou não conectado

# draft
locked_place_title = Uma pasta em { $volume }

# draft
locked_place_unlock = Desbloquear { $volume }

# draft
name_quote_close = ”

# draft
name_quote_open = “

# draft
notes_agree = fazer as anotações de { $name } concordarem

# draft
notes_agree_command = Fazer as anotações concordarem

# draft
notes_agree_description = Gravar as anotações dos itens dados, ou da seleção, como lidas de cada armazenamento, em cada armazenamento que as guarda, para que os que diferem concordem de novo (plano)

# draft
notes_agree_title = fazer as anotações concordarem

# draft
notes_agreed = fez as anotações de { $name } concordarem

# draft
notes_agreed_already = as anotações de { $name } já concordavam

# draft
notes_and = { $first } e { $then }

# draft
notes_changed_since = as anotações de { $what } mudaram desde então, em outro lugar

# draft
notes_comment_command = Comentar

# draft
notes_comment_description = Definir o comentário dos itens dados, ou da seleção, ou removê-lo com um texto vazio (plano)

# draft
notes_comment_title = definir o comentário

# draft
notes_commented = definiu o comentário de { $name }

# draft
notes_commented_already = { $name } já tinha esse comentário

# draft
notes_gone = { $name } não está mais lá

# draft
notes_kept_nowhere = { $path }: seu volume não guarda anotações, e nenhum armazenamento está definido para guardá-las ao lado dele

# draft
notes_no_folder = { $path } não tem pasta

# draft
notes_no_stores = nenhum armazenamento de anotações com que gravar

# draft
notes_put_back = restaurar as anotações de { $name }

# draft
notes_put_back_already = as anotações de { $name } já estavam de volta

# draft
notes_put_back_done = restaurou as anotações de { $name }

# draft
notes_put_back_failed = restaurar as anotações de { $path }

# draft
notes_rate = avaliar { $name } com { $stars }

# draft
notes_rate_command = Avaliar

# draft
notes_rate_description = Avaliar os itens dados, ou a seleção, de 1 a 5 estrelas, ou remover sua avaliação com 0 (plano)

# draft
notes_rate_none_title = remover a avaliação

# draft
notes_rate_title = avaliar com { $stars }

# draft
notes_rated = avaliou { $name } com { $stars }

# draft
notes_rated_already = { $name } já estava avaliado com { $stars }

# draft
notes_rating_range = uma avaliação vai de 1 a { $max }

# draft
notes_rating_stars = uma avaliação vai de 1 a 5 estrelas

# draft
notes_refused = { $path }: { $why }

# draft
notes_rename_tag = renomear a etiqueta { $tag } para { $to } em { $name }

# draft
notes_renamed_tag = renomeou a etiqueta { $tag } para { $to } em { $name }

# draft
notes_renamed_tag_already = a etiqueta { $tag } já era { $to } em { $name }

# draft
notes_set_comment = definir o comentário de { $name }

# draft
notes_stars = { $whole ->
        [one] { $whole } estrela
       *[other] { $whole } estrelas
    }

# draft
notes_stars_half = { $whole ->
        [0] ½ estrela
       *[other] { $whole }½ estrelas
    }

# draft
notes_tag = etiquetar { $name } com { $tags }

# draft
notes_tagged = etiquetou { $name } com { $tags }

# draft
notes_tagged_already = { $name } já estava etiquetado com { $tags }

# draft
notes_take_tag = tirar { $tag } de { $name }

# draft
notes_take_tags = { $count ->
        [1] tirar a etiqueta { $tags } de { $name }
       *[other] tirar as etiquetas { $tags } de { $name }
    }

# draft
notes_took_tag = tirou { $tag } de { $name }

# draft
notes_took_tag_already = { $tag } já tinha sido tirada de { $name }

# draft
notes_took_tags = { $count ->
        [1] tirou a etiqueta { $tags } de { $name }
       *[other] tirou as etiquetas { $tags } de { $name }
    }

# draft
notes_took_tags_already = { $count ->
        [1] a etiqueta { $tags } já tinha sido tirada de { $name }
       *[other] as etiquetas { $tags } já tinham sido tiradas de { $name }
    }

# draft
notes_uncomment = remover o comentário de { $name }

# draft
notes_uncomment_title = remover o comentário

# draft
notes_uncommented = removeu o comentário de { $name }

# draft
notes_uncommented_already = { $name } já não tinha comentário

# draft
notes_unrate = remover a avaliação de { $name }

# draft
notes_unrated = removeu a avaliação de { $name }

# draft
notes_unrated_already = { $name } já não tinha avaliação

# draft
notes_untag = remover as etiquetas de { $name }

# draft
notes_untagged = removeu as etiquetas de { $name }

# draft
notes_untagged_already = { $name } já não tinha etiquetas

# draft
notes_write_create = Criar

# draft
notes_write_failed = gravar as anotações de { $path }

# draft
notes_write_fallback = Onde faltam atributos

# draft
notes_write_off = Desligado

# draft
notes_write_update = Atualizar existentes

# draft
op_all_in_trash = tudo isso está na Lixeira

# draft
op_already_there = { $name } já está lá

# draft
op_attribute_name_not_utf8 = um atributo de { $name } tem um nome que não é UTF-8, que a interface de atributos da cópia não consegue preservar

# draft
op_attributes_not_kept = manter etiquetas e outros atributos ao copiar: { $folder } não guarda atributos, e nada está definido para guardá-los ao lado dele; desative { $setting } nas Configurações para copiar sem eles

# draft
op_attributes_refused = manter etiquetas e outros atributos ao copiar: verifique se o destino guarda atributos estendidos e permite gravá-los, ou desative { $setting } nas Configurações

# draft
op_attributes_unread = não foi possível ler as etiquetas e atributos de { $name }

# draft
op_batch_cancelled = cancelado

# draft
op_batch_copying = { $transfer } copiando { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
op_batch_link = { $path } é um link

# draft
op_batch_read_short = { $read ->
        [one] { $path }: só { $read } byte de { $bytes } pôde ser lido
       *[other] { $path }: só { $read } bytes de { $bytes } puderam ser lidos
    }

# draft
op_change_copy = copiar { $from } -> { $to }

# draft
op_change_create = criar { $path }

# draft
op_change_delete = excluir { $path }

# draft
op_change_link = link { $link } -> { $target }

# draft
op_change_metadata = definir { $field } em { $path }

# draft
op_change_mkdir = mkdir { $path }

# draft
op_change_move = mover { $from } -> { $to }

# draft
op_change_remove = remover { $path }

# draft
op_change_rename = renomear { $from } -> { $to }

# draft
op_change_restore = restaurar { $path }

# draft
op_change_swap = trocar { $a } <-> { $b }

# draft
op_change_trash = mover para a Lixeira { $path }

# draft
op_changed_after_copy = { $name } mudou depois de ser copiado para { $folder }: seu original fica onde estava

# draft
op_copied_into_itself = uma pasta não pode ser copiada para dentro de si mesma

# draft
op_copied_onto_itself = seria copiado sobre si mesmo

# draft
op_copy_stopped = a cópia parou

# draft
op_copy_title = { $count ->
        [1] copiar { $name } para { $folder }
       *[other] copiar { $count } itens para { $folder }
    }

# draft
op_copy_went_missing = a cópia { $name } sumiu assim que foi feita

# draft
op_device_not_copied = { $name } é um dispositivo, que não pode ser copiado

# draft
op_end_move_changed = { $name } mudou depois de ser recortado: fica onde está

# draft
op_end_move_left = { $count ->
        [one] Um item em { $name } mudou depois de ser recortado: fica lá
       *[other] { $count } itens em { $name } mudaram depois de serem recortados: ficam lá
    }

# draft
op_end_move_unread = { $name } foi colado antes de o Skwir o ler como estava ao ser recortado: fica onde está

# draft
op_entry_gone = { $name } não está mais lá

# draft
op_entry_replaced = { $name } agora é outro arquivo

# draft
op_folder_attribute_not_restored = não foi possível restaurar o atributo { $attribute } da pasta

# draft
op_folder_attributes_differ = { $name } está lá com atributos de pasta diferentes

# draft
op_folder_not_made = não foi possível criar a pasta { $name }

# draft
op_folder_not_removed = não foi possível remover a pasta { $name }

# draft
op_folder_path_not_made = não foi possível criar a pasta { $path }

# draft
op_foreign_folder = esta pasta pertence a outro usuário e suas permissões impediriam Desfazer de restaurar seu conteúdo

# draft
op_holds_mount_point = { $name } contém { $point }, onde uma unidade ou um remoto é montado: ejete primeiro

# draft
op_holes_not_yet = Copiar um arquivo com buracos (um arquivo esparso) ainda não está disponível em { $system }

# draft
op_identity_unread = não foi possível ler a identidade do item

# draft
op_in_trash_already = { $name } já está na Lixeira

# draft
op_in_trash_restore_first = { $name } está na Lixeira: restaure-o primeiro

# draft
op_left_after_removal = { $more ->
        [0] { $path } sobrou
       *[other] { $path } e mais { $more } sobraram
    }

# draft
op_left_by_user = deixada de fora na revisão

# draft
op_left_out = { $count ->
        [1] Etapa deixada de fora: { $reason }
        [one] { $count } etapa deixada de fora: aquilo em que ela atua mudou desde que o plano foi feito
       *[other] { $count } etapas deixadas de fora: aquilo em que elas atuam mudou desde que o plano foi feito
    }

# draft
op_left_parked = { $name } ficou chamado { $parked }

# draft
op_link_elsewhere = { $name } agora leva a outro lugar

# draft
op_link_title = { $count ->
        [1] criar link para { $name } em { $folder }
       *[other] criar links para { $count } itens em { $folder }
    }

# draft
op_made_beside_other = { $companion } está ao lado de { $name } e não foi criado com ele: Desfazer deixa os dois

# draft
op_made_changed = { $name } mudou desde que foi criado: Desfazer o deixa

# draft
op_made_companion_changed = { $companion } mudou desde que foi criado: Desfazer deixa ele e { $name }

# draft
op_mount_point = { $name } é onde uma unidade ou um remoto é montado: ejete em vez de excluir

# draft
op_move_original_changed = { $name } ficou onde estava, mudado desde que foi movido: Desfazer deixa ele e sua cópia

# draft
op_move_title = { $count ->
        [1] mover { $name } para { $folder }
       *[other] mover { $count } itens para { $folder }
    }

# draft
op_moved_into_itself = uma pasta não pode ser movida para dentro de si mesma

# draft
op_moved_stays = o que foi movido fica onde estava

# draft
op_moved_while_deleted = foi movido ou renomeado enquanto era excluído

# draft
op_moves_nothing = este dispositivo (uma câmera ou um celular) só aceita cópias gravadas diretamente nele: nada feito à parte pode ser movido para lá

# draft
op_name_character = um nome não pode conter { $character }

# draft
op_name_control = um nome não pode conter um caractere de controle

# draft
op_name_device = { $name } é o nome de um dispositivo no Windows

# draft
op_name_dots = { $name } não pode ser usado como nome

# draft
op_name_empty = um nome não pode ficar vazio

# draft
op_name_end = um nome não pode terminar com um ponto ou um espaço

# draft
op_name_nul = um nome não pode conter um caractere NUL

# draft
op_name_slash = um nome não pode conter “/”

# draft
op_no_folder_to_go_in = a pasta em que ele entra não está lá

# draft
op_no_longer_a_file = { $name } não é mais um arquivo

# draft
op_no_longer_a_link = { $name } não é mais um link

# draft
op_no_longer_empty = { $name } não está mais vazio

# draft
op_no_longer_in_trash = { $name } não está mais na Lixeira

# draft
op_no_longer_there = { $name } não está mais lá

# draft
op_no_record = { $name } não é o registro de um item da Lixeira

# draft
op_no_room = Espaço insuficiente em { $folder }: { $needs } necessários, { $free } livres

# draft
op_no_trash_s = { $name } não nomeia nenhum item de uma Lixeira

# draft
op_no_trash_there = { $name } está em uma pasta de rede que um programa monta, que não tem Lixeira

# draft
op_not_a_file = { $name } não é um arquivo

# draft
op_not_a_folder = { $name } não é uma pasta

# draft
op_not_all_deleted = não foi possível excluir { $name } por inteiro

# draft
op_not_all_removed = não foi possível remover { $name } por inteiro

# draft
op_not_copied = não foi possível copiar { $name }

# draft
op_not_empty = { $name } não está vazio

# draft
op_not_in_trash = { $name } não está na Lixeira

# draft
op_not_linked = não foi possível criar um link para { $name } em { $folder }

# draft
op_not_made = não foi possível criar { $name }

# draft
op_not_moved = não foi possível mover { $name } para { $folder }

# draft
op_not_moved_as = não foi possível mover { $name } para { $folder } como { $new }

# draft
op_not_placed = não foi possível colocar { $name } em { $folder }

# draft
op_not_removed = não foi possível remover { $name }

# draft
op_not_renamed = não foi possível renomear { $name } para { $new }

# draft
op_not_restored = não foi possível restaurar { $name }

# draft
op_not_served = a transferência não atende a estas pastas

# draft
op_not_swapped = { $a } e { $b } não puderam trocar de nome

# draft
op_not_trashed = não foi possível mover { $name } para a Lixeira

# draft
op_not_written_out = não foi possível gravar a cópia na unidade

# draft
op_original_stays = { $name } foi copiado por inteiro para { $folder }, mas seu original não pôde ser todo removido

# draft
op_original_stays_path = { $path } foi copiado por inteiro para { $folder }, mas seu original não pôde ser todo removido

# draft
op_panicked = falhou inesperadamente

# draft
op_part_left = uma parte da cópia ficou em { $path } ({ $why })

# draft
op_partly_restored_folder = a pasta restaurada em parte permanece em { $path }

# draft
op_path_climbs = { $path } contém “..”

# draft
op_path_missing = { $path } não existe

# draft
op_path_no_name = { $path } não tem nome

# draft
op_pipe_not_made = não foi possível criar o pipe { $name }

# draft
op_place_taken_in_trash = outro { $name } tomou seu lugar na Lixeira

# draft
op_plan_given_kept = { $asked ->
        [one] { $title } ({ $kept } de { $asked } etapa)
       *[other] { $title } ({ $kept } de { $asked } etapas)
    }

# draft
op_plan_steps_kind = um plano lista cada uma de suas etapas: `{ $kind }` não é nenhuma

# draft
op_read_short = { $read ->
        [one] só { $read } byte de { $bytes } pôde ser lido
       *[other] só { $read } bytes de { $bytes } puderam ser lidos
    }

# draft
op_record_unread = não foi possível ler o registro { $name } da Lixeira

# draft
op_record_unwritten = não foi possível gravar o registro { $name } da Lixeira

# draft
op_redo_title = refazer { $title }

# draft
op_refused_on_close = sua unidade ou servidor o recusou ao ser fechado

# draft
op_rename_taken = { $name } já está lá

# draft
op_renames_duplicate = vários itens passariam a se chamar { $path }

# draft
op_seen_changed = { $name } mudou desde que o plano foi feito

# draft
op_seen_unread = { $name } não pôde ser lido

# draft
op_socket_not_copied = { $name } é um socket, que não pode ser copiado

# draft
op_spellings_undistinguished = não foi possível distinguir as grafias dos hard links deste arquivo

# draft
op_stopped_being_read = o arquivo deixou de ser lido

# draft
op_swap_windows = O Windows não consegue trocar dois nomes em uma etapa

# draft
op_there_again = { $name } está lá de novo: renomeie-o ou mova-o primeiro

# draft
op_there_by_earlier_step = { $name } já está lá, por uma etapa anterior

# draft
op_there_not_a_folder = { $name } está lá, e não é uma pasta

# draft
op_time_not_given = não foi possível dar a { $path } seu horário

# draft
op_too_large_fat = uma unidade formatada em FAT não guarda um arquivo de { $size } ou mais

# draft
op_too_large_for_fat = { $name } é grande demais para { $folder }: uma unidade formatada em FAT não guarda um arquivo de { $size } ou mais

# draft
op_too_many_entries = contém itens demais para ser listado

# draft
op_trash_copy_left = uma cópia dele ficou em { $path } ({ $why })

# draft
op_trash_copy_not_removed = a cópia de { $name } na Lixeira não pôde ser toda removida

# draft
op_trash_folder_gone = a pasta da Lixeira em que { $name } estava sumiu

# draft
op_trash_unread = não foi possível ler a Lixeira: { $error }

# draft
op_trash_unread_context = não foi possível ler a Lixeira

# draft
op_undo_title = desfazer { $title }

# draft
op_unknown_kind = tipo de operação desconhecido `{ $kind }`

# draft
op_unreadable = não foi possível ler { $name }: { $error }

# draft
op_went_missing_restored = { $name } sumiu assim que foi restaurado

# draft
op_would_stay_in_trash = { $name } ficaria na Lixeira

# draft
op_write_new_button = Colar

# draft
op_write_new_cancelled = Cancelado: nada foi colado

# draft
op_write_new_no_content = o que ele deveria conter não é mais conhecido

# draft
op_write_new_waiting = Nada é colado até você escolher.

# draft
op_write_new_went_missing = { $name } sumiu enquanto era criado

# draft
op_write_out_stopped = a gravação parou

# draft
orders_dialog_order_state = A ordem em que as janelas que respondem aos diálogos de outros programas listam arquivos, a última deixada (ADR-145): { $fields }

# draft
orders_kept = As ordens que os locais lembram (ADR-132), cada uma { $fields }: mostrada assim em todo painel

# draft
orders_kept_dialogs = As ordens que os locais lembram nas janelas que respondem aos diálogos de outros programas (ADR-145), cada uma { $fields }: à parte das que as janelas do usuário lembram

# draft
orders_not_saved = A ordem não foi lembrada: { $error }

# draft
orders_window_order_state = A ordem em que as janelas que o Skwir abre por conta própria listam os arquivos, a última que o usuário escolheu em uma das suas (ADR-130): { $fields }

# draft
os_path_not_absolute = { $path } não é um caminho absoluto

# draft
permissions_names_private = isto nomeia uma pasta privada, que o Skwir mantém longe dos agentes (Configurações, Privacidade)

# draft
permissions_network = usa a rede

# draft
permissions_programs = inicia programas

# draft
permissions_reaches_machine = procurar { $path } faria o sistema alcançar outra máquina, o que um agente não pode fazer sem ser pedido: o usuário o abre no Skwir primeiro

# draft
permissions_read = lê o que os arquivos contêm

# draft
permissions_write = altera arquivos

# draft
playing_not_answering = o reprodutor não está respondendo

# draft
playing_nothing = nada está tocando

# draft
playing_now = O que está tocando

# draft
playing_now_description = A faixa que toca, seu estado e onde está, ou null

# draft
playing_request = Comandar o reprodutor

# draft
playing_request_description = Pedir ao que está tocando para tocar, pausar, parar, ir para a próxima faixa ou a anterior, avançar, mudar seu volume ou sua velocidade, escolher o áudio ou as legendas de um filme ou mostrá-lo em tela cheia; é executado quando o reprodutor despertar de novo

# draft
playing_senseless = este pedido não faz sentido

# draft
plugins_answer = Responder quanto do Skwir usar

# draft
plugins_answer_description = A resposta à pergunta que o Skwir faz uma vez: manter todo grupo de plugins ativado, ou só o essencial; o que versões posteriores acrescentarem segue

# draft
plugins_ask = O Skwir tem muitos recursos, todos ativados agora. Manter todos, ou começar pelo essencial? Você pode mudar isto a qualquer momento em Configurações › Plugins.

# draft
plugins_ask_choose = Escolher…

# draft
plugins_ask_essentials = Só o essencial

# draft
plugins_ask_everything = Manter tudo

# draft
plugins_asked = Se o Skwir perguntou quanto dele usar

# draft
plugins_essentials_always = O Essencial não tem interruptor: seus plugins estão sempre ativados

# draft
plugins_essentials_kept = Tudo menos o essencial está desativado. As etiquetas permanecem em seus arquivos, e um grupo reativado volta como estava.

# draft
plugins_group_documents = Documentos e leitura

# draft
plugins_group_documents_line = Ler PDFs, arquivos de escritório, livros, quadrinhos, Markdown, tabelas, arquivos de dados, e-mails e fontes no painel de pré-visualização, e imprimi-los

# draft
plugins_group_essentials = Essencial

# draft
plugins_group_essentials_line = Navegar, pesquisar, copiar, mover, renomear, mover para a Lixeira e abrir arquivos; arquivos compactados; miniaturas de imagens

# draft
plugins_group_finding = Encontrar e visão geral

# draft
plugins_group_finding_line = Ir para as pastas que você usa, uma linha do tempo, uso do disco, pesquisas respondidas por um índice

# draft
plugins_group_maps_models = Mapas, 3D e circuitos

# draft
plugins_group_maps_models_line = Trilhas de GPS em mapas, modelos 3D e impressões, placas de circuito

# draft
plugins_group_media = Áudio e vídeo

# draft
plugins_group_media_line = Tocar músicas e filmes no painel de pré-visualização, com as teclas de mídia do ambiente

# draft
plugins_group_remote = Pastas remotas

# draft
plugins_group_remote_line = Servidores, nuvens remotas, celulares e câmeras como pastas

# draft
plugins_group_tags_notes = Etiquetas e anotações

# draft
plugins_group_tags_notes_line = Etiquetar, avaliar e comentar arquivos, como aplicativos de fotos e o TagSpaces fazem, e dar ícones próprios às pastas

# draft
plugins_group_tools = Ferramentas avançadas

# draft
plugins_group_tools_line = Um terminal sob os painéis, comandos e ações personalizadas, renomeação em massa, a Prateleira, Git, somas de verificação, hexadecimal, cópias menores, teclas do Vim, agentes e scripts

# draft
plugins_groups = Listar grupos de plugins

# draft
plugins_groups_description = Cada grupo de plugins com seu interruptor, quantos de seus plugins estão ativados, se é novo, e quais dos auxiliares do Skwir lhe faltam

# draft
plugins_known = Os plugins e grupos que cada início encontrou, e a versão que primeiro os encontrou

# draft
plugins_later = Ativar o que versões posteriores acrescentarem

# draft
plugins_later_description = Com isto desligado, uma atualização não ativa nada sozinha; o que ela acrescenta é marcado como Novo aqui.

# draft
plugins_later_description_more = O Essencial sempre vem.

# draft
plugins_list = Listar plugins

# draft
plugins_list_description = Cada plugin com seu título, descrição, grupo, se está ativado (`enabled`: sua própria marca e o interruptor de seu grupo), sua marca (`ticked`), o interruptor de seu grupo (`group_enabled`) e se esta versão é a primeira a tê-lo (`new`)

# draft
plugins_not_saved = A escolha do plugin não foi salva: { $error }

# draft
plugins_set_enabled = Ativar ou desativar um plugin

# draft
plugins_set_enabled_description = Marcar um plugin como ativado ou desativado em tempo de execução e lembrar a escolha; ele só fica ativado enquanto seu grupo também estiver (`plugins.set_group`); com a janela aberta, a conclusão é sinalizada por um despertar e `plugins.list`

# draft
plugins_set_group = Ativar ou desativar um grupo de plugins

# draft
plugins_set_group_description = Alternar um grupo de plugins e lembrar a escolha: seus plugins marcados são ativados com ele, todos eles desativados; cada um mantém sua própria marca

# draft
plugins_suggested = Os plugins que o Skwir sugeriu ativar

# draft
plugins_unknown = plugin desconhecido: { $id }

# draft
preview_changed = { $path } mudou enquanto era mostrado

# draft
print_no_page = nenhuma página nomeada

# draft
print_not_a_page = { $text } não é uma página

# draft
print_pages_backwards = { $range } vai de trás para a frente

# draft
print_pages_from_one = as páginas são contadas a partir de 1

# draft
print_paper_legal = Legal

# draft
print_paper_letter = Carta

# draft
properties_content = Conteúdo

# draft
properties_general = Geral

# draft
properties_location = Local

# draft
properties_more = Mais

# draft
properties_notes = Anotações

# draft
properties_permissions = Permissões

# draft
properties_selection = Seleção

# draft
properties_shared_permissions = Permissões compartilhadas

# draft
properties_source = Origem

# draft
properties_times = Horários

# draft
properties_volume = Volume

# draft
reference_any = Qualquer caractere

# draft
reference_any_times = O que está antes dele, qualquer número de vezes, ou nenhuma

# draft
reference_boundary = Onde uma palavra começa ou termina

# draft
reference_case = Daqui em diante, maiúsculas e minúsculas iguais

# draft
reference_digit = Um dígito

# draft
reference_either = Qualquer um

# draft
reference_end = O fim

# draft
reference_escaped = Um sinal em si: \. \( \[ \* \+ \? \$ \^ \|

# draft
reference_group = Um grupo, que um sinal depois dele toma inteiro: (ab)+

# draft
reference_lazy = O mínimo de vezes que puder (*? também)

# draft
reference_maybe = O que está antes dele, ou nada

# draft
reference_named_group = Um grupo com nome: year

# draft
reference_none_of = Qualquer um, menos estes

# draft
reference_once_or_more = O que está antes dele, uma vez ou mais

# draft
reference_one_of = Um destes

# draft
reference_pattern = Padrão

# draft
reference_pattern_note = Nem look-around nem retroreferências: (?=…) e \1 não são lidos.

# draft
reference_range = Um nesta faixa

# draft
reference_space = Qualquer espaço: um espaço, um tab, o fim de uma linha, qualquer outro

# draft
reference_start = O início

# draft
reference_times = O que está antes dele, de 2 a 4 vezes

# draft
reference_word_char = Uma letra, um dígito ou _

# draft
registry_clean_up = Limpar

# draft
registry_compress = Compactar

# draft
registry_convert_to = Converter para

# draft
registry_find_similar = Encontrar semelhantes

# draft
registry_group_bookmarks = Marcadores

# draft
registry_group_devices = Dispositivos

# draft
registry_group_folders = Pastas

# draft
registry_group_network = Rede

# draft
registry_group_places = Locais

# draft
registry_group_recent_folders = Pastas recentes

# draft
registry_group_saved = Salvos

# draft
registry_group_skwir_tabs = Abas do Skwir

# draft
registry_group_tabs = Abas

# draft
registry_group_tags = Etiquetas

# draft
registry_open_folder_with = Abrir pasta com

# draft
registry_open_with = Abrir com

# draft
registry_reopen_not_below = { $path } não nomeia nenhuma pasta dentro da que foi aberta de novo

# draft
registry_tags = Etiquetas

# draft
roots_title = Pastas
    .gender = feminine
    .definite = as Pastas
    .de = das Pastas
    .em = nas Pastas

# draft
secrets_unread = Não foi possível ler de volta a senha da memória que a guarda: digite-a de novo

# draft
settings_apart_own = { $file ->
        [state] o estado da janela, não uma configuração: o Skwir lê o seu, em seu arquivo de estado, nunca este
       *[data] o que você cria no Skwir (pesquisas salvas, etiquetas fixadas, cores das etiquetas), não uma configuração: o Skwir lê o seu, em seu arquivo de dados, nunca este
    }

# draft
settings_apart_until = { $file ->
        [state] o estado da janela, não uma configuração: lido daqui só até o Skwir guardar o seu, em seu arquivo de estado
       *[data] o que você cria no Skwir (pesquisas salvas, etiquetas fixadas, cores das etiquetas), não uma configuração: lido daqui só até o Skwir guardar o seu, em seu arquivo de dados
    }

# draft
settings_apply = Salvar configurações

# draft
settings_apply_description = Mudar preferências, cada chave com o texto que sua linha em Configurações aceita; todas são salvas, ou nenhuma

# draft
settings_check = Verificar configurações

# draft
settings_check_description = Verificar um arquivo de configurações, ou configurações dadas como uma tabela, contra as configurações que esta compilação do Skwir declara: falha com o que está errado (um valor que uma configuração não aceita, uma chave que nenhuma configuração tem), e anota as chaves de donos que não conhece

# draft
settings_check_invalid = { $path } não é válido: { $problem }

# draft
settings_check_not_settings = não são configurações: { $error }

# draft
settings_check_one = dê um arquivo ou configurações, um deles

# draft
settings_check_unreadable = { $path } não pode ser lido: { $why }

# draft
settings_choice_now = { $choice } ({ $now })

# draft
settings_choose_one = escolha um de { $choices }

# draft
settings_close_split = Painel que fecha

# draft
settings_close_split_active = Ativo

# draft
settings_close_split_description = Qual painel vai embora quando você fecha a divisão com Dividir ou F3.

# draft
settings_close_split_description_more = Outro mantém o painel em que você está. Ativo fecha ele e mantém o outro. Direita sempre fecha o painel da direita, ou o de baixo quando os painéis estão empilhados.

# draft
settings_close_split_other = Outro

# draft
settings_close_split_right = Direita

# draft
settings_delete_asks = Perguntar antes de excluir definitivamente

# draft
settings_delete_asks_description = Excluir definitivamente, Delete na Lixeira e Esvaziar a Lixeira perguntam antes, listando o que excluem.

# draft
settings_delete_asks_description_more = Desligue isto para excluir na hora: o que é excluído definitivamente não pode ser desfeito. Delete em uma pasta de rede, que não tem Lixeira, pergunta de qualquer forma.

# draft
settings_drop_asks = Perguntar o que arquivos soltos fazem

# draft
settings_drop_asks_description = Arquivos soltos em uma pasta sem nenhuma tecla pressionada abrem um menu: mover, copiar ou criar links para eles lá.

# draft
settings_drop_asks_description_more = Desligue isto para movê-los dentro de uma unidade e copiá-los para outra. Shift move, Ctrl copia e Ctrl+Shift cria links, de qualquer forma.

# draft
settings_encrypted_previews = Pré-visualizações de unidades criptografadas

# draft
settings_encrypted_previews_description = Como o Skwir guarda as miniaturas e pré-visualizações de uma unidade ou cofre criptografado, para que ninguém as veja aqui enquanto estiver bloqueado.

# draft
settings_encrypted_previews_description_more = Com a chave na unidade, um pequeno arquivo oculto é gravado nela; no seu chaveiro, nada é gravado na unidade. Não protegidas: as miniaturas e os nomes dos arquivos podem ser vistos aqui enquanto a unidade estiver bloqueada.

# draft
settings_encrypted_previews_drive = Chave na unidade

# draft
settings_encrypted_previews_keyring = Chave no meu chaveiro

# draft
settings_encrypted_previews_memory = Não guardadas

# draft
settings_encrypted_previews_of = As unidades criptografadas cujas pré-visualizações são guardadas de outra forma, pelo seu identificador

# draft
settings_encrypted_previews_open = Não protegidas

# draft
settings_encrypted_previews_warning = As miniaturas de unidades criptografadas e os nomes dos seus arquivos podem ser lidos neste computador enquanto as unidades estiverem bloqueadas.

# draft
settings_expected_boolean = esperado true ou false

# draft
settings_expected_finite = esperado um número finito

# draft
settings_expected_json = esperado JSON: { $error }

# draft
settings_expected_kind = esperado { $want ->
        [integer] um número inteiro
        [float] um número
        [boolean] true ou false
        [datetime] uma data
        [array] uma lista
        [table] uma tabela
       *[string] texto
    }, não { $got ->
        [integer] um número inteiro
        [float] um número
        [boolean] true ou false
        [datetime] uma data
        [array] uma lista
        [table] uma tabela
       *[string] texto
    }

# draft
settings_expected_number = esperado um número

# draft
settings_expected_records = esperada uma lista de registros: { $error }

# draft
settings_expected_whole_number = esperado um número inteiro

# draft
settings_field_choice = { $title } é um de { $choices }

# draft
settings_field_icon = { $title } não nomeia nenhum ícone

# draft
settings_field_name_value_pairs = { $title } é uma lista de pares de nome e valor

# draft
settings_field_needed = { $title } é necessário

# draft
settings_field_pairs = { $title } é uma lista de pares

# draft
settings_field_pairs_text = { $title }: nomes e valores são texto

# draft
settings_field_range = { $title }: digite um número inteiro de { $min } a { $max }

# draft
settings_field_secret = { $title } é guardado no chaveiro, não nas configurações

# draft
settings_field_text = { $title } é texto

# draft
settings_field_toggle = { $title } está ligado ou desligado

# draft
settings_field_value_needs_name = { $title }: um valor precisa de um nome

# draft
settings_field_whole_number = { $title } é um número inteiro

# draft
settings_file_invalid = { $path } não é válido ({ $problem }): nada é salvo por cima dele até ser consertado

# draft
settings_file_not_text = { $path } não é texto

# draft
settings_file_unreadable = { $path } não pôde ser lido: { $why }

# draft
settings_folder_names = Mostrar as pastas pelos nomes que o seu sistema mostra

# draft
settings_folder_names_description = Desktop, Documents, Downloads e as outras pastas que o seu sistema cria são mostradas como o Explorador de Arquivos ou o Finder as mostra, no idioma do seu sistema.

# draft
settings_folder_names_description_more = Seus nomes no disco continuam sendo os de seus caminhos, cópias e renomeações, e Propriedades os mostra; uma pesquisa encontra qualquer um dos nomes.

# draft
settings_folder_names_on_disk = O Linux cria as suas pastas no seu idioma no disco

# draft
settings_folders_first = Pastas primeiro

# draft
settings_folders_first_description = Listar pastas antes dos arquivos, cada grupo ordenado entre si.

# draft
settings_folders_first_description_more = Desligado, eles são ordenados juntos: por data de modificação, o mais novo vem primeiro, pasta ou arquivo. Por tamanho, pastas, que não são pesadas, contam como se não tivessem nenhum.

# draft
settings_hidden_place = Onde ficam os arquivos ocultos

# draft
settings_hidden_place_description = Listar os arquivos e pastas ocultos entre os demais, antes ou depois deles, qualquer que seja a ordenação.

# draft
settings_hidden_place_description_more = Com Pastas primeiro, as pastas ocultas ficam antes ou depois das outras pastas, e os arquivos ocultos antes ou depois dos outros arquivos. Uma pasta que lembra sua ordem mantém a sua.

# draft
hidden_place_among = Entre os demais

# draft
hidden_place_first = Primeiro

# draft
hidden_place_last = Por último

# draft
settings_group_table = esperada uma tabela: enabled = true ou false

# draft
settings_invalid_key = chave de configuração inválida

# draft
settings_keep_attributes = Manter etiquetas e atributos ao copiar

# draft
settings_keep_attributes_description = As cópias levam as etiquetas, a avaliação, o comentário e a origem do download de sua fonte.

# draft
settings_keep_attributes_description_more = Onde o destino não guarda atributos, eles são guardados ao lado da cópia, como um Mac faz; a cópia só falha quando nada consegue guardá-los. Desligue isto para copiar sem eles.

# draft
settings_key_not_json = { $key }: esperado JSON: { $error }

# draft
settings_language = Idioma

# draft
settings_language_automatic = Automático

# draft
settings_language_description = O idioma que a janela do Skwir fala.

# draft
settings_language_description_more = Automático fala o primeiro dos idiomas do seu sistema para o qual o Skwir foi traduzido, senão inglês; uma tradução ainda em rascunho diz isso. Um idioma listado como incompleto só é falado se você o escolher, com o que lhe falta em inglês. Agentes e scripts são respondidos em inglês seja qual for sua escolha.

# draft
settings_language_draft = { $language } — rascunho, { $reviewed }% revisado

# draft
settings_language_incomplete = { $language } — incompleto, { $translated }% traduzido, { $reviewed }% revisado

# draft
settings_language_pseudo = Pseudo (para testes)

# draft
settings_language_pseudo_rtl = Pseudo, da direita para a esquerda (para testes)

# draft
settings_language_self = Português (Brasil)

# draft
settings_last_location = A pasta mostrada quando a janela foi fechada pela última vez

# draft
settings_managed = { $key } é gerenciado por seus comandos donos

# draft
settings_new_windows_keep_order = As janelas que o Skwir abre mantêm a última ordem

# draft
settings_new_windows_keep_order_description = Uma janela que o Skwir abre por conta própria, ao iniciar ou para outro programa, lista os arquivos na ordem que você escolheu por último: a ordenação, os grupos e se os arquivos ocultos são mostrados.

# draft
settings_new_windows_keep_order_description_more = Desligado, essa janela os lista por nome, sem grupos, e esconde os arquivos ocultos. Uma janela que você abre a partir de um painel adota a ordem desse painel de qualquer forma, uma pasta que se lembra da sua ordem mostra a sua, e as janelas e abas reabertas ao iniciar voltam cada uma como estava.

# draft
settings_no_group = nenhum grupo de plugins { $id } aqui: outra versão do Skwir pode tê-lo

# draft
settings_no_plugin = nenhum plugin { $id } aqui: um de fora, ou não compilado, pode tomá-lo

# draft
settings_no_such = essa configuração não existe

# draft
settings_not_file_value = não é um valor que um arquivo guarda: { $error }

# draft
settings_not_text = não é texto

# draft
settings_other_choice = não é uma que o Skwir conhece aqui: pode estar entre { $which }

# draft
settings_owner_unknown = nada aqui declara { $owner }: um plugin desativado, ou de fora, pode

# draft
settings_parent_not_table = { $key }: o pai não é uma tabela

# draft
settings_plugin_table = esperada uma tabela: enabled = true ou false

# draft
settings_problems = { $first } { $then }

# draft
settings_program_alone = Dê o programa sozinho, sem argumentos: “bash”, não “bash -l”

# draft
settings_range = digite um número inteiro de { $min } a { $max }

# draft
settings_read_only = o { $file ->
        [state] arquivo de estado
        [data] arquivo de dados
       *[settings] arquivo de configurações
    } é somente leitura, então a mudança não é mantida

# draft
settings_read_only_link = o arquivo de configurações é um link para um que não pode ser gravado (o do Home Manager, digamos), então a mudança não é mantida: mude-a onde é declarada

# draft
settings_read_only_link_apart = o { $file ->
        [state] arquivo de estado
       *[data] arquivo de dados
    } é um link para um que não pode ser gravado, então a mudança não é mantida

# draft
settings_record_needs_id = todo registro precisa de um id

# draft
settings_records_repeat_id = dois registros compartilham o id { $id }: as Configurações dão outro ao posterior, mantido quando a lista for mudada lá de novo

# draft
settings_records_share_id = dois registros compartilham o id { $id }

# draft
settings_renamed = agora { $new }: o Skwir o move para lá

# draft
settings_renamed_both = não lido: { $new } está definido, que o Skwir lê

# draft
settings_save_did_not_run = o salvamento das configurações não rodou

# draft
settings_saving_already = as configurações já estão sendo salvas

# draft
settings_section_activity = Atividade

# draft
settings_section_address = Endereço

# draft
settings_section_ai_models = Modelos

# draft
settings_section_audio = Áudio

# draft
settings_section_books = Livros

# draft
settings_section_code = Código

# draft
settings_section_commands = Comandos

# draft
settings_section_contents_index = Índice de conteúdos

# draft
settings_section_deleting = Exclusão

# draft
settings_section_documents = Documentos

# draft
settings_section_drag_and_drop = Arrastar e soltar

# draft
settings_section_folders = Pastas

# draft
settings_section_git = Git

# draft
settings_section_grammars = Gramáticas

# draft
settings_section_grid = Grade

# draft
settings_section_language = Idioma

# draft
settings_section_list_columns = Colunas da lista

# draft
settings_section_maps = Mapas

# draft
settings_section_models_3d = Modelos 3D

# draft
settings_section_names_index = Índice de nomes

# draft
settings_section_opening_addresses = Abrir endereços

# draft
settings_section_pages = Páginas

# draft
settings_section_pictures = Imagens

# draft
settings_section_playback = Reprodução

# draft
settings_section_previews = Pré-visualizações

# draft
settings_section_servers = Servidores

# draft
settings_section_shelf = Prateleira

# draft
settings_section_sizes = Tamanhos

# draft
settings_section_sorting = Ordenação

# draft
settings_section_hidden = Arquivos ocultos

# draft
settings_section_split = Divisão

# draft
settings_section_spreadsheets = Planilhas

# draft
settings_section_startup = Inicialização

# draft
settings_section_tabs = Abas

# draft
settings_section_tags = Etiquetas

# draft
settings_section_terminal = Terminal

# draft
settings_section_text = Texto

# draft
settings_section_thumbnails = Miniaturas

# draft
settings_section_video = Vídeo

# draft
settings_show_companions = Mostrar arquivos companheiros

# draft
settings_show_companions_description = Com arquivos ocultos mostrados, listar também os arquivos que guardam as anotações de outro arquivo ao lado dele: os arquivos ._ de um Mac, sidecars XMP e do TagSpaces.

# draft
settings_show_companions_description_more = As Propriedades listam os companheiros de um arquivo de qualquer forma.

# draft
settings_size_units = Unidades

# draft
settings_size_units_binary = Binárias

# draft
settings_size_units_decimal = Decimais

# draft
settings_size_units_description = Como os tamanhos são contados.

# draft
settings_size_units_description_more = Decimais contam um kilobyte como 1000 bytes (kB, MB, GB), como os discos são vendidos e como o macOS e o GNOME mostram tamanhos; Binárias contam 1024 (KiB, MiB, GiB), como o KDE faz. Uma pesquisa lê 10M como base 1024 de qualquer forma, 10MB como 1000 e 10MiB como 1024.

# draft
settings_startup = Abrir ao iniciar

# draft
settings_startup_description = O que o Skwir abre quando inicia sem uma pasta dada na linha de comando.

# draft
settings_startup_folder = Pasta de inicialização

# draft
settings_startup_folder_choice = Uma pasta escolhida

# draft
settings_startup_folder_description = Usada quando uma pasta escolhida abre ao iniciar.

# draft
settings_startup_folder_description_more = Deixe vazio para sua pasta pessoal.

# draft
settings_startup_last = As janelas e abas deixadas abertas

# draft
settings_toml_on_line = { $problem } na linha { $line }

# draft
settings_unit_megabytes = { $n } MB

# draft
settings_unit_percent = { $n }%

# draft
settings_unit_seconds = { $n } s

# draft
settings_unknown = configuração desconhecida: { $key }

# draft
settings_unreadable_kept = { $file ->
        [data] Suas pesquisas salvas, etiquetas fixadas e cores das etiquetas não puderam ser lidas ({ $why }), então o Skwir iniciou sem elas, e não salva nada lá até { $path } ser consertado ou removido ({ $error }).
       *[settings] Suas configurações não puderam ser lidas ({ $why }), então o Skwir iniciou com seus padrões, e não salva nada lá até { $path } ser consertado ou removido ({ $error }).
    }

# draft
settings_unreadable_set_aside = { $file ->
        [data] Suas pesquisas salvas, etiquetas fixadas e cores das etiquetas não puderam ser lidas ({ $why }), então o Skwir iniciou sem elas. O arquivo foi posto de lado como { $aside }.
       *[settings] Suas configurações não puderam ser lidas ({ $why }), então o Skwir iniciou com seus padrões. O arquivo foi posto de lado como { $aside }.
    }

# draft
settings_unreadable_unsaved = { $file ->
        [data] Suas pesquisas salvas, etiquetas fixadas e cores das etiquetas não puderam ser lidas ({ $why }), então o Skwir iniciou sem elas, e não salva nada lá desta vez.
       *[settings] Suas configurações não puderam ser lidas ({ $why }), então o Skwir iniciou com seus padrões, e não salva nada lá desta vez.
    }

# draft
settings_users_alone = só o usuário altera { $setting }, nas Configurações do Skwir

# draft
shrink_lossless = Sem perdas

# draft
shrink_note_damaged = está danificado, e uma cópia menor perderia o que um leitor conserta ao mostrá-lo

# draft
shrink_note_date_not_kept = Sua data não pôde ser mantida, então foi omitida.

# draft
shrink_note_date_part_unread = Parte de sua data não pôde ser lida, então foi omitida.

# draft
shrink_note_exif_unread = Seu EXIF não pôde ser lido, então sua data foi omitida.

# draft
shrink_note_pixels_as_stored = Seus pixels foram mantidos como armazenados, endireitados por seu EXIF como antes.

# draft
shrink_note_pixels_kept = Seus pixels foram mantidos como estavam: gravados de novo, saíram maiores.

# draft
shrink_note_profile_left_out = Seu perfil de cor foi omitido: ele não serve para as cores em que a cópia é gravada, que podem parecer diferentes.

# draft
shrink_note_protected = está protegido por uma senha, que uma cópia menor não manteria

# draft
shrink_note_put_back = suas imagens reduzidas pareciam diferentes em uma cópia e foram repostas como estavam, o que o deixou sem redução

# draft
shrink_note_signed = está assinado, e uma cópia menor quebraria sua assinatura

# draft
shrink_note_signed_rights = carrega direitos que seu autor assinou (para preenchê-lo e salvá-lo no Adobe Reader), que uma cópia menor quebraria

# draft
shrink_note_still_unlike = uma cópia feita ainda parecia diferente dele com suas imagens repostas, então nenhuma foi mantida

# draft
shrink_note_unlike = uma cópia feita parecia diferente dele além de suas imagens, então nenhuma foi mantida

# draft
shrink_print = Impressão

# draft
shrink_screen = Tela

# draft
shrink_small = Pequena

# draft
sort_a_to_z = A a Z

# draft
sort_a_to_z_phrase = A a Z

# draft
sort_changes_first = Alterações primeiro

# draft
sort_changes_first_phrase = alterações primeiro

# draft
sort_changes_last = Alterações por último

# draft
sort_changes_last_phrase = alterações por último

# draft
sort_earliest_match = Primeiras páginas

# draft
sort_earliest_match_first = primeiras páginas primeiro

# draft
sort_highest = Maior

# draft
sort_highest_first = maior primeiro

# draft
sort_largest = Maior

# draft
sort_largest_first = maior primeiro

# draft
sort_latest_match = Últimas páginas

# draft
sort_latest_match_first = últimas páginas primeiro

# draft
sort_least_relevant = Menos relevantes

# draft
sort_least_relevant_first = menos relevantes primeiro

# draft
sort_longest = Mais longa

# draft
sort_longest_first = mais longa primeiro

# draft
sort_lowest = Menor

# draft
sort_lowest_first = menor primeiro

# draft
sort_most_relevant = Mais relevantes

# draft
sort_most_relevant_first = mais relevantes primeiro

# draft
sort_newest = Mais novo

# draft
sort_newest_first = mais novo primeiro

# draft
sort_oldest = Mais antigo

# draft
sort_oldest_first = mais antigo primeiro

# draft
sort_phrase_accessed = último acesso

# draft
sort_phrase_created = data de criação

# draft
sort_phrase_deleted = data de exclusão

# draft
sort_phrase_dimensions = dimensões

# draft
sort_phrase_duration = duração

# draft
sort_phrase_extension = extensão

# draft
sort_phrase_folder = pasta

# draft
sort_phrase_kind = categoria

# draft
sort_phrase_matched = onde correspondeu

# draft
sort_phrase_modified = data de modificação

# draft
sort_phrase_name = nome

# draft
sort_phrase_owner = dono

# draft
sort_phrase_rating = avaliação

# draft
sort_phrase_score = relevância

# draft
sort_phrase_size = tamanho

# draft
sort_phrase_tags = etiquetas

# draft
sort_phrase_taken = data da captura

# draft
sort_phrase_type = tipo

# draft
sort_phrase_vcs = estado no Git

# draft
sort_shortest = Mais curta

# draft
sort_shortest_first = mais curta primeiro

# draft
sort_smallest = Menor

# draft
sort_smallest_first = menor primeiro

# draft
sort_title_accessed = Acessado

# draft
sort_title_created = Criado

# draft
sort_title_deleted = Excluído

# draft
sort_title_dimensions = Dimensões

# draft
sort_title_duration = Duração

# draft
sort_title_extension = Extensão

# draft
sort_title_folder = Pasta

# draft
sort_title_kind = Categoria

# draft
sort_title_matched = Correspondência

# draft
sort_title_modified = Modificado

# draft
sort_title_name = Nome

# draft
sort_title_owner = Dono

# draft
sort_title_rating = Avaliação

# draft
sort_title_score = Relevância

# draft
sort_title_size = Tamanho

# draft
sort_title_tags = Etiquetas

# draft
sort_title_taken = Capturado

# draft
sort_title_type = Tipo

# draft
sort_title_vcs = Git

# draft
sort_z_to_a = Z a A

# draft
sort_z_to_a_phrase = Z a A

# draft
suggest_actions = Ações

# draft
suggest_complete = Completar

# draft
suggest_go = Ir para

# draft
suggest_help = O que o campo aceita

# draft
suggest_history = Voltar

# draft
suggest_reading = Você quis dizer

# draft
suggest_recent = Pesquisas recentes

# draft
suggest_saved = Pesquisas salvas

# draft
suggest_search_in = Pesquisar em

# draft
suggest_syntax = Termos de uma pesquisa

# draft
suggest_tabs = Abas abertas

# draft
suggest_terms = Adicionar um termo

# draft
sys_bad_folder_permissions = permissões de pasta inválidas

# draft
sys_group_not_yet = Mudar o grupo de um arquivo ainda não está disponível em { $system }

# draft
sys_no_proc = o /proc do sistema não está montado, do que mudar o acesso precisa

# draft
sys_now_a_link = agora é um link

# draft
sys_now_another_file = agora é outro arquivo

# draft
sys_path_not_utf8 = { $path } não é um caminho UTF-8

# draft
sys_pipe_not_yet = Copiar um pipe ainda não está disponível em { $system }

# draft
sys_swap_windows = O Windows não consegue trocar dois nomes em uma etapa

# draft
sys_trash_refused = lixeira { $path }: { $error }

# draft
sys_unix_permissions_not_yet = Restaurar permissões de pasta do Unix ainda não está disponível em { $system }

# draft
sys_windows_permissions_not_yet = Restaurar permissões de pasta do Windows ainda não está disponível em { $system }

# draft
sys_write_through_not_yet = Gravar diretamente em uma unidade ainda não está disponível em { $system }

# draft
system_this = este sistema

# draft
tabs_close = Fechar aba

# draft
tabs_close_description = Fechar uma aba (a mostrada por padrão); a notificação oferece Desfazer. A última aba de uma janela fecha a janela enquanto outra estiver aberta; a última aba da última janela fica (o Ctrl+W da própria janela fecha a janela)

# draft
tabs_close_window = Fechar janela

# draft
tabs_close_window_description = Fechar uma janela (a ativa por padrão) e suas abas, que Reabrir aba fechada traz de volta; a última janela só fecha pelo próprio botão de fechar ou por Sair

# draft
tabs_closed = Aba { $title } fechada

# draft
tabs_closed_undo = Desfazer

# draft
tabs_go_to_family = Ir para uma aba

# draft
tabs_last = Última aba

# draft
tabs_last_tabs = As abas mostradas quando a janela foi fechada pela última vez, antes de haver janelas

# draft
tabs_last_window = A última janela fecha com seu botão de fechar ou Sair

# draft
tabs_last_windows = As janelas mostradas por último e suas abas

# draft
tabs_list = Listar abas

# draft
tabs_list_description = As abas em ordem, janela após janela: a janela, os painéis, seus locais, qual painel está ativo e se sua janela o mostra

# draft
tabs_list_windows = Listar janelas

# draft
tabs_list_windows_description = As janelas: as abas de cada uma, a aba que mostra, e qual está ativa

# draft
tabs_move = Mover aba

# draft
tabs_move_description = Pôr uma aba em outra posição, ou movê-la por etapas; ou movê-la para outra janela, ou uma nova

# draft
tabs_move_family = Mover a aba

# draft
tabs_move_left = Mover a aba para a esquerda

# draft
tabs_move_right = Mover a aba para a direita

# draft
tabs_move_to_window = Mover a aba para uma nova janela

# draft
tabs_new = Nova aba

# draft
tabs_new_description = Abrir uma aba mostrando um local, ou o que o painel mostra; mostrada na hora a menos que `show` seja false

# draft
tabs_new_window = Nova janela

# draft
tabs_new_window_description = Abrir uma janela mostrando um local, ou o que o painel mostra, moldada como a janela do painel; ela se torna a janela ativa

# draft
tabs_next = Próxima aba

# draft
tabs_no_pane = não existe esse painel

# draft
tabs_no_tab = não existe essa aba

# draft
tabs_no_window = não existe essa janela

# draft
tabs_nothing_for_tab = o painel não mostra nada para abrir em uma aba

# draft
tabs_nothing_for_window = o painel não mostra nada para abrir em uma janela

# draft
tabs_nth = Aba { $number }

# draft
tabs_only_folders = Só pastas e locais abrem em uma aba ou uma janela

# draft
tabs_open = Abrir em nova aba

# draft
tabs_open_description = Abrir cada pasta selecionada em uma aba própria, atrás da aba mostrada; arquivos não abrem em abas

# draft
tabs_open_window = Abrir em nova janela

# draft
tabs_open_window_description = Abrir cada pasta selecionada em uma janela própria, moldada como a do painel; arquivos não abrem em janelas

# draft
tabs_previous = Aba anterior

# draft
tabs_reopen = Reabrir aba fechada

# draft
tabs_reopen_description = Abrir de novo a aba ou janela fechada por último, ou a que um fechamento relatou, com seu histórico

# draft
tabs_restart_windows = As janelas que uma reinicialização guarda para a inicialização seguinte

# draft
tabs_select = Mostrar aba

# draft
tabs_select_description = Mostrar uma aba: por id, ou entre as abas da janela ativa por posição (negativa a partir da direita) ou por etapas a partir da mostrada

# draft
tabs_select_window = Ir para a janela

# draft
tabs_select_window_description = Tornar uma janela a ativa, trazida para a frente

# draft
tabs_sleep = Liberar a memória das abas ocultas

# draft
tabs_sleep_description = Uma aba que você não está olhando solta sua lista de arquivos e a lista de novo quando mostrada.

# draft
tabs_sleep_description_more = O que uma busca ou a visualização Uso encontrou é guardado por dez minutos. Desligue isto para manter toda aba listada e atualizada, o que usa mais memória e trabalho em segundo plano.

# draft
tabs_which_window = qual janela: `window` é necessário

# draft
tabs_window_one_tab = essa janela tem uma aba só

# draft
topic_files = Arquivos

# draft
topic_find = Encontrar

# draft
topic_go = Ir a lugares

# draft
topic_notes = Etiquetas e anotações

# draft
topic_places = Locais e servidores

# draft
topic_player = Reprodução

# draft
topic_preview = Pré-visualizações

# draft
topic_select = Selecionar

# draft
topic_skwir = Skwir

# draft
topic_tabs = Abas e painéis

# draft
topic_terminal = Terminal

# draft
topic_view = Visualizações e painéis

# draft
topic_window = A janela

# draft
trash_op_mounted_remote = uma pasta de rede que um programa monta não tem Lixeira: exclua em vez disso

# draft
trash_op_no_home = não há pasta pessoal para sua Lixeira

# draft
trash_op_share_refused = o compartilhamento de rede não tem uma Lixeira que você possa usar: exclua em vez disso

# draft
trash_op_top = o topo de um sistema de arquivos não pode ir para a Lixeira

# draft
vcs_changed = Alterado

# draft
vcs_conflict = Em conflito

# draft
vcs_folder_ignored = Ignorado

# draft
vcs_holds_changes = Contém alterações

# draft
vcs_holds_conflict = Contém um conflito

# draft
vcs_holds_new = Contém arquivos novos

# draft
vcs_holds_staged = Contém alterações preparadas

# draft
vcs_ignored = Ignorado

# draft
vcs_new = Novo

# draft
vcs_staged = Preparado

# draft
volumes_drive_gone = A unidade que contém esta pasta foi desmontada ou removida. A pasta aparece aqui de novo assim que for montada.

# draft
volumes_server_gone = O servidor que contém esta pasta foi desconectado. A pasta aparece aqui de novo assim que for conectado.

# draft
workspace_no_tab = não existe essa aba

# draft
workspace_no_window = não existe essa janela

# draft
workspace_tab_alone = a aba está sozinha em sua janela

# draft
workspace_tab_there = a aba já está nessa janela

# draft
op_trash_holds_another = a Lixeira agora tem outro { $name }

# draft
op_trash_needs_access = O Skwir precisa do Acesso Total ao Disco para ler a Lixeira: ative-o para o Skwir nos Ajustes do Sistema e abra o Skwir de novo

# draft
remembered_a_volume = um disco ou uma imagem de disco criptografados

# draft
remembered_agent_asks = Um agente pede para esquecer a senha que o Skwir guarda para { $what }

# draft
remembered_forget_consequence = Ela é removida do seu chaveiro, e o Skwir não pode recuperá-la: ela será pedida de novo na próxima vez que for necessária.

# draft
remembered_forget_question = Esquecer a senha que o Skwir guarda para { $what }?
